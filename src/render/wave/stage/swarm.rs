//! Escenas de muchos puntos que se mueven juntos: Partículas (malla), Seda,
//! Formas y Parvada. Extienden [`StageState`]: comparten su golpe, su
//! historial del espectro y su azar.

use super::*;

/// Hilo de Seda.
struct Thread {
    x: f32,
    y: f32,
    /// Empujón del golpe, que se apaga solo.
    push: (f32, f32),
    age: f32,
    span: f32,
    seed: f32,
}

/// Punto de Formas: dónde está y a dónde va.
struct Point {
    at: [f32; 3],
    speed: [f32; 3],
    goal: [f32; 3],
    /// Lugar 0..1 dentro de la figura: decide qué banda lo mueve.
    place: f32,
    seed: f32,
}

#[derive(Clone, Copy)]
struct Bird {
    at: [f32; 3],
    speed: [f32; 3],
    /// Susto: 1 cuando la ola lo alcanza.
    alarm: f32,
    seed: f32,
}

/// Susto que cruza la parvada desde un punto.
struct Scare {
    from: [f32; 3],
    radius: f32,
    force: f32,
}

/// Ondas que forman las corrientes de Seda.
const CURRENTS: usize = 7;
const FIELD_ROWS: usize = 54;
/// Figuras de Formas.
const SHAPES: usize = 7;
/// Celdas de la rejilla que encuentra a los vecinos en Parvada.
const CELLS: [usize; 3] = [28, 16, 16];
const CELL: f32 = 0.12;

pub(super) struct Swarm {
    /// Malla: altura y velocidad de cada nudo.
    height: Vec<f32>,
    speed: Vec<f32>,
    size: (usize, usize),
    threads: Vec<Thread>,
    field: Vec<[f32; 3]>,
    phases: [f32; CURRENTS],
    points: Vec<Point>,
    shape: usize,
    shape_age: f32,
    turn: f32,
    birds: Vec<Bird>,
    scares: Vec<Scare>,
    starts: Vec<u32>,
    sorted: Vec<Bird>,
    roam: f32,
}

impl Swarm {
    pub(super) fn new() -> Self {
        Self {
            height: Vec::new(),
            speed: Vec::new(),
            size: (0, 0),
            threads: Vec::new(),
            field: Vec::new(),
            phases: std::array::from_fn(|i| i as f32 * 1.9),
            points: Vec::new(),
            shape: 0,
            shape_age: 0.0,
            turn: 0.0,
            birds: Vec::new(),
            scares: Vec::new(),
            starts: Vec::new(),
            sorted: Vec::new(),
            roam: 0.0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.size = (0, 0);
        self.threads.clear();
        self.points.clear();
        self.birds.clear();
        self.scares.clear();
    }
}

pub(super) fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Punto de la superficie de la figura `shape`, dentro de un radio de ~1. `a`
/// y `b` van de 0 a 1 y la recorren entera; `c` elige cara, hebra o anillo.
fn shape_point(shape: usize, a: f32, b: f32, c: f32) -> [f32; 3] {
    let (s, t) = (a * TAU, b * TAU);
    match shape {
        // Esfera.
        0 => {
            let y = 1.0 - 2.0 * a;
            let r = (1.0 - y * y).sqrt();
            [r * t.cos() * 0.92, y * 0.92, r * t.sin() * 0.92]
        }
        // Dona.
        1 => {
            let r = 0.72 + 0.30 * t.cos();
            [r * s.cos(), 0.30 * t.sin(), r * s.sin()]
        }
        // Cubo: seis caras.
        2 => {
            const H: f32 = 0.64;
            let (u, v) = ((2.0 * a - 1.0) * H, (2.0 * b - 1.0) * H);
            match (c * 6.0) as u32 {
                0 => [u, v, H],
                1 => [u, v, -H],
                2 => [H, u, v],
                3 => [-H, u, v],
                4 => [u, H, v],
                _ => [u, -H, v],
            }
        }
        // Doble hélice con peldaños.
        3 => {
            let turn = a * TAU * 2.0;
            let y = 1.84 * a - 0.92;
            if c < 0.22 {
                let rung = (a * 26.0).floor() / 26.0;
                let (turn, x) = (rung * TAU * 2.0, 0.42 * (2.0 * b - 1.0));
                return [x * turn.cos(), 1.84 * rung - 0.92, x * turn.sin()];
            }
            let side = if c < 0.61 { 0.0 } else { PI };
            let (dx, dz) = (0.05 * t.cos(), 0.05 * t.sin());
            [0.42 * (turn + side).cos() + dx, y, 0.42 * (turn + side).sin() + dz]
        }
        // Disco con ondas.
        4 => {
            let r = a.sqrt() * 1.08;
            [r * t.cos(), 0.16 * (r * 13.0).cos() * (1.0 - 0.5 * r), r * t.sin()]
        }
        // Nudo de trébol.
        5 => {
            let r = 0.50 + 0.24 * (1.5 * s * 2.0).cos();
            let (x, z) = (r * (2.0 * s).cos(), r * (2.0 * s).sin());
            let y = 0.30 * (3.0 * s).sin();
            let w = 0.10;
            let k = 1.25;
            [
                k * (x + w * t.cos() * (2.0 * s).cos()),
                k * (y + w * t.sin()),
                k * (z + w * t.cos() * (2.0 * s).sin()),
            ]
        }
        // Tres anillos cruzados con un núcleo.
        _ => {
            if c > 0.86 {
                let y = 1.0 - 2.0 * a;
                let r = (1.0 - y * y).sqrt();
                return [r * t.cos() * 0.26, y * 0.26, r * t.sin() * 0.26];
            }
            let ring = (c / 0.86 * 3.0) as u32;
            let r = 0.98 - 0.13 * ring as f32 + 0.035 * t.cos();
            let (x, y, z) = (r * s.cos(), 0.035 * t.sin(), r * s.sin());
            match ring {
                0 => [x, y, z],
                1 => [x, z, y],
                _ => [y, x, z],
            }
        }
    }
}

impl StageState {
    // ------------------------------------------------------------------
    // Partículas: una malla elástica que flota frente a la cámara. Es una
    // membrana de verdad (ecuación de onda): cada golpe la hunde en un punto y
    // las olas viajan, se cruzan y se apagan en las orillas; las notas la
    // hacen vibrar con dedos que pasean por ella.
    // ------------------------------------------------------------------

    pub(super) fn mesh(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        // La malla sobresale de la pantalla: inclinada no enseña el borde.
        const OVER: f32 = 1.5;
        const WAVE: f32 = 0.62;
        const FINGERS: usize = 6;
        let cfg = f.cfg;
        let dt = self.dt;
        let aspect = f.width / f.height;
        let links = cfg.particles_links > 0.01;
        // Punto (6 vértices) y dos enlaces (12) por nudo.
        let budget = if links { 6400.0 } else { 19_000.0 };
        let want = cfg.particles_grid as f32 * OVER;
        let rows = want.min((budget / aspect).sqrt()).max(8.0);
        let (rows, cols) = (rows as usize, (rows * aspect) as usize);
        let count = rows * cols;
        if self.swarm.size != (cols, rows) {
            self.swarm.size = (cols, rows);
            self.swarm.height = vec![0.0; count];
            self.swarm.speed = vec![0.0; count];
        }
        let gap = OVER / rows as f32;
        let spot = |i: usize, j: usize| {
            ((i as f32 - (cols - 1) as f32 * 0.5) * gap, (j as f32 - (rows - 1) as f32 * 0.5) * gap)
        };

        // Lo que empuja la malla en este cuadro: (x, y, 1/ancho², velocidad).
        let sens = f.sens();
        let bass = self.average(0, 4);
        let mut pushes = vec![(0.0, 0.0, 1.0 / (0.34 * 0.34), sens * bass * 2.6 * dt)];
        for i in 0..FINGERS {
            let k = i as f32;
            let u = (k + 0.5) / FINGERS as f32;
            let e = self.echo_soft(u, 0.0);
            let t = f.time * (0.21 + 0.035 * k) + k * 1.9;
            let (x, y) = (t.sin() * aspect * 0.42, (t * 1.31 + k).cos() * 0.36);
            // Los agudos vibran más rápido: olas más cortas.
            let beat = (f.time * (9.0 + 6.0 * k)).sin();
            pushes.push((x, y, 1.0 / (0.055 * 0.055), sens * e * e * 26.0 * beat * dt));
        }
        if f.analysis.beat && cfg.particles_shock > 0.01 {
            let (x, y) = ((self.random() - 0.5) * aspect * 0.66, (self.random() - 0.5) * 0.6);
            let force = cfg.particles_shock * (0.35 + 0.65 * f.analysis.beat_strength);
            pushes.push((x, y, 1.0 / (0.085 * 0.085), 1.5 * force));
        }

        let mut height = std::mem::take(&mut self.swarm.height);
        let mut speed = std::mem::take(&mut self.swarm.speed);
        for (n, v) in speed.iter_mut().enumerate() {
            let (i, j) = (n % cols, n / cols);
            // El marco está fijo: ahí nada tiraría de vuelta.
            if i == 0 || j == 0 || i == cols - 1 || j == rows - 1 {
                continue;
            }
            let (x, y) = spot(i, j);
            for (px, py, narrow, push) in &pushes {
                let d = ((x - px).powi(2) + (y - py).powi(2)) * narrow;
                if d < 9.0 {
                    *v += push * (-d).exp();
                }
            }
        }
        // Pasos cortos: la onda no puede cruzar más de media celda por paso.
        let steps = (dt * WAVE / gap / 0.5).ceil().max(1.0);
        let h = dt / steps;
        let stiff = (WAVE / gap).powi(2);
        let back = 3.0 + 26.0 * cfg.particles_tension;
        let calm = (-(0.8 + 1.4 * cfg.particles_tension) * h).exp();
        for _ in 0..steps as usize {
            for j in 1..rows - 1 {
                for i in 1..cols - 1 {
                    let n = j * cols + i;
                    let around =
                        height[n - 1] + height[n + 1] + height[n - cols] + height[n + cols];
                    let pull = stiff * (around - 4.0 * height[n]) - back * height[n];
                    // Las orillas se tragan las olas: no rebotan.
                    let edge = i.min(cols - 1 - i).min(j).min(rows - 1 - j) as f32;
                    let soak = if edge < 7.0 { 1.0 - (7.0 - edge) * 1.6 * h } else { 1.0 };
                    speed[n] = (speed[n] + pull * h) * calm * soak;
                }
            }
            for (z, v) in height.iter_mut().zip(&speed) {
                *z += v * h;
            }
        }

        // Dibujo, de la orilla lejana a la cercana.
        let (cx, cy) = f.center();
        let tilt = cfg.particles_tilt * 1.15 + 0.06 * (f.time * 0.23).sin();
        let (sin_t, cos_t) = tilt.sin_cos();
        let (sin_r, cos_r) = (0.10 * (f.time * 0.17).sin()).sin_cos();
        let custom = palette::custom(cfg);
        let dot = (f.ppp * (0.75 + 0.6 * cfg.particles_size)) * (f.height / f.ppp / 900.0).max(0.7);
        let wire = (f.ppp * (0.42 + 0.35 * cfg.particles_size)).max(0.5);
        let node = |i: usize, j: usize| {
            let n = j * cols + i;
            let (x, y) = spot(i, j);
            let (x, y) = (x * cos_r - y * sin_r, x * sin_r + y * cos_r);
            // Tope suave: un golpe enorme no atraviesa la cámara.
            let z = 0.34 * (height[n] / 0.34).tanh();
            let (py, depth) = (y * cos_t - z * sin_t, y * sin_t + z * cos_t);
            let near = 1.7 / (1.7 - depth);
            let at = (cx + x * near * f.height, cy + py * near * f.height);
            let left = height[n - usize::from(i > 0)];
            let right = height[n + usize::from(i + 1 < cols)];
            let up = height[if j > 0 { n - cols } else { n }];
            let down = height[if j + 1 < rows { n + cols } else { n }];
            let (gx, gy) = ((right - left) / (2.0 * gap), (down - up) / (2.0 * gap));
            // Luz de arriba a la izquierda sobre la pendiente: se lee el relieve.
            let lit = (0.55 * gx + 0.85 * gy).max(0.0);
            let steep = (gx * gx + gy * gy).sqrt();
            let fog = (1.0 + depth * 0.7).clamp(0.45, 1.6);
            let light = fog
                * (0.30
                    + 1.5 * lit.min(1.4)
                    + 0.7 * steep.min(1.2)
                    + 4.0 * z.max(0.0)
                    + 0.12 * bass);
            // Valles azules; al subir pasa por violeta y rosa hasta ámbar.
            let rise = 2.6 * z + 0.30 * steep.min(1.0);
            let rgb = match &custom {
                Some(colors) => palette::cycle3(colors, self.hue + 0.10 * x + 0.45 * rise),
                None => hsl_to_rgb(
                    0.60 + 2.0 * self.drift() + 0.06 * x + 0.42 * rise.clamp(-0.4, 1.1),
                    0.95,
                    0.55,
                ),
            };
            // Las crestas más altas se van a blanco.
            let hot = ((z - 0.16) * 4.0).clamp(0.0, 0.7);
            let rgb = rgb.map(|v| v + (1.0 - v) * hot);
            (at, near, scale_rgb(rgb, light.min(3.0)))
        };
        let margin = 30.0;
        let seen = |p: (f32, f32)| {
            p.0 > -margin && p.0 < f.width + margin && p.1 > -margin && p.1 < f.height + margin
        };
        let mut row: Vec<_> = (0..cols).map(|i| node(i, 0)).collect();
        for j in 0..rows {
            let next: Vec<_> =
                if j + 1 < rows { (0..cols).map(|i| node(i, j + 1)).collect() } else { Vec::new() };
            if links {
                let dim = |c: [f32; 4]| {
                    let k = 0.62 * cfg.particles_links;
                    [c[0] * k, c[1] * k, c[2] * k, 1.0]
                };
                for i in 0..cols {
                    let a = &row[i];
                    for b in [row.get(i + 1), next.get(i)].into_iter().flatten() {
                        if seen(a.0) || seen(b.0) {
                            push_segment(out, a.0, b.0, dim(a.2), dim(b.2), wire * a.1);
                        }
                    }
                }
            }
            for (at, near, color) in &row {
                if seen(*at) {
                    push_quad(out, *at, dot * near, *color);
                }
            }
            row = next;
        }
        self.swarm.height = height;
        self.swarm.speed = speed;
        self.trail(remap_trail(cfg.fx_trail, 0.2, 0.9), 1.25)
    }

    // ------------------------------------------------------------------
    // Seda: miles de puntos que siguen corrientes invisibles y dejan hilos de
    // luz. Cada grupo de bandas dobla una corriente; el golpe los revienta
    // desde un punto y las corrientes los vuelven a juntar en hebras.
    // ------------------------------------------------------------------

    pub(super) fn silk(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let dt = self.dt;
        let aspect = f.width / f.height;
        let level = f.analysis.level.clamp(0.0, 1.0);
        let sens = f.sens();

        // Corrientes: suma de ondas que giran despacio. Se calculan en una
        // rejilla (valor y pendiente) y cada punto interpola.
        let mut waves = [(0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32); CURRENTS];
        for (i, wave) in waves.iter_mut().enumerate() {
            let k = i as f32;
            let e = self.echo_soft((k + 0.3) / CURRENTS as f32, 0.0);
            self.swarm.phases[i] += dt * (0.10 + 0.05 * k) * (0.6 + 2.2 * e) * cfg.silk_speed;
            let angle = k * 2.4 + 0.35 * (self.swarm.phases[i] * 0.37).sin();
            let wide = (2.1 + 1.15 * k) * cfg.silk_curl;
            // Las ondas finas pesan menos, y su nota las hace crecer.
            let amp = (0.55 + 1.5 * sens * e) / (1.0 + 0.75 * k);
            *wave = (angle.cos() * wide, angle.sin() * wide, self.swarm.phases[i] * 2.0, amp);
        }
        let cols = ((FIELD_ROWS as f32 * aspect) as usize).clamp(16, 240);
        let mut field = std::mem::take(&mut self.swarm.field);
        field.clear();
        for j in 0..FIELD_ROWS {
            let y = j as f32 / (FIELD_ROWS - 1) as f32 - 0.5;
            for i in 0..cols {
                let x = (i as f32 / (cols - 1) as f32 - 0.5) * aspect;
                let mut cell = [0.0; 3];
                for (kx, ky, phase, amp) in &waves {
                    let (sin, cos) = (kx * x + ky * y + phase).sin_cos();
                    cell[0] += amp * sin;
                    cell[1] += amp * kx * cos;
                    cell[2] += amp * ky * cos;
                }
                field.push(cell);
            }
        }

        let count = cfg.silk_threads as usize;
        while self.swarm.threads.len() < count {
            let thread = Thread {
                x: (self.random() - 0.5) * aspect,
                y: self.random() - 0.5,
                push: (0.0, 0.0),
                age: self.random() * 5.0,
                span: 3.0 + 5.0 * self.random(),
                seed: self.random(),
            };
            self.swarm.threads.push(thread);
        }
        self.swarm.threads.truncate(count);

        let burst = (f.analysis.beat && cfg.silk_burst > 0.01).then(|| {
            let at = ((self.random() - 0.5) * aspect * 0.7, (self.random() - 0.5) * 0.6);
            (at, cfg.silk_burst * (0.45 + 0.75 * f.analysis.beat_strength))
        });
        let mut rng = self.rng;
        let mut random = || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            (rng >> 8) as f32 / (1u32 << 24) as f32
        };
        let custom = palette::custom(cfg);
        let (cx, cy) = f.center();
        let h = f.height;
        let thick = (f.ppp * 0.42 * cfg.particles_size).max(0.4) * (h / f.ppp / 900.0).max(0.7);
        let pace = 0.055 * cfg.silk_speed * (0.55 + 1.1 * level + 0.8 * self.kick);
        let settle = (-dt * 3.2).exp();
        let half = (aspect * 0.5 + 0.03, 0.53);
        for t in &mut self.swarm.threads {
            t.age += dt;
            if t.age > t.span || t.x.abs() > half.0 || t.y.abs() > half.1 {
                t.x = (random() - 0.5) * aspect;
                t.y = random() - 0.5;
                t.push = (0.0, 0.0);
                t.age = 0.0;
                t.span = 3.0 + 5.0 * random();
            }
            if let Some((at, force)) = burst {
                let (dx, dy) = (t.x - at.0, t.y - at.1);
                let d = (dx * dx + dy * dy).sqrt().max(1e-3);
                let kick = force * (-d * 4.2).exp() * (0.5 + t.seed);
                t.push.0 += dx / d * kick;
                t.push.1 += dy / d * kick;
            }
            let [v, gx, gy] = sample(&field, cols, FIELD_ROWS, t.x / aspect + 0.5, t.y + 0.5);
            // A lo largo de la corriente, y hacia la hebra más cercana.
            let steep = gx * gx + gy * gy + 1.5;
            let gather = -(v * 9.0).sin() * 0.055 * (1.0 + level) / steep.sqrt();
            let vx = gy * pace + gx * gather + t.push.0;
            let vy = -gx * pace + gy * gather + t.push.1;
            t.push.0 *= settle;
            t.push.1 *= settle;
            let from = (t.x, t.y);
            t.x += vx * dt;
            t.y += vy * dt;

            // Nace y muere de a poco.
            let fade = (t.age * 2.5).min(1.0) * ((t.span - t.age) * 2.0).clamp(0.0, 1.0);
            let hot = ((t.push.0 * t.push.0 + t.push.1 * t.push.1).sqrt() * 1.6).min(1.0);
            let speed = (vx * vx + vy * vy).sqrt();
            let tone = self.hue + 0.16 * v + 0.10 * t.seed + 0.15 * from.0;
            let rgb = palette::paint(&custom, tone).map(|c| c + (1.0 - c) * hot * 0.6);
            let k = fade * (0.22 + 1.0 * speed.min(1.2) + 0.35 * level + 1.4 * hot);
            let c = scale_rgb(rgb, k * (0.6 + 0.8 * t.seed));
            let to_px = |p: (f32, f32)| (cx + p.0 * h, cy + p.1 * h);
            push_segment(out, to_px(from), to_px((t.x, t.y)), c, c, thick);
        }
        self.rng = rng;
        self.swarm.field = field;
        FeedbackParams { blur: 0.25, ..self.trail(remap_trail(cfg.fx_trail, 0.8, 0.985), 3.2) }
    }

    // ------------------------------------------------------------------
    // Formas: una nube de puntos arma una figura en 3D que gira; las notas
    // empujan su superficie. En el golpe se dispersa y arma otra.
    // ------------------------------------------------------------------

    pub(super) fn shapes(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let dt = self.dt;
        let sens = f.sens();
        let level = f.analysis.level.clamp(0.0, 1.0);
        let bass = self.average(0, 4);
        self.swarm.shape_age += dt;

        let count = cfg.shapes_points as usize;
        let mut points = std::mem::take(&mut self.swarm.points);
        // Música sin golpes marcados: la figura cambia de todos modos.
        let due = self.swarm.shape_age > cfg.shapes_hold;
        let late = self.swarm.shape_age > cfg.shapes_hold * 3.0 + 4.0 && level > 0.05;
        let change = points.is_empty() || (due && f.analysis.beat) || late;
        if change && !points.is_empty() {
            // Cualquiera menos la que ya estaba.
            let skip = 1 + (self.random() * (SHAPES - 1) as f32) as usize;
            self.swarm.shape = (self.swarm.shape + skip.min(SHAPES - 1)) % SHAPES;
            self.swarm.shape_age = 0.0;
        }
        let shape = self.swarm.shape;
        points.truncate(count);
        while points.len() < count {
            let (a, b, c) = (self.random(), self.random(), self.random());
            let goal = shape_point(shape, a, b, c);
            points.push(Point { at: goal, speed: [0.0; 3], goal, place: a, seed: self.random() });
        }
        if change {
            let force = cfg.shapes_scatter * (1.1 + 1.4 * f.analysis.beat_strength);
            for p in &mut points {
                let (a, b, c) = (self.random(), self.random(), self.random());
                p.goal = shape_point(shape, a, b, c);
                p.place = a;
                let away = 0.6 / (length(p.at) + 0.3);
                for axis in 0..3 {
                    let any = self.random() * 2.0 - 1.0;
                    p.speed[axis] += force * (p.at[axis] * away + 0.75 * any);
                }
            }
        }

        // Primero vuelan sueltos; luego la figura los jala cada vez más.
        let age = self.swarm.shape_age;
        let gather = ((age - 0.10) / 0.55).clamp(0.0, 1.0);
        let bands: [f32; ECHO_BANDS] =
            std::array::from_fn(|i| self.echo_soft(i as f32 / (ECHO_BANDS - 1) as f32, 0.0));
        let swell = 1.0 + 0.10 * sens * bass + 0.07 * self.kick;
        for p in &mut points {
            let band = bands[(p.place * (ECHO_BANDS - 1) as f32) as usize];
            let out_by = swell + sens * band * band * (0.20 + 0.45 * p.seed);
            let pull = gather * gather * (26.0 + 60.0 * p.seed);
            let drag = (-dt * (1.4 + gather * (7.0 + 6.0 * p.seed))).exp();
            for axis in 0..3 {
                let want = p.goal[axis] * out_by - p.at[axis];
                p.speed[axis] = (p.speed[axis] + want * pull * dt) * drag;
                p.at[axis] += p.speed[axis] * dt;
            }
        }

        self.swarm.turn += dt * cfg.shapes_spin * (0.35 + 0.35 * level);
        let turn = self.swarm.turn;
        let (sin_y, cos_y) = turn.sin_cos();
        let (sin_x, cos_x) = (0.45 + 0.35 * (turn * 0.43).sin()).sin_cos();
        let (cx, cy) = f.center();
        let scale = f.min_dim() * 0.385;
        let custom = palette::custom(cfg);
        let dot =
            (f.ppp * 0.6 * cfg.particles_size).max(0.45) * (f.min_dim() / f.ppp / 900.0).max(0.6);
        // Dos vueltas: primero la mitad de atrás, para que la de enfrente tape.
        for front in [false, true] {
            for p in &points {
                let [x, y, z] = p.at;
                let (x, z) = (x * cos_y + z * sin_y, z * cos_y - x * sin_y);
                let (y, z) = (y * cos_x - z * sin_x, y * sin_x + z * cos_x);
                if (z > 0.0) != front || z > 2.6 {
                    continue;
                }
                let near = 3.0 / (3.0 - z);
                let band = bands[(p.place * (ECHO_BANDS - 1) as f32) as usize];
                let speed = (length(p.speed) * 0.35).min(1.0);
                let tone = self.hue + 0.45 * p.place + 0.12 * z + 0.15 * speed;
                let rgb = palette::paint(&custom, tone).map(|c| c + (1.0 - c) * 0.35 * speed);
                let depth = (0.70 + 0.50 * z).clamp(0.20, 1.5);
                let k = depth * (0.75 + 0.8 * p.seed + 2.2 * band + 0.8 * speed + 0.4 * self.kick);
                let at = (cx + x * near * scale, cy + y * near * scale);
                push_quad(out, at, dot * near * (0.7 + 0.6 * p.seed), scale_rgb(rgb, k));
            }
        }
        self.swarm.points = points;
        self.trail(remap_trail(cfg.fx_trail, 0.35, 0.94), 1.6)
    }

    // ------------------------------------------------------------------
    // Parvada: pájaros que vuelan en grupo (separarse, alinearse, juntarse).
    // El volumen los junta y cada golpe suelta un susto que cruza la bandada
    // como una ola.
    // ------------------------------------------------------------------

    pub(super) fn flock(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        const NEAR: usize = 9;
        let cfg = f.cfg;
        let dt = self.dt.min(0.04);
        let aspect = f.width / f.height;
        let level = f.analysis.level.clamp(0.0, 1.0);
        let bass = self.average(0, 4);
        let half = [CELLS[0] as f32, CELLS[1] as f32, CELLS[2] as f32].map(|n| n * CELL * 0.5);

        let count = cfg.flock_birds as usize;
        while self.swarm.birds.len() < count {
            let mut any = |k: f32| (self.random() + self.random() - 1.0) * k;
            let bird = Bird {
                at: [any(0.8), any(0.35), any(0.4)],
                speed: [0.4 + any(0.2), any(0.2), any(0.2)],
                alarm: 0.0,
                seed: 0.5 + any(0.5),
            };
            self.swarm.birds.push(bird);
        }
        self.swarm.birds.truncate(count);

        // El grupo persigue un punto que pasea por la pantalla.
        self.swarm.roam += dt * cfg.flock_speed * (0.32 + 0.35 * level);
        let r = self.swarm.roam;
        let wide = (aspect * 0.24).min(half[0] * 0.5);
        let lead =
            [wide * (r * 0.9).sin(), 0.17 * (r * 1.37 + 0.6).sin(), 0.25 * (r * 0.71 + 1.0).cos()];

        if f.analysis.beat && cfg.flock_scare > 0.01 && count > 0 {
            let pick = ((self.random() * count as f32) as usize).min(count - 1);
            let from = self.swarm.birds[pick].at;
            let force = cfg.flock_scare * (0.4 + 0.6 * f.analysis.beat_strength);
            self.swarm.scares.push(Scare { from, radius: 0.0, force });
        }
        self.swarm.scares.retain_mut(|s| {
            s.radius += dt * 1.7;
            s.radius < 1.6
        });

        // Orden por celdas: cada pájaro solo mira las de alrededor.
        let cell = |at: &[f32; 3]| {
            let c =
                [0, 1, 2].map(|k| (((at[k] + half[k]) / CELL).max(0.0) as usize).min(CELLS[k] - 1));
            (c, (c[2] * CELLS[1] + c[1]) * CELLS[0] + c[0])
        };
        let total = CELLS[0] * CELLS[1] * CELLS[2];
        let mut starts = std::mem::take(&mut self.swarm.starts);
        starts.clear();
        starts.resize(total + 1, 0);
        for b in &self.swarm.birds {
            starts[cell(&b.at).1 + 1] += 1;
        }
        for i in 0..total {
            starts[i + 1] += starts[i];
        }
        let mut sorted = std::mem::take(&mut self.swarm.sorted);
        sorted.clone_from(&self.swarm.birds);
        let mut next = starts.clone();
        for b in &self.swarm.birds {
            let slot = &mut next[cell(&b.at).1];
            sorted[*slot as usize] = *b;
            *slot += 1;
        }

        let together = cfg.flock_cohesion * (0.45 + 1.5 * level);
        let cruise = cfg.flock_speed * (0.34 + 0.35 * bass);
        let mut birds = std::mem::take(&mut self.swarm.birds);
        for (i, bird) in birds.iter_mut().enumerate() {
            let me = sorted[i];
            let (c, _) = cell(&me.at);
            let mut push = [0.0_f32; 3];
            let (mut heading, mut middle) = ([0.0_f32; 3], [0.0_f32; 3]);
            let mut seen = 0;
            'look: for z in c[2].saturating_sub(1)..=(c[2] + 1).min(CELLS[2] - 1) {
                for y in c[1].saturating_sub(1)..=(c[1] + 1).min(CELLS[1] - 1) {
                    let row = (z * CELLS[1] + y) * CELLS[0];
                    let from = starts[row + c[0].saturating_sub(1)] as usize;
                    let to = starts[row + (c[0] + 1).min(CELLS[0] - 1) + 1] as usize;
                    // Con celdas llenas mira unos cuantos de cada fila.
                    let skip = ((to - from) / 4).max(1);
                    for (k, other) in sorted[from..to].iter().enumerate().step_by(skip) {
                        if from + k == i {
                            continue;
                        }
                        let d = [0, 1, 2].map(|a| other.at[a] - me.at[a]);
                        let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                        if d2 > CELL * CELL {
                            continue;
                        }
                        for a in 0..3 {
                            push[a] -= d[a] / (d2 + 4e-4);
                            heading[a] += other.speed[a];
                            middle[a] += d[a];
                        }
                        seen += 1;
                        if seen >= NEAR {
                            break 'look;
                        }
                    }
                }
            }
            let share = 1.0 / seen.max(1) as f32;
            let mut force = [0.0_f32; 3];
            // Lejos del punto que persigue el grupo, regresa; cerca, vuela libre.
            let home = [0, 1, 2].map(|a| lead[a] - me.at[a]);
            let away = length([home[0] * 0.55, home[1] * 1.25, home[2]]);
            let call = 9.0 * (away - 0.26 / (0.6 + 0.4 * together)).max(0.0) / away.max(1e-3);
            for a in 0..3 {
                if seen > 0 {
                    force[a] += push[a] * share * 0.10
                        + (heading[a] * share - me.speed[a]) * 3.2
                        + middle[a] * share * 5.0 * together;
                }
                force[a] += home[a] * call;
                // Pared suave antes de salir de la rejilla.
                let over = me.at[a].abs() - half[a] * 0.86;
                if over > 0.0 {
                    force[a] -= over * 30.0 * me.at[a].signum();
                }
            }
            // Vuelo irregular, para que no se vea como un bloque.
            let drift = f.time * 0.9 + me.seed * 40.0;
            force[0] += 0.35 * drift.sin();
            force[1] += 0.35 * (drift * 1.3).cos();
            force[2] += 0.35 * (drift * 0.8).sin();
            let mut alarm = me.alarm * (-dt * 2.6).exp();
            for s in &self.swarm.scares {
                let d = [0, 1, 2].map(|a| me.at[a] - s.from[a]);
                let dist = length(d).max(1e-3);
                let hit = (-((dist - s.radius) * 11.0).powi(2)).exp() * s.force / (1.0 + dist);
                alarm = alarm.max(hit.min(1.0));
                for a in 0..3 {
                    force[a] += d[a] / dist * hit * 7.0;
                }
            }
            let mut speed = [0, 1, 2].map(|a| me.speed[a] + force[a] * dt);
            // Velocidad de crucero: ni se frenan ni se disparan.
            let now = length(speed).max(1e-4);
            let goal = cruise * (0.8 + 0.4 * me.seed) + 0.40 * alarm;
            let fit = (now + (goal - now) * (1.0 - (-dt * 4.0).exp())).min(2.4) / now;
            speed = speed.map(|v| v * fit);
            *bird = Bird {
                at: [0, 1, 2].map(|a| me.at[a] + speed[a] * dt),
                speed,
                alarm,
                seed: me.seed,
            };
        }

        let (cx, cy) = f.center();
        let custom = palette::custom(cfg);
        let size = 0.0085 * cfg.particles_size * f.height;
        for far in [true, false] {
            for (i, b) in birds.iter().enumerate() {
                if (b.at[2] < 0.0) != far {
                    continue;
                }
                let near = 1.9 / (1.9 - b.at[2]);
                let at =
                    (cx + b.at[0] * near * f.height * 0.95, cy + b.at[1] * near * f.height * 0.95);
                // Hacia dónde vuela, visto en pantalla; de frente se acorta.
                let pace = length(b.speed).max(1e-4);
                let (ux, uy) = (b.speed[0] / pace, b.speed[1] / pace);
                let flat = (ux * ux + uy * uy).sqrt().max(0.25);
                let (ux, uy) = (ux / flat, uy / flat);
                let long = size * near * flat.max(0.45);
                // Aleteo: más rápido con el susto.
                let flap = (f.time * (13.0 + 9.0 * b.seed) + i as f32 * 1.7 + 6.0 * b.alarm).sin();
                let span = size * near * (0.55 + 0.45 * flap);
                let nose = (at.0 + ux * long, at.1 + uy * long);
                let tail = (at.0 - ux * long * 0.35, at.1 - uy * long * 0.35);
                let wing = |side: f32| {
                    (
                        at.0 - ux * long * 0.75 - uy * span * side,
                        at.1 - uy * long * 0.75 + ux * span * side,
                    )
                };
                let band = self.echo_at(b.seed, 0.0);
                let depth = (0.95 + 0.6 * b.at[2]).clamp(0.45, 1.4);
                // Fríos en calma; el susto los enciende.
                let rgb = match &custom {
                    Some(colors) => {
                        palette::cycle3(colors, self.hue + 0.25 * b.seed + 0.33 * b.alarm)
                    }
                    None => {
                        let calm = hsl_to_rgb(0.52 + 0.12 * b.seed + self.drift(), 0.95, 0.55);
                        let hot = [1.0, 0.55, 0.18];
                        [0, 1, 2].map(|c| calm[c] + (hot[c] - calm[c]) * (1.6 * b.alarm).min(1.0))
                    }
                };
                let k = depth * (0.55 + 0.9 * band + 1.0 * b.alarm);
                let (lit, dark) = (scale_rgb(rgb, k), scale_rgb(rgb, k * 0.45));
                push_tri(out, nose, wing(1.0), tail, lit, dark, lit);
                push_tri(out, nose, tail, wing(-1.0), lit, lit, dark);
            }
        }
        self.swarm.birds = birds;
        self.swarm.sorted = sorted;
        self.swarm.starts = starts;
        self.trail(remap_trail(cfg.fx_trail, 0.2, 0.93), 1.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AnalysisFrame;
    use crate::visual::VisualCfg;

    /// Con audio al máximo, ajustes extremos y cuadros largos nada se va a
    /// infinito, y cada escena cabe en el presupuesto de vértices.
    #[test]
    fn swarms_stay_finite_and_in_budget() {
        let max = |preset| {
            let mut cfg = VisualCfg::defaults_for(preset);
            cfg.sensitivity = 20.0;
            cfg.particles_grid = u32::MAX;
            cfg.particles_shock = 99.0;
            cfg.silk_threads = u32::MAX;
            cfg.silk_burst = 99.0;
            cfg.silk_speed = 99.0;
            cfg.shapes_points = u32::MAX;
            cfg.shapes_scatter = 99.0;
            cfg.flock_birds = u32::MAX;
            cfg.flock_speed = 99.0;
            cfg.flock_scare = 99.0;
            cfg.flock_cohesion = 99.0;
            cfg.clamp();
            cfg
        };
        let loud = AnalysisFrame {
            bands: vec![1.0; 64],
            level: 1.0,
            beat: true,
            beat_strength: 1.0,
            ..AnalysisFrame::default()
        };
        for preset in
            [VisualPreset::Particles, VisualPreset::Silk, VisualPreset::Shapes, VisualPreset::Flock]
        {
            let cfg = max(preset);
            let mut stage = StageState::new();
            let mut out = Vec::new();
            for i in 0..60 {
                out.clear();
                let frame = Frame {
                    analysis: &loud,
                    cfg: &cfg,
                    width: 1920.0,
                    height: 1080.0,
                    time: i as f32 * 0.1,
                    dt: 0.1,
                    ppp: 1.0,
                };
                stage.build(&mut out, &frame);
                assert!(!out.is_empty(), "{preset:?} no dibuja");
                assert!(out.len() <= crate::render::wave::MAX_VERTICES, "{preset:?} {}", out.len());
                assert!(
                    out.iter().all(|v| v.position.iter().chain(&v.color).all(|n| n.is_finite())),
                    "{preset:?} cuadro {i}"
                );
            }
        }
    }

    /// Todas las figuras caben en la pantalla.
    #[test]
    fn shapes_fit() {
        let mut stage = StageState::new();
        for shape in 0..SHAPES {
            for _ in 0..2000 {
                let (a, b, c) = (stage.random(), stage.random(), stage.random());
                assert!(length(shape_point(shape, a, b, c)) < 1.25, "figura {shape}");
            }
        }
    }
}
