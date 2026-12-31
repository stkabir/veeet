// Escenas de pantalla completa: Metaballs, Aurora, Fractal y Tinta, y el
// fluido que Tinta le presta a Ambiente y Molino. El movimiento sale de
// `fields.rs`; aquí solo se pinta.

// Debe coincidir campo a campo con `FieldParams` en fields.rs (496 B).
struct FieldParams {
    resolution: vec2f,
    time: f32,
    hue: f32,
    bass: f32,
    mid: f32,
    treble: f32,
    level: f32,
    beat: f32,
    custom: f32,
    flow: f32,
    step: f32,
    knobs: vec4f,
    color_a: vec4f,
    color_b: vec4f,
    color_c: vec4f,
    points: array<vec4f, 24>,
}

@group(0) @binding(0) var<uniform> fp: FieldParams;
// Solo los pases de tinta: el cuadro anterior.
@group(1) @binding(0) var prev_tex: texture_2d<f32>;
@group(1) @binding(2) var samp: sampler;

const TAU: f32 = 6.2831853;

// Posición con el centro en 0 y el alto de la pantalla como unidad.
fn place(uv: vec2f) -> vec2f {
    return (uv - 0.5) * vec2f(fp.resolution.x / max(fp.resolution.y, 1.0), 1.0);
}

fn rot(p: vec2f, a: f32) -> vec2f {
    let c = cos(a);
    let s = sin(a);
    return vec2f(c * p.x - s * p.y, s * p.x + c * p.y);
}

fn hash(cell: vec2f) -> f32 {
    var v = bitcast<vec2u>(vec2i(cell));
    v = v * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2u(16u));
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2u(16u));
    return f32(v.x) * (1.0 / 4294967296.0);
}

fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x),
        mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x),
        u.y,
    );
}

// Colores del preset en ciclo a → b → c → a.
fn custom_cycle(t: f32) -> vec3f {
    let x = fract(t) * 3.0;
    if (x < 1.0) {
        return mix(fp.color_a.rgb, fp.color_b.rgb, x);
    } else if (x < 2.0) {
        return mix(fp.color_b.rgb, fp.color_c.rgb, x - 1.0);
    }
    return mix(fp.color_c.rgb, fp.color_a.rgb, x - 2.0);
}

// Rueda de color saturada (coseno de Íñigo Quílez) o la del preset.
fn paint(t: f32) -> vec3f {
    if (fp.custom > 0.5) {
        return custom_cycle(t);
    }
    let c = 0.5 + 0.5 * cos(TAU * (t + vec3f(0.0, 0.33, 0.67)));
    return c * c;
}

// ---------------------------------------------------------------------------
// Metaballs. knobs.x = cantidad. points = x, y, radio, tono.
// ---------------------------------------------------------------------------

@fragment
fn fs_metaballs(input: FullscreenOut) -> @location(0) vec4f {
    let p = place(input.uv);
    let count = i32(fp.knobs.x);
    var field = 0.0;
    var slope = vec2f(0.0);
    var tint = vec3f(0.0);
    var weight = 0.0;
    for (var i = 0; i < count; i = i + 1) {
        let ball = fp.points[i];
        let d = p - ball.xy;
        let d2 = dot(d, d) + 1e-5;
        let r2 = ball.z * ball.z;
        let f = r2 / d2;
        field += f;
        slope -= 2.0 * d * f / d2;
        // Peso al cuadrado: cada gota conserva su color y se mezcla en la unión.
        let w = f * f;
        tint += paint(fp.hue + ball.w * 0.75) * w;
        weight += w;
    }
    tint = tint / max(weight, 1e-6);

    // Borde suave de un píxel, medido con la pendiente del campo.
    let px = length(slope) / fp.resolution.y;
    let inside = smoothstep(1.0 - px, 1.0 + px, field);

    // Relieve: la superficie se aplana hacia el centro de la gota.
    let depth = clamp(1.0 - 1.0 / max(field, 1.0), 0.0, 1.0);
    let height = sqrt(depth);
    let flat_dir = -slope / max(length(slope), 1e-4);
    let normal = normalize(vec3f(flat_dir * (1.0 - height), height + 0.12));
    let light = normalize(vec3f(-0.45, -0.65, 0.75));
    let diffuse = max(dot(normal, light), 0.0);
    let half_dir = normalize(light + vec3f(0.0, 0.0, 1.0));
    let shine = pow(max(dot(normal, half_dir), 0.0), 60.0);
    let rim = pow(1.0 - normal.z, 2.5);

    let body = tint * (0.10 + 0.75 * diffuse + 0.35 * fp.beat)
        + mix(tint, vec3f(1.0), 0.35) * rim * (0.55 + 0.9 * fp.treble)
        + vec3f(1.0) * shine * 0.9;
    // Halo afuera: el campo ya cae con la distancia.
    let halo = tint * pow(min(field, 1.0), 2.2) * (0.10 + 0.35 * fp.bass + 0.35 * fp.beat);
    return vec4f(mix(halo, body, inside), 1.0);
}

// ---------------------------------------------------------------------------
// Aurora. knobs = alto, cortinas. points[i].x = energía por zona del ancho.
// ---------------------------------------------------------------------------

fn zone_energy(x: f32) -> f32 {
    let t = clamp(x, 0.0, 1.0) * 15.0;
    let i = i32(min(t, 14.0));
    let here = mix(fp.points[i].x, fp.points[i + 1].x, t - f32(i));
    // Las bandas vecinas suavizan: sin bloques donde suena una sola nota.
    let l = fp.points[max(i - 2, 0)].x + fp.points[max(i - 1, 0)].x;
    let r = fp.points[min(i + 2, 15)].x + fp.points[min(i + 3, 15)].x;
    return here * 0.4 + (l + r) * 0.15;
}

@fragment
fn fs_aurora(input: FullscreenOut) -> @location(0) vec4f {
    let p = place(input.uv);
    let up = 0.5 - p.y;
    let t = fp.flow;

    // Cielo nocturno con estrellas.
    var col = mix(vec3f(0.002, 0.010, 0.022), vec3f(0.001, 0.002, 0.010), up);
    let cell = floor(input.uv * fp.resolution / 3.0);
    let star = hash(cell);
    if (star > 0.9975) {
        let blink = 0.6 + 0.4 * sin(fp.flow * 6.0 + star * 9000.0);
        col += vec3f(0.55, 0.6, 0.75) * blink * (star - 0.9975) * 300.0 * smoothstep(0.15, 0.5, up);
    }

    let curtains = i32(fp.knobs.y);
    for (var i = 0; i < curtains; i = i + 1) {
        let k = f32(i);
        // La cortina se pliega: el ruido corre el eje de los rayos.
        let drift = t * (0.22 + 0.07 * k) * select(-1.0, 1.0, i % 2 == 0);
        let x = p.x * (0.85 + 0.22 * k) + k * 7.3;
        let bend = noise(vec2f(x * 1.3 + drift, t * 0.25 + k * 3.0)) - 0.5;
        let fold = noise(vec2f(x * 3.1 - drift * 1.6, t * 0.4 + k * 5.0)) - 0.5;
        let wave = bend * (0.36 + 0.35 * fp.mid) + fold * (0.10 + 0.16 * fp.mid);
        let foot = 0.30 + 0.10 * k + wave;

        let zone = zone_energy(abs(input.uv.x - 0.5) * 2.0);
        let tall = fp.knobs.x * (0.26 + 0.34 * zone + 0.12 * fp.beat)
            * (0.65 + 0.7 * noise(vec2f(x * 2.0 + drift, k + t * 0.3)));
        let h = (up - foot) / max(tall, 0.02);

        // Rayos verticales finos sobre una variación ancha.
        let ray_x = x * 1.0 + fold * 0.55 + bend * 0.4;
        let fine = noise(vec2f(ray_x * 46.0, t * 1.3 + k * 11.0));
        let broad = noise(vec2f(ray_x * 9.0 + drift, k * 17.0 + t * 0.5));
        let rays = pow(broad, 1.6) * (0.25 + 1.5 * fine * fine) + 0.05;

        // Pie nítido, cola larga hacia arriba.
        let foot_edge = smoothstep(-0.10, 0.03, h);
        let body = foot_edge * exp(-max(h, 0.0) * 2.4);
        let hem = exp(-abs(h) * 18.0) * (0.25 + 1.4 * fp.treble + 0.5 * zone);

        // Verde al pie, violeta y magenta arriba.
        let tone = clamp(h * 0.75, 0.0, 1.0);
        var low = vec3f(0.06, 1.0, 0.42);
        var top = vec3f(0.55, 0.10, 0.95);
        if (fp.custom > 0.5) {
            low = custom_cycle(fp.hue + k * 0.12);
            top = custom_cycle(fp.hue + 0.45 + k * 0.12);
        } else {
            low = mix(low, vec3f(0.05, 0.70, 0.95), 0.30 + 0.30 * sin(fp.hue * TAU + k * 1.7));
        }
        let light = rays * (body + hem) * (0.20 + 0.35 * fp.level + 0.55 * zone + 0.35 * fp.beat);
        col += mix(low, top, smoothstep(0.10, 0.65, tone)) * light * (1.0 - 0.13 * k);
    }

    // Colinas en silueta al frente.
    let ridge = 0.07 + 0.055 * noise(vec2f(p.x * 2.4 + 4.0, 1.0))
        + 0.020 * noise(vec2f(p.x * 11.0, 7.0)) + 0.006 * noise(vec2f(p.x * 60.0, 3.0));
    let land = smoothstep(ridge + 0.002, ridge - 0.002, up);
    return vec4f(mix(col, vec3f(0.0, 0.002, 0.004), land), 1.0);
}

// ---------------------------------------------------------------------------
// Fractal: conjunto de Julia. knobs = zoom, detalle (iteraciones).
// ---------------------------------------------------------------------------

@fragment
fn fs_fractal(input: FullscreenOut) -> @location(0) vec4f {
    let t = fp.flow;
    // El golpe acerca la cámara un instante.
    let zoom = fp.knobs.x * (1.0 + 0.16 * fp.beat + 0.05 * sin(t * 0.7));
    var z = rot(place(input.uv) * 2.35 / zoom, t * 0.35);

    // `c` recorre el borde del cardioide de Mandelbrot, donde las formas son
    // más ricas; los graves lo empujan hacia afuera y la figura se abre.
    let a = t * 0.9 + 1.9;
    let edge = 0.5 * vec2f(cos(a), sin(a)) - 0.25 * vec2f(cos(2.0 * a), sin(2.0 * a));
    let c = edge * (1.035 + 0.075 * fp.bass + 0.02 * fp.beat)
        + 0.010 * fp.mid * vec2f(cos(t * 5.0), sin(t * 4.3));

    let steps = i32(fp.knobs.y);
    var n = 0;
    var trap = 1e3;
    var axis = 1e3;
    var r2 = dot(z, z);
    for (; n < steps; n = n + 1) {
        z = vec2f(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
        r2 = dot(z, z);
        if (r2 > 256.0) {
            break;
        }
        trap = min(trap, r2);
        axis = min(axis, abs(z.x * z.y));
    }
    if (n >= steps) {
        // Adentro: brilla según lo cerca que pasó la órbita del centro.
        let glow = exp(-sqrt(trap) * 3.5);
        return vec4f(paint(fp.hue + 0.55 + sqrt(trap) * 0.6) * glow * (0.35 + 0.7 * fp.bass), 1.0);
    }
    // Conteo continuo: sin escalones de color.
    let smooth_n = f32(n) + 1.0 - log2(max(0.5 * log2(r2), 1e-4));
    let u = smooth_n / f32(steps);
    let col = paint(fp.hue + 0.10 + sqrt(max(u, 0.0)) * 1.5);
    let light = smoothstep(0.0, 0.42, u) * (0.75 + 0.6 * fp.level + 0.5 * fp.beat);
    // Hilos donde la órbita rozó los ejes: responden a los agudos.
    let threads = exp(-axis * 70.0) * (0.05 + 0.9 * fp.treble) * smoothstep(0.02, 0.2, u);
    return vec4f(col * light + mix(col, vec3f(1.0), 0.5) * threads, 1.0);
}

// ---------------------------------------------------------------------------
// Tinta. points: 0..12 remolinos, 12..20 chorros, 20..24 gotas de golpe.
// ---------------------------------------------------------------------------

fn ink_velocity(p: vec2f) -> vec2f {
    var v = vec2f(0.0);
    for (var i = 0; i < 12; i = i + 1) {
        let w = fp.points[i];
        let d = p - w.xy;
        v += vec2f(-d.y, d.x) * w.z / (dot(d, d) + w.w);
    }
    // Corriente fina: rotacional de un ruido, así no crea ni borra tinta.
    let q = p * 4.5 + vec2f(fp.flow * 0.25, -fp.flow * 0.19);
    let e = 0.05;
    let curl = vec2f(
        noise(q + vec2f(0.0, e)) - noise(q - vec2f(0.0, e)),
        noise(q - vec2f(e, 0.0)) - noise(q + vec2f(e, 0.0)),
    ) / (2.0 * e);
    return v + curl * 0.075 * fp.knobs.x;
}

// De dónde (en uv) viene la tinta de este punto: medio paso y corrección.
fn ink_source(p: vec2f) -> vec2f {
    let ratio = vec2f(fp.resolution.x / max(fp.resolution.y, 1.0), 1.0);
    let mid = p - ink_velocity(p) * fp.step * 0.5;
    return (p - ink_velocity(mid) * fp.step) / ratio + 0.5;
}

// El cuadro anterior movido por el fluido. Los cuatro canales: Molino guarda
// su intensidad en el alfa.
fn ink_moved(p: vec2f) -> vec4f {
    let from_uv = ink_source(p);
    let px = 1.0 / fp.resolution;
    let c = textureSampleLevel(prev_tex, samp, from_uv, 0.0);
    let n = textureSampleLevel(prev_tex, samp, from_uv + vec2f(0.0, px.y), 0.0);
    let s = textureSampleLevel(prev_tex, samp, from_uv - vec2f(0.0, px.y), 0.0);
    let e = textureSampleLevel(prev_tex, samp, from_uv + vec2f(px.x, 0.0), 0.0);
    let w = textureSampleLevel(prev_tex, samp, from_uv - vec2f(px.x, 0.0), 0.0);
    // Compensa el desenfoque de remuestrear cada cuadro, sin pasarse de los
    // vecinos: los hilos se quedan finos.
    let sharp = c + (c - (n + s + e + w) * 0.25) * 0.18;
    let low = min(c, min(min(n, s), min(e, w)));
    let high = max(c, max(max(n, s), max(e, w)));
    return clamp(sharp, low, high);
}

// Molino: su nube fluye como tinta.
@fragment
fn fs_ink_move(input: FullscreenOut) -> @location(0) vec4f {
    return ink_moved(place(input.uv));
}

// Ambiente: de qué punto (en uv) viene el gas de cada lugar. El gas se pinta
// con esa posición, así se enrolla como tinta y sigue nítido.
@fragment
fn fs_ink_map(input: FullscreenOut) -> @location(0) vec4f {
    let from_uv = ink_source(place(input.uv));
    let dragged = textureSampleLevel(prev_tex, samp, from_uv, 0.0).xy;
    return vec4f((dragged + from_uv - input.uv) * fp.knobs.y, 0.0, 1.0);
}

@fragment
fn fs_ink(input: FullscreenOut) -> @location(0) vec4f {
    let p = place(input.uv);
    var ink = ink_moved(p).rgb * fp.knobs.y;

    for (var i = 12; i < 24; i = i + 1) {
        let jet = fp.points[i];
        if (jet.w < 0.001) {
            continue;
        }
        let d = p - jet.xy;
        // Borde irregular: una gota perfecta se ve artificial.
        let wobble = 0.7 + 0.6 * noise(d / max(jet.z, 0.001) * 1.6 + f32(i) * 9.0 + fp.flow);
        let blob = exp(-dot(d, d) / (jet.z * jet.z * wobble));
        let color = paint(fp.hue + f32(i) * 0.137);
        // Mezcla en vez de sumar: la tinta nueva tiñe y no quema a blanco.
        ink = mix(ink, color * 1.35, clamp(blob * jet.w * fp.knobs.z, 0.0, 1.0));
    }
    return vec4f(ink, 1.0);
}
