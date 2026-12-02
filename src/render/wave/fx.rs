//! Presets con feedback: Anillo líquido por bandas, Scope, Niagara, Windmill,
//! X Marca y Partículas. Scope, Niagara, Windmill y X Marca son recreaciones
//! originales inspiradas en Windows Media Player (hechas a partir de observar
//! su salida, sin código de Microsoft).
//!
//! Cada builder dibuja su geometría en `out` y devuelve los parámetros del
//! feedback de GPU (`alchemy.wgsl`), que convierte los trazos en estelas.

use std::f32::consts::{PI, TAU};

use bytemuck::Zeroable;

use super::{Vertex, hsl_to_rgb, push_disc, push_segment, push_tri, resample_bands, scale_rgb};
use crate::audio::AnalysisFrame;
use crate::config::{VisualCfg, VisualPreset};
use crate::render::alchemy::FeedbackParams;
use crate::render::palette;

/// Lo que todos los builders necesitan del frame.
pub struct Frame<'a> {
    pub analysis: &'a AnalysisFrame,
    pub cfg: &'a VisualCfg,
    pub width: f32,
    pub height: f32,
    pub time: f32,
    pub ppp: f32,
}

impl Frame<'_> {
    fn min_dim(&self) -> f32 {
        self.width.min(self.height)
    }
    fn center(&self) -> (f32, f32) {
        (self.width * 0.5, self.height * 0.5)
    }
}

/// Los presets de WMP corren a ~30 cuadros por segundo; sus constantes
/// medidas están expresadas por cuadro a esa tasa.
const WMP_FPS: f32 = 30.0;
/// Windmill: giro del aspa en rad/s (medido: ~8 °/s, antihorario).
/// La distancia de emisión de Niagara (0.406), su contracción (0.93) y la
/// media anchura de la franja de Windmill (0.095) son ahora ajustes del
/// preset, con esos valores medidos por defecto.
const WINDMILL_SPIN: f32 = 0.14;

/// Un nodo de la malla de Partículas: posición, velocidad y reposo.
#[derive(Clone, Copy)]
struct MeshNode {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    rest_x: f32,
    rest_y: f32,
}

pub struct FxState {
    last_time: f32,
    dt: f32,
    hue: f32,
    bands: Vec<f32>,
    /// Golpe propio: 1 en el beat, cae en ~180 ms. La fuerza del golpe
    /// (`beat_strength`) escala el empujón.
    kick: f32,
    rng: u32,
    // Niagara y Windmill
    windmill_angle: f32,
    // X Marca
    x_angle: f32,
    /// Dirección del giro del líquido; el beat la voltea al azar (y la X
    /// gira en contra).
    x_dir: f32,
    /// Paleta de 4 colores de Ambience, con su crossfade entre sets.
    pal_cur: [[f32; 3]; 4],
    pal_from: [[f32; 3]; 4],
    pal_to: [[f32; 3]; 4],
    pal_set: usize,
    pal_fade: f32,
    pal_rate: f32,
    pal_countdown: f32,
    // Partículas (malla)
    mesh: Vec<MeshNode>,
    mesh_grid: u32,
    mesh_aspect: f32,
    mesh_cols: usize,
    mesh_rows: usize,
    /// Radio de la onda de choque que recorre la malla (0 = inactiva).
    shock_r: f32,
    shock_force: f32,
    // Espigas
    spike_angle: f32,
    // Esfera
    sphere_rx: f32,
    sphere_ry: f32,
    /// Nube de puntos de la esfera y el nº de bandas con que se armó.
    sphere_nodes: Vec<SphereNode>,
    /// Llave de reconstrucción: zonas y densidad cuantizada.
    sphere_key: u64,
    /// Enlaces por punto de la red: 3 (derecha + 2 arriba), 2 o 1 (derecha).
    /// Baja en mallas densas para caber en el presupuesto de vértices.
    sphere_links: u32,
    // Gravedad
    /// Picos vivos: en cada golpe nace uno al azar, se apilan y se apagan.
    peaks: Vec<Peak>,
    /// Al entrar a la escena se limpian picos y resortes (la nube de
    /// puntos la comparte con Esfera).
    pull_fresh: bool,
    /// Tono único de la malla: en cada golpe salta `pull_hue_to` un paso
    /// áureo por la paleta y `pull_hue` lo alcanza con un fundido corto.
    pull_hue: f32,
    pull_hue_to: f32,
    // Atractor
    /// Sistema integrado en curso; `u32::MAX` fuerza el re-sembrado inicial.
    att_system: u32,
    /// Punto actual de cada trayectoria.
    att_p: Vec<[f32; 3]>,
    /// Cola de puntos de cada trayectoria.
    att_tail: Vec<Vec<[f32; 3]>>,
}

/// Un punto de la esfera de partículas: posición esférica fija, la banda
/// que le toca por su zona y un resorte radial que la infla cuando suena.
#[derive(Clone, Copy)]
struct SphereNode {
    /// Latitud -PI/2..PI/2.
    theta: f32,
    /// Longitud 0..TAU.
    phi: f32,
    /// Índice de la banda que representa su zona (para el color).
    band: usize,
    /// Mezcla de bandas: los 4 semilleros de zona más cercanos con peso
    /// suave (normalizado). La energía que mueve el punto sale de la
    /// mezcla, así la deformación es continua y las zonas no se ven como
    /// parches con escalón en la frontera.
    mix_band: [usize; 4],
    mix_w: [f32; 4],
    /// Distancia angular al centro de su zona, en radios de zona. De aquí
    /// sale el peso del modo pulso, cuyo núcleo (meseta) lo gradúa el
    /// ajuste "ancho de punta".
    dn: f32,
    /// Vecino derecho en su fila (la fila cierra sobre sí misma) y hasta
    /// dos vecinos de la fila adyacente: los enlaces de la red.
    /// `u32::MAX` cuando no hay fila arriba.
    link_r: u32,
    link_up: [u32; 2],
    /// Offset radial del resorte (fracción del radio base).
    dr: f32,
    vdr: f32,
    /// Deslize tangencial acumulado: cuánto jaló la red hacia los picos
    /// (vector en el espacio local, fracción del radio base).
    ts: [f32; 3],
    /// Energía visual del cuadro anterior: fuerza del pico + jalón. La
    /// usa el dibujo para encender y calentar los puntos jalados.
    fe: f32,
}

/// Punto de la esfera ya proyectado: posición en pantalla, color base,
/// profundidad y estado del resorte. Una sola proyección alimenta los
/// puntos y sus enlaces.
#[derive(Clone, Copy)]
struct SphereProj {
    x: f32,
    y: f32,
    rgb: [f32; 3],
    persp: f32,
    dr: f32,
    e: f32,
}

/// Un pico de Gravedad: dirección unitaria sobre la esfera en su espacio
/// local (gira con ella), el instante en que nació y la fuerza del golpe
/// que lo creó.
#[derive(Clone, Copy)]
struct Peak {
    dir: [f32; 3],
    born: f32,
    amp: f32,
}

impl FxState {
    pub fn new() -> Self {
        let (from, to, set) = Self::initial_palette();
        Self {
            last_time: 0.0,
            dt: 1.0 / 60.0,
            hue: 0.0,
            bands: Vec::with_capacity(64),
            kick: 0.0,
            rng: 0x2545_F491,
            windmill_angle: 0.0,
            x_angle: PI * 0.25,
            x_dir: 1.0,
            pal_cur: from,
            pal_from: from,
            pal_to: to,
            pal_set: set,
            pal_fade: 1.0,
            pal_rate: 1.0,
            pal_countdown: 120.0,
            mesh: Vec::new(),
            mesh_grid: 0,
            mesh_aspect: 0.0,
            mesh_cols: 0,
            mesh_rows: 0,
            shock_r: f32::INFINITY,
            shock_force: 0.0,
            spike_angle: 0.0,
            sphere_rx: 0.35,
            sphere_ry: 0.0,
            sphere_nodes: Vec::new(),
            sphere_key: 0,
            sphere_links: 3,
            peaks: Vec::new(),
            pull_fresh: false,
            pull_hue: 0.0,
            pull_hue_to: 0.0,
            att_system: u32::MAX,
            att_p: Vec::new(),
            att_tail: Vec::new(),
        }
    }

    /// xorshift32 en [0, 1).
    fn random(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    // ------------------------------------------------------------------
    // Paleta de Ambience (WMP): 26 sets de 4 colores; las visualizaciones
    // funden entre sets al azar. X Marca usa los sets 13..25 (los de la
    // segunda mitad, con el rojo primero). Los colores de fábrica salen del
    // port de wmp-legacy-visualizers (0x00BBGGRR).
    // ------------------------------------------------------------------

    /// Un set de la tabla `PALS` original, convertido a RGB 0..1.
    fn wmp_set(set: usize) -> [[f32; 3]; 4] {
        const HUES: [[u32; 2]; 7] = [
            [0xff0000, 0xff9070], // azul + tinte claro
            [0x00ff00, 0x70ff90], // verde
            [0x0000ff, 0x7090ff], // rojo
            [0xff00ff, 0xff70ff], // magenta
            [0xffff00, 0xffff70], // amarillo
            [0x00ffff, 0x70ffff], // cian
            [0xffffff, 0xffffff], // blanco
        ];
        let rgb = |c: u32| {
            [
                (c & 0xff) as f32 / 255.0,
                ((c >> 8) & 0xff) as f32 / 255.0,
                ((c >> 16) & 0xff) as f32 / 255.0,
            ]
        };
        let dark = |c: u32| rgb(c & 0x606060);
        let white = [1.0, 1.0, 1.0];
        let black = [0.0, 0.0, 0.0];
        match set {
            0..=6 => {
                let [m, l] = HUES[set];
                [dark(m), rgb(l), dark(m), white]
            }
            7..=12 => {
                let j = set - 7;
                let [m, _] = HUES[j];
                [black, rgb(m), black, white]
            }
            13..=19 => {
                let j = if set - 13 < 3 {
                    2 - (set - 13)
                } else {
                    set - 13
                };
                let [m, l] = HUES[j];
                let light = if j == 6 { [0.63, 0.63, 0.63] } else { rgb(l) };
                [dark(m), light, light, white]
            }
            _ => {
                let j = (set - 20).min(5);
                let [m, _] = HUES[j];
                [black, rgb(m), rgb(m), white]
            }
        }
    }

    /// Set inicial: uno del grupo de X Marca, ya aplicado.
    fn initial_palette() -> ([[f32; 3]; 4], [[f32; 3]; 4], usize) {
        let set = Self::wmp_set(13);
        (set, set, 13)
    }

    /// El scheduler de paletas del original: cada `rand()%500+100` cuadros de
    /// WMP elige otro set del grupo y funde a él en `rand()%800+200` cuadros.
    fn schedule_palette(&mut self) {
        if self.pal_countdown > 0.0 {
            self.pal_countdown -= self.wmp_frames();
            return;
        }
        if self.pal_fade < 1.0 {
            self.pal_fade = (self.pal_fade + self.pal_rate).min(1.0);
            for k in 0..4 {
                for c in 0..3 {
                    self.pal_cur[k][c] = self.pal_from[k][c]
                        + (self.pal_to[k][c] - self.pal_from[k][c]) * self.pal_fade;
                }
            }
            return;
        }
        let next = 13 + (self.random() * 13.0) as usize % 13;
        if next != self.pal_set {
            self.pal_from = self.pal_cur;
            self.pal_to = Self::wmp_set(next);
            self.pal_set = next;
            self.pal_fade = 0.0;
            self.pal_rate = 1.0 / (200.0 + self.random() * 800.0);
        }
        self.pal_countdown = 100.0 + self.random() * 500.0;
    }

    /// Color de la paleta en la posición `t` 0..1 del degradado
    /// (0..0.5: c0→c1; 0.5..1: c2→c3), como los índices 1..254 del original.
    fn pal_color(&self, t: f32) -> [f32; 3] {
        let t = t.clamp(0.0, 1.0);
        let (a, b, u) = if t < 0.5 {
            (self.pal_cur[0], self.pal_cur[1], t * 2.0)
        } else {
            (self.pal_cur[2], self.pal_cur[3], (t - 0.5) * 2.0)
        };
        [
            a[0] + (b[0] - a[0]) * u,
            a[1] + (b[1] - a[1]) * u,
            a[2] + (b[2] - a[2]) * u,
        ]
    }

    /// Dibuja el preset y devuelve el feedback. Los presets sin feedback
    /// devuelven parámetros en cero (no se usan).
    pub fn build(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        self.dt = (f.time - self.last_time).clamp(0.001, 0.1);
        self.last_time = f.time;
        self.hue = (self.hue + self.dt * 0.02 * f.cfg.color_cycle).rem_euclid(1.0);
        if f.analysis.beat {
            // La fuerza del golpe escala el empujón: no todos los beats pegan igual.
            self.kick = self
                .kick
                .max(0.55 + 0.45 * f.analysis.beat_strength.clamp(0.0, 1.0));
        } else {
            self.kick *= (-self.dt * 5.5).exp();
        }
        match f.cfg.preset {
            VisualPreset::WaveRing => self.ring(out, f),
            VisualPreset::Scope => self.scope(out, f),
            VisualPreset::Niagara => self.niagara(out, f),
            VisualPreset::Windmill => self.windmill(out, f),
            VisualPreset::XMarks => self.xmarks(out, f),
            VisualPreset::Particles => self.particles(out, f),
            VisualPreset::Corona => self.corona(out, f),
            VisualPreset::Spikes => self.spikes(out, f),
            VisualPreset::Sphere => self.sphere(out, f),
            VisualPreset::Gravity => self.gravity(out, f),
            VisualPreset::Plenoptic => self.plenoptic(out, f),
            VisualPreset::Attractor => self.attractor(out, f),
            VisualPreset::WavyForm3 | VisualPreset::Alchemy | VisualPreset::Ambience => {
                FeedbackParams::zeroed()
            }
        }
    }

    /// Frames a 60 fps que representa este `dt` (los parámetros del
    /// feedback están pensados por frame).
    fn frames(&self) -> f32 {
        (self.dt * 60.0).clamp(0.0, 6.0)
    }

    fn feedback(&self, trail: f32) -> FeedbackParams {
        FeedbackParams {
            resolution: [1.0, 1.0],
            zoom: 1.0,
            fade: trail.clamp(0.5, 0.995).powf(self.frames()),
            blur: 1.0,
            inject: 0.6,
            ..FeedbackParams::zeroed()
        }
    }

    // ------------------------------------------------------------------
    // Anillo: un anillo de onda por rango de frecuencia + estela líquida.
    // ------------------------------------------------------------------

    fn ring(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let a = f.analysis;
        let wave = &a.waveform;
        let n = wave.len();
        let rings = f.cfg.ring_bands.max(1) as usize;
        resample_bands(&a.bands, rings, &mut self.bands);
        if n < 2 || self.bands.len() < rings {
            return self.feedback(f.cfg.ring_trail);
        }

        let (cx, cy) = f.center();
        let outer = f.min_dim() * 0.5 * f.cfg.ring_radius;
        let inner = outer * f.cfg.ring_inner;
        let sensitivity = f.cfg.sensitivity.max(0.0) / 1.5;
        let rotation = f.time * f.cfg.ring_rotation * TAU;
        let base_hw = (f.cfg.line_width * f.ppp * 0.5).max(0.6);
        let steps = f.cfg.ring_steps.max(8) as usize;
        let custom = palette::custom(f.cfg);

        for k in 0..rings {
            let t = if rings > 1 {
                k as f32 / (rings - 1) as f32
            } else {
                0.5
            };
            let energy = self.bands[k];
            // Graves al centro (respiran más), agudos afuera.
            let radius = (inner + (outer - inner) * t) * (1.0 + 0.10 * energy * (1.0 - t));
            let amp = f.min_dim() * f.cfg.ring_amplitude * (0.2 + 1.2 * energy) * sensitivity;
            let dir = if k % 2 == 0 { 1.0 } else { -1.0 };
            let spin = rotation * (1.0 + 0.35 * k as f32) * dir;
            // Color por banda: magenta en graves → cian en agudos.
            let color = match &custom {
                Some(colors) => scale_rgb(
                    palette::cycle3(colors, t * 0.67 + self.hue * 0.3),
                    0.75 + 0.7 * energy,
                ),
                None => {
                    let hue = (0.92 - 0.45 * t + self.hue * 0.3).rem_euclid(1.0);
                    scale_rgb(hsl_to_rgb(hue, 0.9, 0.38 + 0.32 * energy), 1.25)
                }
            };
            let hw = base_hw * (1.0 + 0.8 * energy);

            let point = |s: usize| {
                let u = s as f32 / steps as f32;
                // Ida y vuelta sobre la onda: cierra sin costura. Cada anillo
                // empieza en otra zona de la onda para que no se repitan.
                let m = 1.0 - (2.0 * u - 1.0).abs();
                let idx = ((m * 0.5 + 0.25 * t) * (n - 1) as f32) as usize % n;
                let r = (radius + wave[idx] * amp * 2.5).max(2.0);
                let ang = u * TAU + spin;
                (cx + r * ang.cos(), cy + r * ang.sin())
            };
            for s in 0..steps {
                push_segment(out, point(s), point(s + 1), color, color, hw);
            }
        }

        // Estela líquida: tinta en agua que ondula y se expande despacio.
        let bass = self.bands[0];
        let frames = self.frames();
        let flow = f.cfg.ring_flow;
        FeedbackParams {
            zoom: (1.0 + (0.001 + 0.003 * bass) * flow).powf(frames),
            rotation: 0.0015 * flow * frames,
            swirl: 0.003 * flow * frames,
            warp_amp: 0.0015 * flow * frames.min(2.0),
            warp_freq: 7.0,
            time: f.time,
            // Inyección baja: el anillo actual se ve nítido y la estela no se
            // acumula hasta difuminarlo todo.
            inject: 0.45,
            ..self.feedback(f.cfg.ring_trail)
        }
    }

    // ------------------------------------------------------------------
    // Scope: osciloscopio de la forma de onda con estela.
    // ------------------------------------------------------------------

    fn scope(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let wave = &f.analysis.waveform;
        let n = wave.len();
        if n < 2 {
            return self.feedback(f.cfg.fx_trail);
        }
        let (_, cy) = f.center();
        let amp = f.height * f.cfg.scope_height * f.cfg.sensitivity.max(0.0) / 1.5;
        let hw = (f.cfg.line_width * f.ppp * 0.75).max(0.8);
        let level = f.analysis.level.clamp(0.0, 1.0);
        let custom = palette::custom(f.cfg);
        let step = (n / 512).max(1);
        // Espejo: una segunda onda invertida, con el tono corrido.
        let passes: &[(f32, f32)] = if f.cfg.scope_mirror {
            &[(1.0, 0.0), (-1.0, 0.5)]
        } else {
            &[(1.0, 0.0)]
        };
        for &(sign, shift) in passes {
            let mut prev: Option<((f32, f32), [f32; 4])> = None;
            for i in (0..n).step_by(step) {
                let u = i as f32 / (n - 1) as f32;
                let p = (u * f.width, cy + sign * wave[i] * amp);
                let t = (self.hue + 0.25 * u + shift).rem_euclid(1.0);
                let rgb = match &custom {
                    Some(colors) => palette::cycle3(colors, t),
                    None => palette::sample(palette::ALCHEMY, t),
                };
                let c = scale_rgb(rgb, 0.8 + 0.6 * level);
                if let Some((pp, pc)) = prev {
                    push_segment(out, pp, p, pc, c, hw);
                }
                prev = Some((p, c));
            }
        }
        let frames = self.frames();
        FeedbackParams {
            // Las copias anteriores se abren hacia afuera y se apagan.
            zoom: f.cfg.scope_expand.powf(frames),
            blur: f.cfg.scope_blur,
            inject: 0.7,
            ..self.feedback(f.cfg.fx_trail * 0.97)
        }
    }

    // ------------------------------------------------------------------
    // Niagara y Windmill (Ambience de WMP) trabajan con intensidad + paleta:
    // el feedback guarda la intensidad en el alfa y la colorea con
    // `base → mid → high`. La geometría escribe intensidad en gris (canal
    // rojo) y la franja de Windmill borra con color negativo.
    // ------------------------------------------------------------------

    /// Cuadros de WMP (30 fps) que representa este `dt`.
    fn wmp_frames(&self) -> f32 {
        (self.dt * WMP_FPS).clamp(0.0, 3.0)
    }

    /// Niagara: cada cuadro nace a cada lado una línea vertical (la forma de
    /// onda de pie, en espejo) con brillo según el volumen; el feedback
    /// contrae la imagen en horizontal hacia el centro, así las líneas viajan
    /// hacia adentro, se juntan y se apagan sin llegar a tocarse.
    fn niagara(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let (w, h) = (f.width, f.height);
        let cx = w * 0.5;
        let level = f.analysis.level.clamp(0.0, 1.0);
        // Como en el original, solo los golpes emiten: entre beats casi nada,
        // así quedan pocas líneas separadas en vez de un peine continuo.
        // Una sola línea por golpe: solo el cuadro del beat emite.
        let intensity = if f.analysis.beat {
            (0.75 + 0.5 * level).min(1.0)
        } else if f.cfg.niagara_continuous {
            level * 0.8
        } else {
            0.0
        };
        if intensity < 0.02 {
            return self.niagara_feedback(f);
        }
        let gray = [intensity, intensity, intensity, 1.0];
        let wave = &f.analysis.waveform;
        let n = wave.len().max(1);
        let amp = w * 0.05 * f.cfg.sensitivity.max(0.0) / 1.5;
        let points = f.cfg.niagara_steps.max(2) as usize;
        let line = f.cfg.niagara_line;
        let sample = |k: usize| wave.get(k * (n - 1) / (points - 1)).copied().unwrap_or(0.0);
        for sign in [-1.0_f32, 1.0] {
            // Espejo: el lado derecho invierte la onda.
            let x_emit = cx + sign * w * f.cfg.niagara_emit;
            // Escalones: tramos verticales unidos por saltos horizontales.
            let x_at = |k: usize| x_emit + sign * sample(k) * amp;
            for k in 0..points - 1 {
                let (y0, y1) = (
                    h * k as f32 / (points - 1) as f32,
                    h * (k + 1) as f32 / (points - 1) as f32,
                );
                let x = x_at(k);
                push_segment(out, (x, y0), (x, y1), gray, gray, line);
                push_segment(out, (x, y1), (x_at(k + 1), y1), gray, gray, line);
            }
        }
        self.niagara_feedback(f)
    }

    fn niagara_feedback(&self, f: &Frame<'_>) -> FeedbackParams {
        let frames = self.wmp_frames();
        let speed = f.cfg.niagara_speed;
        let (base, mid, high) = custom_wmp(f.cfg)
            .unwrap_or_else(|| wmp_palette(self.hue * 0.3, PaletteStyle::Contrast));
        FeedbackParams {
            // Las líneas avanzan a pulsos: en el golpe la contracción se
            // acelera y entre golpes casi se detiene.
            stretch: [
                f.cfg
                    .niagara_squeeze
                    .powf(frames * speed * (0.35 + 1.8 * self.kick)),
                1.0,
            ],
            // Y ondulan con el golpe: desplazamiento horizontal según la
            // altura, que se apaga junto con el kick.
            warp_amp: 0.0025 * self.kick,
            warp_freq: 11.0,
            time: f.time * 3.0,
            // `fx_trail` por defecto (0.93) da el decaimiento medido (~0.95).
            fade: remap_trail(f.cfg.fx_trail, 0.88, 0.98).powf(frames),
            blur: 0.8,
            inject: 1.0,
            palette: 1.0,
            base,
            mid,
            high,
            zoom: 1.0,
            resolution: [1.0, 1.0],
            ..FeedbackParams::zeroed()
        }
    }

    /// Windmill: una franja gira despacio por el centro (~8 °/s) y borra la
    /// intensidad a su paso; sus bordes inyectan la forma de onda. Lo que
    /// queda se difunde (blur grande, casi sin decaer) y forma la nube.
    fn windmill(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let speed = f.cfg.windmill_speed;
        let prev_angle = self.windmill_angle;
        // Antihorario en pantalla (y hacia abajo): el ángulo decrece.
        self.windmill_angle -= self.dt * WINDMILL_SPIN * speed * (1.0 + 0.6 * self.kick);
        let turned = self.windmill_angle - prev_angle;

        let (cx, cy) = f.center();
        let reach = (f.width * f.width + f.height * f.height).sqrt();
        let (sin, cos) = self.windmill_angle.sin_cos();
        let (ux, uy) = (cos, sin);
        let (vx, vy) = (-sin, cos);
        let at = |s: f32, t: f32| (cx + ux * s + vx * t, cy + uy * s + vy * t);
        // La franja respira con el golpe en proporción a su ancho: con ancho
        // 0 las aspas siguen pegadas.
        let width = f.cfg.windmill_width.max(0.0);
        let half = f.height * width * (1.0 + 0.45 * self.kick);

        let wave = &f.analysis.waveform;
        let n = wave.len().max(1);
        let amp = f.height
            * f.cfg.windmill_amplitude
            * (1.0 + 2.0 * self.kick)
            * f.cfg.sensitivity.max(0.0)
            / 1.5;
        // Juntar: 0 = cada borde lleva la onda en espejo (se abren entre sí),
        // 1 = los dos bordes siguen la misma onda, en paralelo.
        let join = f.cfg.windmill_join.clamp(0.0, 1.0);
        const STEPS: usize = 120;
        let sample = |i: usize| {
            let u = i as f32 / STEPS as f32;
            wave.get((u * (n - 1) as f32) as usize)
                .copied()
                .unwrap_or(0.0)
        };
        // Desplazamiento perpendicular de un borde en el punto `i`.
        let edge = |sign: f32, i: usize, extra: f32| {
            let shift = sample(i) * amp * (sign * (1.0 - join) + join);
            sign * (half + extra) + shift
        };
        let along = |i: usize| -reach + 2.0 * reach * i as f32 / STEPS as f32;

        // Borrado: solo entre las dos ondas internas, no un rectángulo, así
        // no queda negro entre el borde de la franja y la onda.
        let erase = [-1.0, -1.0, -1.0, 1.0];
        for i in 0..STEPS {
            let (s0, s1) = (along(i), along(i + 1));
            let (lo0, hi0) = (edge(-1.0, i, 0.0), edge(1.0, i, 0.0));
            let (lo1, hi1) = (edge(-1.0, i + 1, 0.0), edge(1.0, i + 1, 0.0));
            if hi0 - lo0 <= 0.5 && hi1 - lo1 <= 0.5 {
                continue;
            }
            let (a, b, c, d) = (at(s0, lo0), at(s1, lo1), at(s1, hi1), at(s0, hi0));
            push_tri(out, a, b, c, erase, erase, erase);
            push_tri(out, a, c, d, erase, erase, erase);
        }

        // Bordes: forma de onda en líneas dobles, intensidad alta.
        let lines = f.cfg.windmill_edge_lines.max(1);
        let gap = f.height * f.cfg.windmill_edge_gap;
        for sign in [-1.0_f32, 1.0] {
            for j in 0..lines {
                // La primera línea es la más brillante; las demás se apagan.
                let v = 1.0 - 0.3 * j.min(1) as f32 - 0.1 * j.saturating_sub(1) as f32;
                let color = [v, v, v, 1.0];
                let extra = gap * j as f32;
                let point = |i: usize| at(along(i), edge(sign, i, extra));
                for i in 0..STEPS {
                    push_segment(out, point(i), point(i + 1), color, color, 1.0);
                }
            }
        }

        let frames = self.wmp_frames();
        let (base, mid, high) =
            custom_wmp(f.cfg).unwrap_or_else(|| wmp_palette(self.hue * 0.3, PaletteStyle::Mono));
        FeedbackParams {
            // La nube gira más lento que el aspa: la franja la barre.
            rotation: turned * 0.5,
            // `fx_trail` por defecto (0.93) da ~0.994: la nube casi no decae.
            fade: remap_trail(f.cfg.fx_trail, 0.96, 0.995).powf(frames),
            blur: f.cfg.windmill_blur,
            // Ondulación: rompe la nube en manchas como en el original.
            // Más ondulación en el golpe: los bordes de la nube se rompen en
            // jirones en vez de quedar lisos al separarse de la franja.
            warp_amp: 0.003 + 0.008 * self.kick,
            warp_freq: 13.0,
            time: f.time,
            inject: 1.0,
            palette: 1.0,
            erase: 1.0,
            base,
            mid,
            high,
            zoom: 1.0,
            resolution: [1.0, 1.0],
            ..FeedbackParams::zeroed()
        }
    }

    // ------------------------------------------------------------------
    // X Marca: recreación fiel del original de WMP (Ambience · X Marks the
    // Spot, medida cuadro a cuadro sobre el port de wmp-legacy-visualizers).
    //
    // El warp es un zoom hacia adentro constante (amt = w*0.01 px por cuadro
    // en la mitad de la diagonal) con rotación de ±0.03 rad/cuadro que el
    // golpe voltea al azar (1 de cada 5); la X — dos spinScopes cruzados a
    // 90°, canal L y R — solo se dibuja en los golpes y gira ±0.01 rad/cuadro
    // EN CONTRA del líquido. Completan el cuadro los sparkles (cruces
    // dispersas, 1 de cada 5 golpes), el flash blanco (1 de cada 20), el
    // borde y la paleta de 4 colores con crossfade entre los sets de WMP.
    // ------------------------------------------------------------------

    /// `lineScope` del original: 256 muestras de la onda a lo largo de una
    /// línea, desplazadas perpendicular a ella; amplitud `amp` (píxeles).
    #[allow(clippy::too_many_arguments)]
    fn line_scope(
        &mut self,
        out: &mut Vec<Vertex>,
        wave: &[f32],
        a: f32,
        cx: f32,
        cy: f32,
        len: f32,
        amp: f32,
        color: [f32; 4],
        hw: f32,
    ) {
        let n = wave.len().max(2);
        let (sin_a, cos_a) = a.sin_cos();
        let (px, py) = (-sin_a, cos_a);
        let half = len * 0.5;
        let point = |i: usize| -> (f32, f32) {
            let u = i as f32 / 255.0;
            let idx = (u * (n - 1) as f32) as usize;
            // Nuestra onda es -1..1 (la del original era un byte 0..255):
            // centrada, de -amp/2 a amp/2.
            let v = wave[idx] * amp * 0.5;
            let along = u * len - half;
            (cx + cos_a * along + px * v, cy + sin_a * along + py * v)
        };
        let mut prev = point(0);
        for i in 1..256 {
            let p = point(i);
            push_segment(out, prev, p, color, color, hw);
            prev = p;
        }
    }

    /// Los "sparkles" del original: cruces de 5 px dispersas alrededor del
    /// centro. `k` es la densidad (fracción de la pantalla), con un tope para
    /// no rebasar el presupuesto de vértices en pantallas grandes.
    fn sparkles(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>, k: f32) {
        let (w, h) = (f.width, f.height);
        let arm = (f.ppp * 2.0).max(1.5);
        let arms = scale_rgb(self.pal_color(0.66), 1.0);
        let center = [1.0, 1.0, 1.0, 1.0];
        let count = ((w * h * k).round() as usize).min(800);
        for _ in 0..count {
            // Posición al azar, empujada hacia el centro por un factor de
            // 0..0.9 al azar (la misma regla del original).
            let rx = self.random() * (w - 2.0) - w * 0.5;
            let ry = self.random() * (h - 2.0) - h * 0.5;
            let px = w * 0.5 + rx * (self.random() * 0.9 + 0.1);
            let py = h * 0.5 + ry * (self.random() * 0.9 + 0.1);
            push_segment(
                out,
                (px - arm, py),
                (px + arm, py),
                arms,
                arms,
                f.ppp.max(0.7),
            );
            push_segment(
                out,
                (px, py - arm),
                (px, py + arm),
                arms,
                arms,
                f.ppp.max(0.7),
            );
            push_disc(out, (px, py), arm * 0.7, center, 6);
        }
    }

    fn xmarks(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        self.schedule_palette();
        let (w, h) = (f.width, f.height);
        let (cx, cy) = f.center();
        let level = f.analysis.level.clamp(0.0, 1.0);
        let spin = f.cfg.xmarks_spin;
        let wmp = self.wmp_frames();

        // --- Efectos del golpe: el original voltea la dirección del líquido
        // (1 de 5), suelta sparkles (1 de 5) y llena la pantalla de blanco
        // (1 de 20). ---
        if f.analysis.beat {
            if self.random() < 0.2 {
                self.x_dir = -self.x_dir;
            }
            if self.random() < 0.2 {
                self.sparkles(out, f, 0.004 * f.cfg.xmarks_sparkles);
            }
            if self.random() < 0.05 {
                let flash = [0.95, 0.95, 0.95, 1.0];
                let (r, b) = ((w * 0.5 + 1.0), (h * 0.5 + 1.0));
                push_tri(
                    out,
                    (cx - r, cy - b),
                    (cx + r, cy - b),
                    (cx + r, cy + b),
                    flash,
                    flash,
                    flash,
                );
                push_tri(
                    out,
                    (cx - r, cy - b),
                    (cx + r, cy + b),
                    (cx - r, cy + b),
                    flash,
                    flash,
                    flash,
                );
            }
        }

        // --- La X gira ±0.01 rad/cuadro, EN CONTRA del giro del líquido. ---
        self.x_angle += self.x_dir * 0.01 * spin * wmp;

        // --- Los spinScopes solo se dibujan en el golpe: la estela del warp
        // convierte cada golpe en el líquido. ---
        if f.analysis.beat {
            let wave = &f.analysis.waveform;
            let n = wave.len();
            if n >= 2 {
                let amp = h * f.cfg.xmarks_amplitude * f.cfg.sensitivity.max(0.0) / 1.5;
                let hw = (f.cfg.line_width * f.ppp).max(0.8);
                // Trazo casi blanco (el índice 0xfe del original), tintado por
                // la paleta del momento.
                let stroke = scale_rgb(self.pal_color(0.78), 1.1 + 0.3 * level);
                self.line_scope(out, wave, self.x_angle, cx, cy, w, amp, stroke, hw);
                self.line_scope(
                    out,
                    wave,
                    self.x_angle + PI * 0.5,
                    cx,
                    cy,
                    w,
                    amp,
                    stroke,
                    hw,
                );
            }
        }

        // --- Borde perimetral (border(1) del original), en el color oscuro. ---
        let border = scale_rgb(self.pal_cur[0], 0.9);
        let bw = (f.ppp * 1.4).max(1.0);
        push_segment(out, (0.0, 0.0), (w, 0.0), border, border, bw);
        push_segment(out, (0.0, h), (w, h), border, border, bw);
        push_segment(out, (0.0, 0.0), (0.0, h), border, border, bw);
        push_segment(out, (w, 0.0), (w, h), border, border, bw);

        // --- Feedback: zoom hacia adentro constante, rotación que alterna con
        // el golpe y la estela casi sin apagarse (el original decae 2 de 254
        // por cuadro). ---
        let r_half = (w * w + h * h).sqrt() * 0.5;
        let rate = (w * f.cfg.xmarks_zoom / r_half).clamp(0.0, 0.06);
        FeedbackParams {
            zoom: (1.0 + rate).powf(wmp),
            rotation: -self.x_dir * 0.03 * spin * wmp,
            warp_amp: 0.0008 * wmp.min(2.0),
            warp_freq: 3.0,
            time: f.time,
            hue_shift: 0.002 * f.cfg.color_cycle * self.frames(),
            blur: 0.9,
            inject: 0.65,
            fade: remap_trail(f.cfg.fx_trail, 0.965, 0.9945).powf(wmp),
            resolution: [1.0, 1.0],
            ..FeedbackParams::zeroed()
        }
    }

    // ------------------------------------------------------------------
    // Partículas: una malla de nodos unidos por muelles (como el Mesh Grid
    // de vizz.fm). Todos reaccionan juntos: los graves hinchan el centro, en
    // cada golpe una onda de choque recorre la malla desde el centro y los
    // agudos la hacen vibrar. Las aristas de la malla son las líneas.
    // ------------------------------------------------------------------

    /// (Re)construye la malla cuando cambia la rejilla o el aspecto.
    fn build_mesh(&mut self, aspect: f32, grid: u32) {
        let (rows, cols) = Self::mesh_dims(aspect, grid);
        let spacing = 1.0 / rows as f32;
        self.mesh.clear();
        self.mesh.reserve(rows * cols);
        for j in 0..rows {
            for i in 0..cols {
                let (x, y) = ((i as f32 + 0.5) * spacing, (j as f32 + 0.5) * spacing);
                self.mesh.push(MeshNode {
                    x,
                    y,
                    vx: 0.0,
                    vy: 0.0,
                    rest_x: x,
                    rest_y: y,
                });
            }
        }
        self.mesh_cols = cols;
        self.mesh_rows = rows;
        self.mesh_grid = grid;
        self.mesh_aspect = aspect;
    }

    /// Rejilla de la malla: `grid` puntos en el lado corto, con un tope de
    /// puntos totales (cada uno son 6 vértices y el presupuesto es de 120k).
    fn mesh_dims(aspect: f32, grid: u32) -> (usize, usize) {
        const MAX_DOTS: f32 = 16_000.0;
        let grid = (grid.clamp(8, 200)) as f32;
        let mut rows = grid;
        let mut cols = aspect * rows;
        if rows * cols > MAX_DOTS {
            let k = (MAX_DOTS / (rows * cols)).sqrt();
            rows *= k;
            cols *= k;
        }
        (rows.round() as usize, cols.round() as usize)
    }

    fn particles(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        resample_bands(&f.analysis.bands, 3, &mut self.bands);
        let (bass, mid, treble) = (self.bands[0], self.bands[1], self.bands[2]);
        let (w, h) = (f.width, f.height);
        let aspect = w / h.max(1.0);
        let dt = self.dt;
        let t = f.time;
        let level = f.analysis.level.clamp(0.0, 1.0);
        let kick = self.kick;
        let cfg = f.cfg;

        let grid = cfg.particles_grid.max(4);
        let (want_rows, want_cols) = Self::mesh_dims(aspect, grid);
        if self.mesh.is_empty()
            || self.mesh_grid != grid
            || self.mesh_rows != want_rows
            || self.mesh_cols != want_cols
            || (self.mesh_aspect - aspect).abs() > 0.01
        {
            self.build_mesh(aspect, grid);
        }
        let cols = self.mesh_cols;
        let rows = self.mesh_rows;
        let spacing = 1.0 / self.mesh_grid as f32;

        // Onda de choque: en cada golpe nace en el centro con la fuerza del
        // beat y crece hasta salir de la pantalla.
        if f.analysis.beat && cfg.particles_shock > 0.01 {
            self.shock_r = spacing * 2.0;
            self.shock_force = cfg.particles_shock * (0.5 + 0.9 * f.analysis.beat_strength);
        }
        if self.shock_r.is_finite() {
            self.shock_r += dt * 0.55 * (1.0 + 0.4 * mid);
            if self.shock_r > (aspect * aspect + 1.0).sqrt() + 0.5 {
                self.shock_r = f32::INFINITY;
                self.shock_force = 0.0;
            }
        }

        // --- Física: muelles hacia el reposo (tensión) y con las vecinas
        // derecha y de abajo, bulto central con los graves, empuje de la onda
        // de choque y vibración fina de los agudos. La fuerza de cada muelle
        // es simétrica, así se evalúa una sola vez. ---
        let tension = 14.0 * (0.3 + 1.4 * cfg.particles_tension);
        let spring = 10.0;
        let damp = (-dt * 3.2).exp();
        let (ccx, ccy) = (aspect * 0.5, 0.5);
        let diag = (aspect * aspect + 1.0).sqrt();
        let band = spacing * 2.2;

        let mut mesh = std::mem::take(&mut self.mesh);
        let mut force: Vec<(f32, f32)> = vec![(0.0, 0.0); mesh.len()];
        for j in 0..rows {
            for i in 0..cols {
                let idx = j * cols + i;
                let p = mesh[idx];
                // Muelle de reposo: la malla siempre quiere volver a plana.
                force[idx].0 += (p.rest_x - p.x) * tension;
                force[idx].1 += (p.rest_y - p.y) * tension;
                // Muelles con las vecinas de la derecha y de abajo.
                for nidx in [
                    (i + 1 < cols).then_some(idx + 1),
                    (j + 1 < rows).then_some(idx + cols),
                ]
                .into_iter()
                .flatten()
                {
                    let q = mesh[nidx];
                    let (ddx, ddy) = (q.x - p.x, q.y - p.y);
                    let d = (ddx * ddx + ddy * ddy).sqrt().max(1e-4);
                    let push = (d - spacing) * spring;
                    let (ux, uy) = (ddx / d, ddy / d);
                    force[idx].0 += ux * push;
                    force[idx].1 += uy * push;
                    force[nidx].0 -= ux * push;
                    force[nidx].1 -= uy * push;
                }
                // Bulto central: los graves empujan desde el centro hacia
                // afuera, con más fuerza cerca del centro.
                let (ox, oy) = (p.rest_x - ccx, p.rest_y - ccy);
                let od = (ox * ox + oy * oy).sqrt().max(1e-3);
                let bulge = bass * 0.5 * (1.0 - od / diag).max(0.0);
                force[idx].0 += ox / od * bulge;
                force[idx].1 += oy / od * bulge;
                // Onda de choque: empuje gaussiano al paso del frente.
                if self.shock_r.is_finite() {
                    let (ox, oy) = (p.x - ccx, p.y - ccy);
                    let od = (ox * ox + oy * oy).sqrt().max(1e-3);
                    let d = od - self.shock_r;
                    let g = (-(d * d) / (band * band)).exp();
                    let push = self.shock_force * 3.0 * g;
                    force[idx].0 += ox / od * push;
                    force[idx].1 += oy / od * push;
                }
                // Vibración fina de los agudos, con fase propia por nodo.
                force[idx].0 += treble * 0.5 * (idx as f32 * 0.618 + t * 9.0).sin();
                force[idx].1 += treble * 0.5 * (idx as f32 * 0.618 + t * 11.0).cos();
            }
        }
        for (p, fc) in mesh.iter_mut().zip(force) {
            p.vx = (p.vx + fc.0 * dt) * damp;
            p.vy = (p.vy + fc.1 * dt) * damp;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }

        // --- Dibujo: puntos. Cada nodo es un cuadrito minúsculo (6 vértices),
        // tan denso que en conjunto se ve como millones; brillan con el
        // desplazamiento y la onda de choque los enciende al pasar. ---
        let custom = palette::custom(cfg);
        let s = (f.ppp * 0.7 * cfg.particles_size).max(0.8);
        let hw = (f.ppp * 0.5 * cfg.particles_size).max(0.3);
        for p in mesh.iter() {
            let (sx, sy) = (p.x / aspect * w, p.y * h);
            let disp = ((p.x - p.rest_x).powi(2) + (p.y - p.rest_y).powi(2)).sqrt() / spacing;
            // La onda de choque enciende los puntos por los que pasa.
            let ring = if self.shock_r.is_finite() {
                let d = ((sx - w * 0.5).powi(2) + (sy - h * 0.5).powi(2)).sqrt();
                (-(d - self.shock_r * h).powi(2) / (band * band * h * h)).exp()
            } else {
                0.0
            };
            let tone = self.hue + (disp * 0.06).min(0.2) + 0.25 * ring * self.shock_force;
            let rgb = match &custom {
                Some(colors) => palette::cycle3(colors, tone),
                None => palette::sample(palette::ALCHEMY, tone.rem_euclid(1.0)),
            };
            let c = scale_rgb(
                rgb,
                (0.16
                    + 0.45 * level
                    + (disp * 0.55).min(1.0)
                    + 1.3 * ring * self.shock_force
                    + 0.45 * kick)
                    .min(2.2),
            );
            push_tri(
                out,
                (sx - s, sy - s),
                (sx + s, sy - s),
                (sx + s, sy + s),
                c,
                c,
                c,
            );
            push_tri(
                out,
                (sx - s, sy - s),
                (sx + s, sy + s),
                (sx - s, sy + s),
                c,
                c,
                c,
            );
        }

        // --- Enlaces opcionales: aristas tenues hacia la derecha y hacia
        // abajo; solo con mallas chicas (el presupuesto de vértices no da
        // para enlaces en las muy densas). ---
        if cfg.particles_links > 0.01 && mesh.len() <= 9000 {
            let link_c = scale_rgb(
                match &custom {
                    Some(colors) => palette::cycle3(colors, self.hue),
                    None => palette::sample(palette::ALCHEMY, self.hue),
                },
                cfg.particles_links * (0.25 + 0.4 * level + 0.3 * kick),
            );
            for j in 0..rows {
                for i in 0..cols {
                    let idx = j * cols + i;
                    let p = mesh[idx];
                    let (sx, sy) = (p.x / aspect * w, p.y * h);
                    if i + 1 < cols {
                        let q = mesh[idx + 1];
                        push_segment(
                            out,
                            (sx, sy),
                            (q.x / aspect * w, q.y * h),
                            link_c,
                            link_c,
                            hw,
                        );
                    }
                    if j + 1 < rows {
                        let q = mesh[idx + cols];
                        push_segment(
                            out,
                            (sx, sy),
                            (q.x / aspect * w, q.y * h),
                            link_c,
                            link_c,
                            hw,
                        );
                    }
                }
            }
        }
        self.mesh = mesh;

        FeedbackParams {
            // En el golpe la estela respira un poco con la malla.
            zoom: (1.0 + 0.004 * kick).powf(self.frames()),
            blur: 0.5,
            inject: 0.8,
            ..self.feedback(cfg.fx_trail)
        }
    }

    // ------------------------------------------------------------------
    // Corona: rayos desde el centro, uno por banda del espectro; en cada
    // golpe un fogonazo los alarga, los enciende y empuja la estela hacia
    // afuera.
    // ------------------------------------------------------------------

    fn corona(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let rays = f.cfg.corona_rays.max(4) as usize;
        resample_bands(&f.analysis.bands, rays, &mut self.bands);
        if self.bands.len() < rays {
            return self.feedback(f.cfg.fx_trail);
        }
        let (cx, cy) = f.center();
        let level = f.analysis.level.clamp(0.0, 1.0);
        let kick = self.kick;
        let bass = self.bands[0].clamp(0.0, 1.5);
        let custom = palette::custom(f.cfg);
        let color_at = |t: f32| match &custom {
            Some(colors) => palette::cycle3(colors, t),
            None => palette::sample(palette::ALCHEMY, t.rem_euclid(1.0)),
        };

        let inner = f.min_dim() * 0.09;
        let max_len = f.min_dim() * 0.42;
        let amp = f.cfg.corona_amplitude * f.cfg.sensitivity.max(0.0) / 1.5;
        let flare = kick * f.cfg.corona_flare;
        let rot = f.time * f.cfg.corona_speed * TAU * 0.1;
        // Fogonazo del núcleo: un disco dorado que late con los graves.
        let core_r = inner * (0.55 + 0.35 * bass + 0.5 * flare);
        let core = match &custom {
            Some(colors) => scale_rgb(palette::cycle3(colors, self.hue), 0.9 + 1.0 * flare),
            None => scale_rgb(
                hsl_to_rgb((0.11 + self.hue - 0.04 * bass).rem_euclid(1.0), 0.95, 0.55),
                0.9 + 1.2 * flare,
            ),
        };
        push_disc(out, (cx, cy), core_r, core, 36);

        for i in 0..rays {
            let u = i as f32 / rays as f32;
            let ang = u * TAU + rot;
            let e = self.bands[i].clamp(0.0, 1.5);
            // Vecinos suavizados: rayos contiguos no saltan de golpe.
            let e_prev = self.bands[(i + rays - 1) % rays].clamp(0.0, 1.5);
            let e_next = self.bands[(i + 1) % rays].clamp(0.0, 1.5);
            let e = (e * 0.6 + (e_prev + e_next) * 0.2) * amp * 2.2 + 0.08 + 0.4 * flare * e;
            let len = (max_len * e).max(inner * 0.3);
            let bright = 0.3 + 1.1 * e + 0.7 * flare;
            let rgb = match &custom {
                Some(_) => color_at(self.hue + 0.4 * u),
                // Escala HSL: el tono recorre la rueda con el ciclo global
                // (el slider "ciclo de color" controla qué tan rápido).
                None => hsl_to_rgb(
                    (0.11 + self.hue - 0.08 * e).rem_euclid(1.0),
                    0.95,
                    (0.4 + 0.3 * e).min(0.72),
                ),
            };
            let base = scale_rgb(rgb, bright);
            let tip = scale_rgb(rgb, bright * 0.2);
            // Rayo triangular: ancho en la base, se afina hacia la punta.
            let half = TAU / rays as f32 * 0.32 * (0.7 + 0.5 * e);
            let tip_r = inner + len;
            push_tri(
                out,
                (
                    cx + (ang - half).cos() * inner,
                    cy + (ang - half).sin() * inner,
                ),
                (
                    cx + (ang + half).cos() * inner,
                    cy + (ang + half).sin() * inner,
                ),
                (cx + ang.cos() * tip_r, cy + ang.sin() * tip_r),
                base,
                base,
                tip,
            );
        }

        let frames = self.frames();
        FeedbackParams {
            // El fogonazo empuja la estela hacia afuera y la corona gira un
            // poco más despacio que los rayos.
            zoom: (1.0 + 0.0015 + 0.012 * flare * kick).powf(frames),
            rotation: -0.0012 * f.cfg.corona_speed * frames,
            warp_amp: 0.0012 * (1.0 + 0.6 * flare) * frames.min(2.0),
            warp_freq: 4.0 + 2.0 * level,
            time: f.time,
            hue_shift: 0.003 * f.cfg.color_cycle * frames,
            blur: 0.7,
            inject: 0.65,
            fade: remap_trail(f.cfg.fx_trail, 0.90, 0.98).powf(frames),
            ..self.feedback(f.cfg.fx_trail)
        }
    }

    // ------------------------------------------------------------------
    // Espigas: rayos finos desde el centro, uno por banda del espectro, que
    // giran con los graves (Bass Spin). En el golpe destellan.
    // ------------------------------------------------------------------

    fn spikes(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let rays = f.cfg.spike_rays.max(4) as usize;
        resample_bands(&f.analysis.bands, rays, &mut self.bands);
        if self.bands.len() < rays {
            return self.feedback(f.cfg.fx_trail);
        }
        let (cx, cy) = f.center();
        let kick = self.kick;
        let custom = palette::custom(f.cfg);
        let amp = f.cfg.spike_amplitude * f.cfg.sensitivity.max(0.0) / 1.5;

        // Bass Spin: el giro base acelera con los graves.
        self.spike_angle +=
            self.dt * (f.cfg.spike_speed * TAU * 0.06 + self.bands[0].clamp(0.0, 1.5) * 1.4);

        let inner = f.min_dim() * 0.08;
        let max_len = f.min_dim() * 0.5;
        for i in 0..rays {
            let u = i as f32 / rays as f32;
            let ang = u * TAU + self.spike_angle;
            let e = self.bands[i].clamp(0.0, 1.5);
            let e_prev = self.bands[(i + rays - 1) % rays].clamp(0.0, 1.5);
            let e_next = self.bands[(i + 1) % rays].clamp(0.0, 1.5);
            let e = e * 0.6 + (e_prev + e_next) * 0.2;
            let len = (max_len * (0.04 + amp * 1.4 * e) + max_len * 0.25 * kick * e).max(2.0);
            let rgb = match &custom {
                Some(colors) => palette::cycle3(colors, self.hue + 0.3 * u),
                // El verde-lima clásico ahora recorre la rueda HSL con el
                // ciclo global de color.
                None => hsl_to_rgb((0.22 + self.hue).rem_euclid(1.0), 0.9, 0.49),
            };
            let c = scale_rgb(rgb, 0.3 + 1.0 * e + 0.5 * kick);
            // Punta brillante: la luz viaja hacia afuera.
            let tip = scale_rgb(rgb, (0.3 + 1.0 * e) * 1.35 + kick * 0.4);
            push_segment(
                out,
                (cx + ang.cos() * inner, cy + ang.sin() * inner),
                (
                    cx + ang.cos() * (inner + len),
                    cy + ang.sin() * (inner + len),
                ),
                c,
                tip,
                (f.cfg.line_width * f.ppp).max(0.8),
            );
        }

        // Fogonazo del centro en el golpe: el punto de origen late.
        if kick > 0.15 {
            let core_rgb = match &custom {
                Some(colors) => palette::cycle3(colors, self.hue),
                None => hsl_to_rgb((0.22 + self.hue).rem_euclid(1.0), 0.9, 0.49),
            };
            let core = scale_rgb(core_rgb, 0.6 + 1.3 * kick);
            push_disc(
                out,
                (cx, cy),
                f.min_dim() * 0.05 * (0.4 + 0.6 * kick),
                core,
                14,
            );
        }

        let frames = self.frames();
        FeedbackParams {
            // La estela contra-rotación: el rastro gira al otro lado.
            rotation: -0.0025 * f.cfg.spike_speed * frames,
            zoom: (1.0 + 0.006 * kick).powf(frames),
            time: f.time,
            blur: 0.6,
            inject: 0.7,
            fade: remap_trail(f.cfg.fx_trail, 0.88, 0.97).powf(frames),
            ..self.feedback(f.cfg.fx_trail)
        }
    }

    // ------------------------------------------------------------------
    // Esfera: nube de puntos con la textura de Partículas, tejida con una
    // red de enlaces tenues. La superficie se reparte en zonas orgánicas
    // (Voronoi esférico) y cada zona es una banda del espectro, barajada
    // por toda la esfera; cada punto mezcla su banda con la de sus zonas
    // vecinas, así el golpe de cada banda infla su región con transición
    // continua — nunca parches con escalón — y la red se estira con ella.
    // ------------------------------------------------------------------

    /// (Re)construye la nube de puntos: filas de latitud con puntos repartidos
    /// por longitud (densidad ∝ cos θ, textura pareja) y filas alternadas
    /// desfasadas medio paso. La superficie se reparte en `rings` zonas
    /// orgánicas (Voronoi esférico): semillas en espiral de Fibonacci y cada
    /// punto mezcla las bandas de sus zonas vecinas con peso suave; las
    /// bandas se barajan entre las zonas.
    fn build_sphere(&mut self, rings: usize, density: f32) {
        // Densidad: 4 filas por banda (escaladas por el ajuste) y el doble de
        // longitudes en el ecuador (paso horizontal = paso vertical). El tope
        // es de vértices: 6 por punto y 6 por segmento de la red. La
        // densidad manda: los enlaces bajan a 2, 1 y 0 por punto antes de
        // recortar la escala de la malla.
        let density = density.clamp(0.3, 2.5);
        let mut rows = ((rings * 4).clamp(16, 80)) as f32 * density;
        let mut lon_eq = 2.0 * rows;
        let est = lon_eq * rows * 0.64;
        const BUDGET: f32 = 112_000.0;
        let mut links = 3.0_f32;
        while links > 0.0 && est * (6.0 + 6.0 * links) > BUDGET {
            links -= 1.0;
        }
        if links == 0.0 && est * 6.0 > BUDGET {
            let k = (BUDGET / (est * 6.0)).sqrt();
            rows = (rows * k).max(16.0);
            lon_eq = 2.0 * rows;
        }
        let rows = rows.round() as usize;
        self.sphere_links = links.round() as u32;

        // Semillas de las zonas en espiral de Fibonacci (reparto uniforme),
        // corridas al azar dentro de su celda para que ninguna salga
        // geométrica, y la banda de cada zona barajada:
        // graves/medios/agudos entremezclados.
        let golden = PI * (3.0 - 5.0_f32.sqrt());
        let mut seeds: Vec<[f32; 3]> = Vec::with_capacity(rings);
        let mut zone_band: Vec<usize> = (0..rings).collect();
        for i in (1..rings).rev() {
            let j = ((self.random() * (i + 1) as f32) as usize).min(i);
            zone_band.swap(i, j);
        }
        for i in 0..rings {
            let z = 1.0 - 2.0 * (i as f32 + 0.5) / rings as f32;
            let r = (1.0 - z * z).sqrt().max(1e-4);
            let az = golden * i as f32;
            let mut s = [r * az.cos(), r * az.sin(), z];
            // Corrida al azar sobre el plano tangente de la semilla.
            let t0 = if s[2].abs() < 0.9 {
                [0.0, 0.0, 1.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            let mut t1 = [
                s[1] * t0[2] - s[2] * t0[1],
                s[2] * t0[0] - s[0] * t0[2],
                s[0] * t0[1] - s[1] * t0[0],
            ];
            let n1 = (t1[0] * t1[0] + t1[1] * t1[1] + t1[2] * t1[2])
                .sqrt()
                .max(1e-6);
            t1 = [t1[0] / n1, t1[1] / n1, t1[2] / n1];
            let t2 = [
                s[1] * t1[2] - s[2] * t1[1],
                s[2] * t1[0] - s[0] * t1[2],
                s[0] * t1[1] - s[1] * t1[0],
            ];
            let (a, b) = ((self.random() - 0.5) * 0.5, (self.random() - 0.5) * 0.5);
            s = [
                s[0] + t1[0] * a + t2[0] * b,
                s[1] + t1[1] * a + t2[1] * b,
                s[2] + t1[2] * a + t2[2] * b,
            ];
            let len = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt().max(1e-6);
            seeds.push([s[0] / len, s[1] / len, s[2] / len]);
        }
        // Ondas de borde: cada semilla deforma su distancia con una
        // sinusoide propia (frecuencias y fases al azar); al cruzarse las
        // ondas de dos zonas la frontera ondula, nunca sale recta.
        let mut wob: Vec<[f32; 5]> = Vec::with_capacity(rings);
        for _ in 0..rings {
            wob.push([
                2.0 + (self.random() * 3.0).floor(), // frecuencia en longitud
                self.random() * TAU,                 // fase en longitud
                1.0 + (self.random() * 3.0).floor(), // frecuencia en latitud
                self.random() * TAU,                 // fase en latitud
                0.16 + self.random() * 0.10,         // amplitud (radios de zona)
            ]);
        }

        // Radio angular promedio de una zona (área 4π/N): gradúa tanto la
        // mezcla de bandas como la meseta del modo pulso.
        let r_ad = (4.0 / rings as f32).sqrt();
        // Alcance de la mezcla: apenas pasa de la frontera de la zona (1.15
        // radios). Los vecinos comparten algo de energía — no hay escalón
        // entre zonas — pero el bulto se mantiene compacto.
        let d_fall = 1.15 * r_ad;

        self.sphere_nodes.clear();
        self.sphere_nodes
            .reserve((lon_eq * rows as f32 * 0.7) as usize);
        let mut prev_start: usize = 0;
        let mut prev_n: usize = 0;
        for j in 0..rows {
            let v = (j as f32 + 0.5) / rows as f32;
            let theta = std::f32::consts::PI * v - std::f32::consts::FRAC_PI_2;
            let n_lon = ((lon_eq * theta.cos()).round() as usize).max(3);
            let stagger = if j % 2 == 0 { 0.0 } else { PI / n_lon as f32 };
            let start = self.sphere_nodes.len();
            let (sin_t, cos_t) = theta.sin_cos();
            for i in 0..n_lon {
                let phi = (i as f32 + 0.5) / n_lon as f32 * TAU + stagger;
                // Las 4 semillas de zona más cercanas, con su onda de borde
                // sumada a la distancia angular.
                let p = [cos_t * phi.cos(), sin_t, cos_t * phi.sin()];
                let (mut top_d, mut top_z) = ([f32::MAX; 4], [0_usize; 4]);
                for (z, s) in seeds.iter().enumerate() {
                    let dot = p[0] * s[0] + p[1] * s[1] + p[2] * s[2];
                    let w = wob[z];
                    // Onda de la semilla: el término de longitud se apaga
                    // hacia los polos para no rasgar la malla ahí.
                    let wave = 0.65 * cos_t * (w[0] * phi + w[1]).sin()
                        + 0.35 * (w[2] * theta + w[3]).sin();
                    let d = dot.clamp(-1.0, 1.0).acos() + r_ad * w[4] * wave;
                    for slot in 0..4 {
                        if d < top_d[slot] {
                            let mut k = 3;
                            while k > slot {
                                top_d[k] = top_d[k - 1];
                                top_z[k] = top_z[k - 1];
                                k -= 1;
                            }
                            top_d[slot] = d;
                            top_z[slot] = z;
                            break;
                        }
                    }
                }
                // Mezcla de bandas con caída smoothstep hasta 1.15 radios de
                // zona, normalizada: 100% de la banda propia en el centro y
                // un reparto suave hacia los vecinos.
                let mut mix_w = [0.0_f32; 4];
                let mut total = 0.0;
                for s in 0..4 {
                    let t = ((d_fall - top_d[s]) / d_fall).clamp(0.0, 1.0);
                    mix_w[s] = t * t * (3.0 - 2.0 * t);
                    total += mix_w[s];
                }
                if total > 1e-6 {
                    for w in &mut mix_w {
                        *w /= total;
                    }
                } else {
                    mix_w[0] = 1.0;
                }
                // Distancia normalizada al centro de su zona: el peso del
                // modo pulso (meseta + falda) se calcula por cuadro a partir
                // del ajuste "ancho de punta", sin reconstruir la nube.
                // Vecinos de la red: el derecho de la fila (que cierra sobre
                // sí misma) y los dos más cercanos de la fila de arriba.
                let link_r = (start + (i + 1) % n_lon) as u32;
                let mut link_up = [u32::MAX; 2];
                if prev_n > 0 {
                    let base = i * prev_n / n_lon;
                    link_up[0] = (prev_start + base) as u32;
                    link_up[1] = (prev_start + (base + 1).min(prev_n - 1)) as u32;
                }
                self.sphere_nodes.push(SphereNode {
                    theta,
                    phi,
                    band: zone_band[top_z[0]],
                    mix_band: [
                        zone_band[top_z[0]],
                        zone_band[top_z[1]],
                        zone_band[top_z[2]],
                        zone_band[top_z[3]],
                    ],
                    mix_w,
                    dn: (top_d[0] / r_ad).max(0.0),
                    link_r,
                    link_up,
                    dr: 0.0,
                    vdr: 0.0,
                    ts: [0.0; 3],
                    fe: 0.0,
                });
            }
            prev_start = start;
            prev_n = n_lon;
        }
    }

    fn sphere(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        // La nube es compartida con Gravedad: al volver a Esfera se
        // rearma la bandera para que aquélla limpie picos y resortes.
        self.pull_fresh = false;
        let rings = f.cfg.sphere_rings.max(4) as usize;
        resample_bands(&f.analysis.bands, rings, &mut self.bands);
        if self.bands.len() < rings {
            return self.feedback(f.cfg.fx_trail);
        }
        // Reconstruye la nube cuando cambian las zonas o la densidad
        // (cuantizada a pasos de 0.05 para no reconstruir en cada tick del
        // slider).
        let density = f.cfg.sphere_density.clamp(0.3, 2.5);
        let key = ((density * 20.0).round() as u64).min(200)
            | (rings as u64) << 8
            | (f.cfg.sphere_shuffle as u64) << 16;
        if self.sphere_nodes.is_empty() || self.sphere_key != key {
            self.build_sphere(rings, density);
            self.sphere_key = key;
        }
        let (cx, cy) = f.center();
        let kick = self.kick;
        let level = f.analysis.level.clamp(0.0, 1.0);
        let cfg = f.cfg;
        let custom = palette::custom(cfg);
        let color_at = |t: f32| match &custom {
            Some(colors) => palette::cycle3(colors, t),
            None => palette::sample(palette::ALCHEMY, t.rem_euclid(1.0)),
        };

        self.sphere_ry += self.dt * cfg.sphere_speed * 0.9;
        self.sphere_rx += self.dt * cfg.sphere_speed * 0.4;
        let base_r = f.min_dim() * 0.30;
        // Ganancia interna de la deformación: montañas grandes sin tocar
        // la sensibilidad (el slider sigue escalando encima de esto).
        let amp = cfg.sphere_bulge * cfg.sensitivity.max(0.0) / 1.5 * 3.2;
        // Montaña del modo pulso: la falda nace del tamaño del parche
        // (hasta la frontera de la zona, ~1.25 radios, ya ondulada por las
        // ondas de borde) y de ahí seis escalones se hacen más pequeños
        // hasta la meseta, cuyo radio gradúa el "ancho de punta".
        let r_ad = (4.0 / rings as f32).sqrt();
        let tip_n = cfg.sphere_tip.clamp(0.1, 1.2);
        let tip = tip_n * r_ad;
        let reach = (1.25 - tip_n).max(0.2) * r_ad;
        let drop = |x: f32| {
            let s = x.clamp(0.0, 1.0);
            s * s * (3.0 - 2.0 * s)
        };

        let bands = self.bands.clone();
        let dt = self.dt;
        let t = f.time;

        // Energía efectiva de un punto. Pulso: escalera de seis caídas —
        // cada tramo plano el 65% y cae rápido al final — donde los
        // niveles toman la energía de la banda de su zona (alturas
        // parejas, se distinguen) y la base se cose con la mezcla de los
        // vecinos, sin costuras. Burbuja: la mezcla pareja de siempre.
        // Niveles de la montaña: meseta y seis caídas, más fuertes arriba
        // (como una montaña escalonada); cada tramo va plano el 75% y cae
        // en el 25% final para que el escalón se note de veras.
        const STAIR: [f32; 7] = [1.0, 0.80, 0.62, 0.46, 0.32, 0.20, 0.10];
        let energy = |n: &SphereNode| {
            let e_mix = n
                .mix_w
                .iter()
                .zip(n.mix_band)
                .fold(0.0_f32, |acc, (w, b)| acc + w * bands[b]);
            if cfg.sphere_mode != 1 {
                return e_mix;
            }
            let u = ((n.dn * r_ad - tip) / reach).clamp(0.0, 1.0) * 6.0;
            let seg = u.floor().min(5.0) as usize;
            let stair = (STAIR[seg]
                - (STAIR[seg] - STAIR[seg + 1]) * drop((u - seg as f32 - 0.75) / 0.25)
                - 0.10)
                / 0.90;
            stair * bands[n.band].clamp(0.0, 1.5) + (1.0 - stair) * 0.10 * e_mix
        };

        // --- Física: cada punto cuelga de un resorte radial y escucha la
        // mezcla de bandas de sus zonas cercanas. La energía sostenida
        // define el objetivo del resorte, el golpe da el empujón inicial
        // escalado por esa energía — el destello nace donde suena la banda,
        // con transición continua hacia el resto de la esfera — y los
        // agudos añaden un temblor fino con fase propia. ---
        let tension = 38.0;
        let damp = (-dt * 4.2).exp();
        let beat_imp = if f.analysis.beat {
            1.6 * (0.4 + 0.6 * f.analysis.beat_strength.clamp(0.0, 1.0))
        } else {
            0.0
        };
        for (idx, n) in self.sphere_nodes.iter_mut().enumerate() {
            let e = energy(n);
            let target = amp * (0.75 + 0.25 * kick) * e;
            n.vdr += (target - n.dr) * tension * dt;
            n.vdr += beat_imp * e;
            n.vdr += 2.2 * e * (idx as f32 * 0.618 + t * 11.0).sin() * dt;
            n.vdr *= damp;
            n.dr += n.vdr * dt;
        }

        // --- Dibujo: puntos diminutos como los de Partículas y una red de
        // enlaces tenues. Cada punto se enciende con la energía de su
        // mezcla, brilla al estirarse y el hemisferio trasero se apaga con
        // la profundidad. El tono va por la banda dominante de su zona. ---
        let (sin_rx, cos_rx) = self.sphere_rx.sin_cos();
        let fov = 2.2;
        let dot = (f.ppp * 0.7 * cfg.particles_size).max(0.8);
        let band_n = (rings - 1).max(1) as f32;

        // Proyección única de todos los puntos: la comparten los enlaces y
        // los puntos.
        let mut proj = Vec::with_capacity(self.sphere_nodes.len());
        for n in &self.sphere_nodes {
            let e = energy(n);
            let r = base_r * (1.0 + n.dr);
            let (sin_t, cos_t) = n.theta.sin_cos();
            let (x, y, z) = (r * cos_t * n.phi.cos(), r * sin_t, r * cos_t * n.phi.sin());
            // Giro yaw alrededor del eje Y, luego pitch alrededor de X.
            let (sin_ry, cos_ry) = self.sphere_ry.sin_cos();
            let (x, z) = (x * cos_ry + z * sin_ry, -x * sin_ry + z * cos_ry);
            let (y, z) = (y * cos_rx - z * sin_rx, y * sin_rx + z * cos_rx);
            let persp = (fov / (fov + z / base_r)).max(0.2);
            let d = n.band as f32 / band_n;
            proj.push(SphereProj {
                x: cx + x * persp,
                y: cy + y * persp,
                rgb: color_at(self.hue + 0.45 * d),
                persp,
                dr: n.dr,
                e,
            });
        }

        // --- Red: enlaces tenues hacia los vecinos que se tensan cuando la
        // diferencia de desplazamiento crece — así se ve la superficie
        // estirándose, no un parche flotando sobre la esfera. ---
        let links = self.sphere_links;
        if links > 0 {
            let hw = (dot * 0.4).max(0.25);
            for (idx, n) in self.sphere_nodes.iter().enumerate() {
                let a = proj[idx];
                let mut seg = |b: usize| {
                    let b = proj[b];
                    let stretch = ((a.dr - b.dr).abs() / amp.max(0.05)).min(1.0);
                    let k = ((0.08 + 0.2 * level + 0.85 * stretch + 0.3 * kick * a.e)
                        * (0.35 + 0.5 * (a.persp + b.persp) * 0.5))
                        .min(1.2);
                    let c = scale_rgb(
                        [
                            (a.rgb[0] + b.rgb[0]) * 0.5,
                            (a.rgb[1] + b.rgb[1]) * 0.5,
                            (a.rgb[2] + b.rgb[2]) * 0.5,
                        ],
                        k,
                    );
                    push_segment(out, (a.x, a.y), (b.x, b.y), c, c, hw);
                };
                seg(n.link_r as usize);
                if links >= 2 && n.link_up[0] != u32::MAX {
                    seg(n.link_up[0] as usize);
                }
                if links >= 3 && n.link_up[1] != u32::MAX {
                    seg(n.link_up[1] as usize);
                }
            }
        }

        // --- Puntos: diminutos como los de Partículas, por encima de la
        // red. Se encienden con la energía de su mezcla, brilla al
        // estirarse y el hemisferio trasero se apaga con la profundidad. ---
        for (idx, p) in proj.iter().enumerate() {
            let disp = (p.dr / amp.max(0.05)).abs().min(1.0);
            let shimmer = 0.3 * p.e * (idx as f32 * 0.618 + t * 9.0).sin();
            let k = ((0.10 + 0.28 * level + 0.85 * p.e + 0.7 * disp + 0.5 * kick * p.e + shimmer)
                * (0.45 + 0.4 * p.persp))
                .min(2.6);
            let c = scale_rgb(p.rgb, k);
            let s = (dot * p.persp).max(0.5);
            push_tri(
                out,
                (p.x - s, p.y - s),
                (p.x + s, p.y - s),
                (p.x + s, p.y + s),
                c,
                c,
                c,
            );
            push_tri(
                out,
                (p.x - s, p.y - s),
                (p.x + s, p.y + s),
                (p.x - s, p.y + s),
                c,
                c,
                c,
            );
        }

        let frames = self.frames();
        FeedbackParams {
            zoom: (1.0 + 0.006 * kick).powf(frames),
            rotation: -0.0012 * cfg.sphere_speed * frames,
            time: f.time,
            blur: 0.6,
            inject: 0.7,
            fade: remap_trail(cfg.fx_trail, 0.90, 0.975).powf(frames),
            ..self.feedback(cfg.fx_trail)
        }
    }

    // ------------------------------------------------------------------
    // Gravedad: una esfera en una sola pieza — sin zonas ni bandas, toda
    // cuelga del mismo color, que salta en cada golpe con un fundido corto —
    // pero la deformación no la manda el espectro: en cada golpe nace un pico
    // en una dirección al azar. El pico crece rápido, estira la superficie
    // hacia afuera como espina y jala a los puntos cercanos hacia él con un
    // deslize tangencial propio; al morir, la red se recoge y rebota. Varios
    // picos conviven y el más fuerte inclina a la esfera entera hacia su
    // lado. Dos texturas: la red de enlaces con puntos, o una membrana
    // líquida rellena y brillante.
    // ------------------------------------------------------------------

    /// Nube de puntos de Gravedad: la misma malla lat/long de la Esfera
    /// (filas con densidad ∝ cos θ, filas alternadas desfasadas medio paso
    /// y el mismo presupuesto de vértices), pero sin zonas: todos los
    /// puntos cuelgan de un solo color y la red de enlaces es igual.
    fn build_pull(&mut self, density: f32) {
        let density = density.clamp(0.3, 2.5);
        // 48 filas base (= 12 zonas × 4 de la Esfera), escaladas por la
        // densidad; el tope es el mismo presupuesto de vértices.
        let mut rows = (48.0 * density).clamp(16.0, 80.0);
        let mut lon_eq = 2.0 * rows;
        let est = lon_eq * rows * 0.64;
        const BUDGET: f32 = 112_000.0;
        let mut links = 3.0_f32;
        while links > 0.0 && est * (6.0 + 6.0 * links) > BUDGET {
            links -= 1.0;
        }
        if links == 0.0 && est * 6.0 > BUDGET {
            let k = (BUDGET / (est * 6.0)).sqrt();
            rows = (rows * k).max(16.0);
            lon_eq = 2.0 * rows;
        }
        let rows = rows.round() as usize;
        self.sphere_links = links.round() as u32;

        self.sphere_nodes.clear();
        self.sphere_nodes
            .reserve((lon_eq * rows as f32 * 0.7) as usize);
        let mut prev_start: usize = 0;
        let mut prev_n: usize = 0;
        for j in 0..rows {
            let v = (j as f32 + 0.5) / rows as f32;
            let theta = std::f32::consts::PI * v - std::f32::consts::FRAC_PI_2;
            let n_lon = ((lon_eq * theta.cos()).round() as usize).max(3);
            let stagger = if j % 2 == 0 { 0.0 } else { PI / n_lon as f32 };
            let start = self.sphere_nodes.len();
            for i in 0..n_lon {
                let phi = (i as f32 + 0.5) / n_lon as f32 * TAU + stagger;
                let link_r = (start + (i + 1) % n_lon) as u32;
                let mut link_up = [u32::MAX; 2];
                if prev_n > 0 {
                    let base = i * prev_n / n_lon;
                    link_up[0] = (prev_start + base) as u32;
                    link_up[1] = (prev_start + (base + 1).min(prev_n - 1)) as u32;
                }
                self.sphere_nodes.push(SphereNode {
                    theta,
                    phi,
                    band: 0,
                    mix_band: [0; 4],
                    mix_w: [1.0, 0.0, 0.0, 0.0],
                    dn: 0.0,
                    link_r,
                    link_up,
                    dr: 0.0,
                    vdr: 0.0,
                    ts: [0.0; 3],
                    fe: 0.0,
                });
            }
            prev_start = start;
            prev_n = n_lon;
        }
    }

    fn gravity(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        // El espectro solo alimenta el hálito entre golpes (los graves);
        // la deformación la mandan los picos con los beats.
        resample_bands(&f.analysis.bands, 8, &mut self.bands);
        if self.bands.len() < 8 {
            return self.feedback(f.cfg.fx_trail);
        }
        let bass = (self.bands[0] + self.bands[1] + self.bands[2]) / 3.0;
        // Nube propia sin zonas: la esfera es una sola pieza.
        let density = f.cfg.sphere_density.clamp(0.3, 2.5);
        let key = ((density * 20.0).round() as u64).min(200);
        if self.sphere_nodes.is_empty() || self.sphere_key != key {
            self.build_pull(density);
            self.sphere_key = key;
        }
        if !self.pull_fresh {
            // Al entrar a la escena: picos fuera y resortes a reposo (los
            // nodos pueden venir inflados desde Esfera).
            self.pull_fresh = true;
            self.peaks.clear();
            self.pull_hue = self.hue;
            self.pull_hue_to = self.hue;
            for n in &mut self.sphere_nodes {
                n.dr = 0.0;
                n.vdr = 0.0;
                n.ts = [0.0; 3];
                n.fe = 0.0;
            }
        }

        // --- Nacen picos: en cada golpe, una dirección uniforme al azar
        // (método de Marsaglia) con la fuerza del golpe. Se apilan hasta
        // el tope del ajuste (el más viejo cede) y viven ~1 s: ataque de
        // 0.12 s y decaimiento exponencial. ---
        const ATTACK: f32 = 0.12;
        const DECAY: f32 = 0.9;
        const PEAK_LIFE: f32 = 4.5;
        let env = |age: f32| {
            let a = (age / ATTACK).clamp(0.0, 1.0);
            a * a * (3.0 - 2.0 * a) * (-age / DECAY).exp()
        };
        let max_peaks = f.cfg.pull_peaks.clamp(1, 6) as usize;
        let mut spawned = 0.0_f32;
        if f.analysis.beat {
            // El pico nace del lado que da de frente: se elige una dirección
            // en el hemisferio delantero del espacio de cámara (arriba, abajo
            // o a los lados, nunca por detrás) y se lleva al espacio local
            // de la esfera, donde queda anclada y gira con ella.
            let (srx, crx) = self.sphere_rx.sin_cos();
            let (sry, cry) = self.sphere_ry.sin_cos();
            let zv = -self.random().sqrt(); // z negativo = hacia el espectador
            let az = self.random() * TAU;
            let sv = (1.0 - zv * zv).sqrt();
            let (vx, vy) = (sv * az.cos(), sv * az.sin());
            // Inverso del giro del dibujo (primero Ry, después Rx).
            let y1 = vy * crx + zv * srx;
            let z1 = -vy * srx + zv * crx;
            let dir = [vx * cry - z1 * sry, y1, vx * sry + z1 * cry];
            let amp = 0.55 + 0.75 * f.analysis.beat_strength.clamp(0.0, 1.0);
            spawned = amp;
            // Cada golpe viste a la malla de un color nuevo: un paso de
            // ángulo áureo por la paleta, sin repetir tono rápido.
            self.pull_hue_to += 0.618;
            self.peaks.push(Peak {
                dir,
                born: f.time,
                amp,
            });
        }
        while self.peaks.len() > max_peaks {
            self.peaks.remove(0);
        }
        self.peaks.retain(|p| f.time - p.born < PEAK_LIFE);
        let peaks = self.peaks.clone();

        let (cx, cy) = f.center();
        let level = f.analysis.level.clamp(0.0, 1.0);
        let kick = self.kick;
        let cfg = f.cfg;
        let custom = palette::custom(cfg);
        let color_at = |t: f32| match &custom {
            Some(colors) => palette::cycle3(colors, t),
            None => palette::sample(palette::ALCHEMY, t.rem_euclid(1.0)),
        };
        // La malla entera cuelga de un solo color: el tono salta en cada
        // golpe y lo alcanza con un fundido corto (~0.2 s); ya no se mezcla
        // hacia el opuesto, la energía del jalón solo enciende brillo.
        self.pull_hue += (self.pull_hue_to - self.pull_hue) * (1.0 - (-self.dt * 9.0).exp());
        let hue = self.pull_hue;

        self.sphere_rx += self.dt * cfg.sphere_speed * 0.4;
        self.sphere_ry += self.dt * cfg.sphere_speed * 0.9;
        let (sin_rx, cos_rx) = self.sphere_rx.sin_cos();
        let (sin_ry, cos_ry) = self.sphere_ry.sin_cos();
        let base_r = f.min_dim() * cfg.pull_radius * (1.0 + 0.04 * level);
        // Ganancia del estiramiento: la misma escala de Esfera; el ajuste
        // "tirón" gradúa cuánto levanta cada golpe.
        let amp = cfg.sphere_bulge * cfg.sensitivity.max(0.0) / 1.5 * 3.2;
        let slide_k = cfg.pull_slide.clamp(0.0, 1.5);
        // Agudeza del pico: "ancho de punta" 0.1 = aguja, 1.2 = montaña.
        // El exponente crece en curva exponencial (de 8 a 64) en vez de
        // lineal: la punta baja de ~20° a ~8° de media anchura en su extremo
        // delgado, para que las espinas se vean delgadas y no redondas. La
        // falda del jalón sigue a la punta en lugar de abrirse tanto.
        let tip_n = cfg.sphere_tip.clamp(0.1, 1.2);
        let sharp = (1.2 - tip_n) / 1.1;
        let k_s = (8.0 * 8.0f32.powf(sharp)).round() as i32;
        let k_g = (k_s as f32 * 0.55).max(1.0) as i32;

        let dt = self.dt;
        let t = f.time;
        // Resorte más seco: la punta define rápido y no se redondea de jalea.
        let damp = (-dt * 5.8).exp();
        let approach = 1.0 - (-dt * 9.0).exp();

        // --- Física: resorte radial hacia el empuje total de los picos y
        // deslize tangencial que jala los puntos hacia cada pico. El golpe
        // recién nacido pega más fuerte donde cae, y entre golpes la
        // mezcla de bandas deja un hálito leve. ---
        for n in self.sphere_nodes.iter_mut() {
            let (sin_t, cos_t) = n.theta.sin_cos();
            let (sin_p, cos_p) = n.phi.sin_cos();
            let p = [cos_t * cos_p, sin_t, cos_t * sin_p];
            let mut field = 0.0_f32;
            let mut slide = [0.0_f32; 3];
            for pk in &peaks {
                let ca = p[0] * pk.dir[0] + p[1] * pk.dir[1] + p[2] * pk.dir[2];
                if ca <= 0.0 {
                    continue;
                }
                let s = env(t - pk.born);
                let w = s * pk.amp;
                field += w * ca.powi(k_s);
                // Tangente hacia el pico: la parte de su dirección que no
                // es radial respecto de este punto, normalizada.
                let (tx, ty, tz) = (
                    pk.dir[0] - ca * p[0],
                    pk.dir[1] - ca * p[1],
                    pk.dir[2] - ca * p[2],
                );
                let tl = (tx * tx + ty * ty + tz * tz).sqrt().max(1e-4);
                let w2 = w * ca.powi(k_g);
                slide[0] += tx / tl * w2;
                slide[1] += ty / tl * w2;
                slide[2] += tz / tl * w2;
            }
            // El golpe recién nacido da un empujón extra a su alrededor.
            if spawned > 0.0
                && let Some(pk) = peaks.last()
            {
                let ca = p[0] * pk.dir[0] + p[1] * pk.dir[1] + p[2] * pk.dir[2];
                if ca > 0.0 {
                    n.vdr += spawned * ca.powi(k_s) * 0.9;
                }
            }
            // Tope de seguridad: picos apilados no desintegran la malla.
            let field = field.min(1.4);
            let sm = (slide[0] * slide[0] + slide[1] * slide[1] + slide[2] * slide[2]).sqrt();
            let (sx, sy, sz) = if sm > 1.2 {
                let k = 1.2 / sm;
                (slide[0] * k, slide[1] * k, slide[2] * k)
            } else {
                (slide[0], slide[1], slide[2])
            };
            n.fe = (field * 0.85 + sm.min(1.0) * 0.45 + 0.15 * bass).min(1.6);
            let target = amp * 0.8 * field + amp * 0.10 * bass;
            n.vdr += (target - n.dr) * 55.0 * dt;
            n.vdr *= damp;
            n.dr += n.vdr * dt;
            let rate = approach * slide_k;
            n.ts[0] += (sx * 0.22 - n.ts[0]) * rate;
            n.ts[1] += (sy * 0.22 - n.ts[1]) * rate;
            n.ts[2] += (sz * 0.22 - n.ts[2]) * rate;
        }

        // Inclinación global: el pico vivo más fuerte tira del centro de
        // la esfera hacia su lado; en pantalla se ve al resto halado.
        let mut lean = [0.0_f32; 3];
        let mut best = 0.0_f32;
        for pk in &peaks {
            let s = env(t - pk.born) * pk.amp;
            if s > best {
                best = s;
                lean = pk.dir;
            }
        }
        let lean_k = 0.06 * best.min(1.5);
        let (lx, lz) = (
            lean[0] * cos_ry + lean[2] * sin_ry,
            -lean[0] * sin_ry + lean[2] * cos_ry,
        );
        let (ly, _) = (
            lean[1] * cos_rx - lz * sin_rx,
            lean[1] * sin_rx + lz * cos_rx,
        );
        let lean_x = lx * base_r * lean_k;
        let lean_y = ly * base_r * lean_k;

        // --- Dibujo: la esfera entera cuelga del color del golpe. Textura
        // "red": enlaces tensos y puntos diminutos, como en Esfera; "líquida":
        // membrana rellena y brillante. La energía del jalón prende brillo,
        // nunca cambia el tono. ---
        let fov = 2.2;
        let dot = (f.ppp * 0.7 * cfg.particles_size).max(0.8);
        let base = color_at(hue);
        let mut proj = Vec::with_capacity(self.sphere_nodes.len());
        // Posición 3D (espacio de cámara) de cada punto: la textura líquida
        // saca de aquí las normales de la superficie.
        let mut pos3 = Vec::with_capacity(self.sphere_nodes.len());
        for n in &self.sphere_nodes {
            let e = n.fe;
            let rad = base_r * (1.0 + n.dr);
            let (sin_t, cos_t) = n.theta.sin_cos();
            let (sin_p, cos_p) = n.phi.sin_cos();
            let (x, y, z) = (
                rad * cos_t * cos_p + base_r * n.ts[0],
                rad * sin_t + base_r * n.ts[1],
                rad * cos_t * sin_p + base_r * n.ts[2],
            );
            let (x, z) = (x * cos_ry + z * sin_ry, -x * sin_ry + z * cos_ry);
            let (y, z) = (y * cos_rx - z * sin_rx, y * sin_rx + z * cos_rx);
            let persp = (fov / (fov + z / base_r)).max(0.2);
            pos3.push([x, y, z]);
            proj.push(SphereProj {
                x: cx + x * persp + lean_x,
                y: cy + y * persp + lean_y,
                rgb: base,
                persp,
                dr: n.dr,
                e,
            });
        }

        if cfg.pull_texture == 1 {
            // Textura líquida: cada celda de la malla se rellena con dos
            // triángulos y se sombrea como membrana mojada. Las celdas se
            // pintan de lejos a cerca (algoritmo del pintor por perspectiva)
            // para que el frente tape al hemisferio trasero; la normal sale
            // del producto cruz de las aristas de la red y el color es un
            // reflejo falso del entorno: hondo abajo, brillante arriba, con
            // un especular suave que barre y un ribete tenue en el contorno.
            // Un solo tono en todo: solo varía la luminosidad.
            let mut normals = vec![[0.0_f32; 3]; proj.len()];
            for (idx, n) in self.sphere_nodes.iter().enumerate() {
                let p = pos3[idx];
                let q = pos3[n.link_r as usize];
                let dr = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
                let cr = if n.link_up[0] == u32::MAX {
                    [0.0; 3]
                } else {
                    let up = pos3[n.link_up[0] as usize];
                    let du = [up[0] - p[0], up[1] - p[1], up[2] - p[2]];
                    [
                        dr[1] * du[2] - dr[2] * du[1],
                        dr[2] * du[0] - dr[0] * du[2],
                        dr[0] * du[1] - dr[1] * du[0],
                    ]
                };
                let cl = (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
                if cl > 1e-6 {
                    normals[idx] = [cr[0] / cl, cr[1] / cl, cr[2] / cl];
                } else {
                    // Polos y celdas degeneradas: la normal radial.
                    let rl = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-6);
                    normals[idx] = [p[0] / rl, p[1] / rl, p[2] / rl];
                }
            }
            // Semivector del especular: la luz llega de arriba a la
            // izquierda y adelante; el espectador está en z negativo (persp
            // crece cuando z baja).
            let (hx, hy, hz) = (-0.42_f32, -0.58, -1.7);
            let hl = (hx * hx + hy * hy + hz * hz).sqrt();
            let (hx, hy, hz) = (hx / hl, hy / hl, hz / hl);
            // El horizonte del reflejo se mece lento: la luz corre por la
            // superficie en vez de quedarse pintada.
            let swy = (t * 0.7).sin() * 0.18;
            let shade = |i: usize| -> [f32; 4] {
                let nv = normals[i];
                // Reflejo del espectador sobre la normal (rv = 2(n·v)n - v):
                // su altura da el gradiente del entorno — brillo arriba,
                // sombra honda abajo— como metal pulido. El plástico pinta
                // la superficie con luz pareja; el líquido espeja.
                let ry = -2.0 * nv[2] * nv[1];
                let sky = ((-ry - 0.15 * nv[0] - swy) * 0.9 + 0.42).clamp(0.0, 1.0);
                let fres = (1.0 - (-nv[2]).max(0.0)).powi(4);
                let spec = (nv[0] * hx + nv[1] * hy + nv[2] * hz).max(0.0).powi(9);
                let e = proj[i].e;
                let k = (0.05
                    + 1.35 * sky * sky
                    + 0.35 * fres
                    + 0.55 * spec
                    + 0.5 * e * e
                    + 0.4 * kick * e)
                    .min(2.6);
                scale_rgb(base, k)
            };
            let mut cells = Vec::with_capacity(self.sphere_nodes.len());
            for (idx, n) in self.sphere_nodes.iter().enumerate() {
                let b = n.link_r as usize;
                let nb = &self.sphere_nodes[b];
                if n.link_up[0] == u32::MAX || nb.link_up[0] == u32::MAX {
                    continue;
                }
                let (c, d) = (nb.link_up[0] as usize, n.link_up[0] as usize);
                let depth =
                    (proj[idx].persp + proj[b].persp + proj[c].persp + proj[d].persp) * 0.25;
                cells.push((idx, b, c, d, depth));
            }
            cells.sort_by(|a, b| a.4.total_cmp(&b.4));
            for (i0, i1, i2, i3, _) in cells {
                let (q0, q1, q2, q3) = (proj[i0], proj[i1], proj[i2], proj[i3]);
                let (c0, c1, c2, c3) = (shade(i0), shade(i1), shade(i2), shade(i3));
                push_tri(out, (q0.x, q0.y), (q1.x, q1.y), (q2.x, q2.y), c0, c1, c2);
                push_tri(out, (q0.x, q0.y), (q2.x, q2.y), (q3.x, q3.y), c0, c2, c3);
            }
            // Sin red ni puntos: solo destellos mínimos en las crestas de
            // los picos.
            for p in &proj {
                if p.e < 0.6 {
                    continue;
                }
                let c = scale_rgb(base, 1.6 + 0.9 * p.e);
                let s = (dot * 0.4 * p.persp).max(0.4);
                push_tri(
                    out,
                    (p.x - s, p.y - s),
                    (p.x + s, p.y - s),
                    (p.x + s, p.y + s),
                    c,
                    c,
                    c,
                );
                push_tri(
                    out,
                    (p.x - s, p.y - s),
                    (p.x + s, p.y + s),
                    (p.x - s, p.y + s),
                    c,
                    c,
                    c,
                );
            }
        } else {
            // Red: los enlaces se tensan con la diferencia de estiramiento
            // radial, como en Esfera.
            let links = self.sphere_links;
            if links > 0 {
                let hw = (dot * 0.4).max(0.25);
                for (idx, n) in self.sphere_nodes.iter().enumerate() {
                    let a = proj[idx];
                    let mut seg = |b: usize| {
                        let b = proj[b];
                        let stretch = ((a.dr - b.dr).abs() / amp.max(0.05)).min(1.0);
                        let k = ((0.08 + 0.2 * level + 0.85 * stretch + 0.3 * kick * a.e)
                            * (0.35 + 0.5 * (a.persp + b.persp) * 0.5))
                            .min(1.2);
                        let c = scale_rgb(
                            [
                                (a.rgb[0] + b.rgb[0]) * 0.5,
                                (a.rgb[1] + b.rgb[1]) * 0.5,
                                (a.rgb[2] + b.rgb[2]) * 0.5,
                            ],
                            k,
                        );
                        push_segment(out, (a.x, a.y), (b.x, b.y), c, c, hw);
                    };
                    seg(n.link_r as usize);
                    if links >= 2 && n.link_up[0] != u32::MAX {
                        seg(n.link_up[0] as usize);
                    }
                    if links >= 3 && n.link_up[1] != u32::MAX {
                        seg(n.link_up[1] as usize);
                    }
                }
            }

            // Puntos: brillo por energía del jalón, destello al estirarse y
            // apagado con la profundidad del hemisferio trasero.
            for (idx, p) in proj.iter().enumerate() {
                let disp = (p.dr / amp.max(0.05)).abs().min(1.0);
                let shimmer = 0.3 * p.e * (idx as f32 * 0.618 + t * 9.0).sin();
                let k =
                    ((0.10 + 0.28 * level + 0.85 * p.e + 0.7 * disp + 0.5 * kick * p.e + shimmer)
                        * (0.45 + 0.4 * p.persp))
                        .min(2.6);
                let c = scale_rgb(p.rgb, k);
                let s = (dot * p.persp).max(0.5);
                push_tri(
                    out,
                    (p.x - s, p.y - s),
                    (p.x + s, p.y - s),
                    (p.x + s, p.y + s),
                    c,
                    c,
                    c,
                );
                push_tri(
                    out,
                    (p.x - s, p.y - s),
                    (p.x + s, p.y + s),
                    (p.x - s, p.y + s),
                    c,
                    c,
                    c,
                );
            }
        }

        let frames = self.frames();
        FeedbackParams {
            zoom: (1.0 + 0.010 * kick).powf(frames),
            rotation: -0.0012 * cfg.sphere_speed * frames,
            time: f.time,
            blur: 0.6,
            inject: 0.7,
            fade: remap_trail(cfg.fx_trail, 0.90, 0.975).powf(frames),
            ..self.feedback(cfg.fx_trail)
        }
    }

    // ------------------------------------------------------------------
    // Plenóptico: recreación HD del original de WMP (medido sobre el port
    // MIT wmp-legacy-visualizers). Tres modos: círculos ahumados (dos pares
    // de círculos de onda, paleta que cicla azul↔amarillo y verde↔naranja en
    // 120 s, zoom de retorno 1.05 y decaimiento 4), líneas (trazos naranja y
    // azul en espejo, zoom 1.03) y barras de espectro espejadas.
    // ------------------------------------------------------------------

    /// Color cíclico del Plenóptico: triángulo entre `a` y `b` con periodo
    /// `period` (segundos), escalado por el slider del ciclo.
    fn plen_pair(&self, a: [f32; 3], b: [f32; 3], t: f32, period: f32, cycle: f32) -> [f32; 3] {
        let u = (t / period.max(0.1) * cycle).fract();
        let tri = if u < 0.5 { u * 2.0 } else { 2.0 - u * 2.0 };
        [
            a[0] + (b[0] - a[0]) * tri,
            a[1] + (b[1] - a[1]) * tri,
            a[2] + (b[2] - a[2]) * tri,
        ]
    }

    fn plenoptic(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let (w, h) = (f.width, f.height);
        let (_cx, cy) = f.center();
        let level = f.analysis.level.clamp(0.0, 1.0);
        let kick = self.kick;
        let custom = palette::custom(f.cfg);
        let wave = &f.analysis.waveform;
        let n = wave.len();
        let hw = (f.cfg.line_width * f.ppp * 0.9).max(0.8);
        // El original usa los dos canales; nuestro análisis es mono, así que
        // el segundo trazo lee la onda invertida.
        let sample = |i: usize, flip: bool| -> f32 {
            let v = wave.get(i).copied().unwrap_or(0.0);
            if flip { -v } else { v }
        };

        match f.cfg.plen_mode {
            0 => {
                // Círculos ahumados: dos pares de círculos de onda.
                let c1 = match &custom {
                    Some(colors) => palette::cycle3(colors, self.hue),
                    None => self.plen_pair(
                        [0.0, 0.0, 1.0],
                        [1.0, 1.0, 0.0],
                        f.time,
                        120.0,
                        f.cfg.plen_cycle,
                    ),
                };
                let c2 = match &custom {
                    Some(colors) => palette::cycle3(colors, self.hue + 0.3),
                    None => self.plen_pair(
                        [0.0, 1.0, 0.0],
                        [1.0, 0.63, 0.0],
                        f.time,
                        112.64,
                        f.cfg.plen_cycle,
                    ),
                };
                for (xf, color, flip) in [(0.35_f32, c1, false), (0.65_f32, c2, true)] {
                    let ox = w * xf;
                    for (radius, boost) in [(0.25_f32, 1.0_f32), (0.255, 0.75)] {
                        let r0 = f.min_dim() * radius;
                        let cc = scale_rgb(color, boost * (0.8 + 0.5 * level + 0.4 * kick));
                        let mut prev: Option<(f32, f32)> = None;
                        let mut first: Option<(f32, f32)> = None;
                        // En el original el radio ES la onda (rosa radial:
                        // rr = wave*r/256), no un círculo con temblor.
                        for i in 0..512 {
                            let ang = i as f32 / 512.0 * TAU;
                            let idx = (i * n / 512).min(n - 1);
                            let wave01 = (sample(idx, flip) * 0.5 + 0.5).clamp(0.0, 1.0);
                            let r = (wave01.max(0.03)) * r0;
                            let p = (ox + ang.cos() * r, cy + ang.sin() * r);
                            if let Some(pp) = prev {
                                push_segment(out, pp, p, cc, cc, hw);
                            }
                            prev = Some(p);
                            if i == 0 {
                                first = Some(p);
                            }
                        }
                        if let (Some(pp), Some(pf)) = (prev, first) {
                            push_segment(out, pp, pf, cc, cc, hw);
                        }
                    }
                }
                FeedbackParams {
                    // El original: zoom de retorno 1.05 y decaimiento 4/255 por
                    // cuadro — el "humo". Sin giro de tono: el movimiento de
                    // color ya lo da la paleta cíclica.
                    zoom: 1.05_f32.powf(self.wmp_frames()),
                    fade: remap_trail(f.cfg.fx_trail, 0.965, 0.9945).powf(self.wmp_frames()),
                    blur: 1.0,
                    inject: 0.7,
                    time: f.time,
                    ..self.feedback(f.cfg.fx_trail)
                }
            }
            1 => {
                // Líneas ahumadas: trazos naranja abajo, azul arriba, espejo.
                // Centros medidos: la onda barre la mitad del alto centrada en
                // 0.375 (naranja) y 0.625 (azul).
                let orange = match &custom {
                    Some(colors) => palette::cycle3(colors, self.hue + 0.05),
                    None => [1.0, 0.63, 0.0],
                };
                let blue = match &custom {
                    Some(colors) => palette::cycle3(colors, self.hue + 0.5),
                    None => [0.0, 0.2, 1.0],
                };
                let amp_l = h * 0.25 * f.cfg.sensitivity.max(0.0) / 1.5;
                for (yf, color, flip) in [
                    (0.375_f32, orange, false),
                    (0.385, orange, false),
                    (0.625, blue, true),
                    (0.635, blue, true),
                ] {
                    let yc = h * yf;
                    let mut prev: Option<(f32, f32)> = None;
                    for i in 0..256 {
                        let x = i as f32 / 255.0 * w;
                        let y = yc + sample(i * n / 256, flip) * amp_l;
                        let c = scale_rgb(color, 0.8 + 0.5 * level + 0.4 * kick);
                        if let Some(pp) = prev {
                            push_segment(out, pp, (x, y), c, c, hw);
                        }
                        prev = Some((x, y));
                    }
                }
                FeedbackParams {
                    zoom: 1.03_f32.powf(self.wmp_frames()),
                    fade: remap_trail(f.cfg.fx_trail, 0.965, 0.9945).powf(self.wmp_frames()),
                    blur: 1.0,
                    inject: 0.7,
                    time: f.time,
                    ..self.feedback(f.cfg.fx_trail)
                }
            }
            _ => {
                // Vox: barras de espectro espejadas sobre la fila media, con
                // el degradado naranja→amarillo del original (vgrad) del centro
                // hacia las puntas.
                let bars = 64_usize;
                resample_bands(&f.analysis.bands, bars, &mut self.bands);
                let bw = w / bars as f32;
                for i in 0..bars {
                    let v = self.bands[i].clamp(0.0, 1.0);
                    let bh = v * h * 0.45;
                    let x0 = i as f32 * bw;
                    let (c0, c1) = match &custom {
                        Some(colors) => (
                            palette::cycle3(colors, self.hue + 0.3),
                            palette::cycle3(colors, self.hue + 0.55),
                        ),
                        None => ([1.0, 0.63, 0.0], [1.0, 1.0, 0.0]),
                    };
                    let x = x0 + bw * 0.5;
                    let steps = 8;
                    for k in 0..steps {
                        let t0 = k as f32 / steps as f32;
                        let t1 = (k + 1) as f32 / steps as f32;
                        let ca = [
                            c0[0] + (c1[0] - c0[0]) * t0,
                            c0[1] + (c1[1] - c0[1]) * t0,
                            c0[2] + (c1[2] - c0[2]) * t0,
                        ];
                        let cb = [
                            c0[0] + (c1[0] - c0[0]) * t1,
                            c0[1] + (c1[1] - c0[1]) * t1,
                            c0[2] + (c1[2] - c0[2]) * t1,
                        ];
                        let ca = scale_rgb(ca, 0.5 + 0.7 * v);
                        let cb = scale_rgb(cb, 0.5 + 0.7 * v);
                        let (y0, y1) = (cy - bh * t1, cy - bh * t0);
                        push_segment(out, (x, y0), (x, y1), cb, ca, bw * 0.8);
                        let (y2, y3) = (cy + bh * t0, cy + bh * t1);
                        push_segment(out, (x, y2), (x, y3), ca, cb, bw * 0.8);
                    }
                }
                FeedbackParams {
                    // Vox no hace zoom: solo el blur in place con decaimiento.
                    fade: remap_trail(f.cfg.fx_trail, 0.965, 0.9945).powf(self.wmp_frames()),
                    blur: 1.0,
                    inject: 0.75,
                    time: f.time,
                    ..self.feedback(f.cfg.fx_trail)
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // Atractor: un sistema caótico integrándose en vivo (RK2), dibujado
    // como línea cuya cola es la estela; varias trayectorias se trenzan en
    // el mismo atractor y solo Lorenz se espejea (su simetría de mariposa).
    // Los graves estiran el caos, el golpe empuja la trayectoria.
    // ------------------------------------------------------------------

    fn attractor(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        resample_bands(&f.analysis.bands, 3, &mut self.bands);
        let (bass, mid) = (self.bands[0], self.bands[1]);
        let kick = self.kick;
        let level = f.analysis.level.clamp(0.0, 1.0);
        let (cx, cy) = f.center();
        let custom = palette::custom(f.cfg);
        let color_at = |t: f32| match &custom {
            Some(colors) => palette::cycle3(colors, t),
            None => palette::sample(palette::ALCHEMY, t.rem_euclid(1.0)),
        };

        // Selector de sistema: cada uno trae su dinámica, su paso de
        // integración, su centro y su escala en pantalla. El slider «caos»
        // estira el parámetro crítico de cada uno y los graves lo empujan.
        let system = f.cfg.attractor_system.min(3);
        let trails = f.cfg.attractor_trails.clamp(1, 3) as usize;
        // Semillas desfasadas: el caos las separa y se trenzan solas.
        let seeds: Vec<[f32; 3]> = (0..trails)
            .map(|i| {
                let d = i as f32 * 0.015;
                match system {
                    1 => [0.1 + d, 0.0, 0.0],     // Rössler
                    2 => [0.4 + d, 0.2 + d, 0.4], // Aizawa
                    3 => [0.1 + d, d, 0.0],       // Thomas
                    _ => [0.1 + d, 0.0, 24.0],    // Lorenz
                }
            })
            .collect();
        if self.att_system != system || self.att_p.len() != trails {
            self.att_system = system;
            self.att_p = seeds.clone();
            self.att_tail = (0..trails).map(|_| Vec::with_capacity(400)).collect();
        }
        let (deriv, h, center_z, scale_f): (Box<dyn Fn([f32; 3]) -> [f32; 3]>, f32, f32, f32) =
            match system {
                // Rössler: espiral plana que sube y cae en cascada.
                1 => {
                    let c =
                        (3.5 + (f.cfg.attractor_rho - 20.0) * 0.08 + bass * 0.4).clamp(2.5, 8.4);
                    (
                        Box::new(move |p: [f32; 3]| -> [f32; 3] {
                            [-p[1] - p[2], p[0] + 0.2 * p[1], 0.2 + p[2] * (p[0] - c)]
                        }),
                        0.012,
                        4.0,
                        0.030,
                    )
                }
                // Aizawa: un toro que se deshace hacia su centro.
                2 => {
                    let d = (f.cfg.attractor_rho * 0.125 + bass * 0.25).min(4.5);
                    (
                        Box::new(move |p: [f32; 3]| -> [f32; 3] {
                            [
                                (p[2] - 0.7) * p[0] - d * p[1],
                                d * p[0] + (p[2] - 0.7) * p[1],
                                0.6 + 0.95 * p[2]
                                    - p[2] * p[2] * p[2] / 3.0
                                    - (p[0] * p[0] + p[1] * p[1]) * (1.0 + 0.25 * p[2])
                                    + 0.1 * p[2] * p[0] * p[0] * p[0],
                            ]
                        }),
                        0.008,
                        0.5,
                        0.16,
                    )
                }
                // Thomas: senos entrelazados, giro lentísimo y sinuoso.
                3 => {
                    let b = (0.32 - f.cfg.attractor_rho * 0.004 - bass * 0.01).max(0.08);
                    (
                        Box::new(move |p: [f32; 3]| -> [f32; 3] {
                            [
                                p[1].sin() - b * p[0],
                                p[2].sin() - b * p[1],
                                p[0].sin() - b * p[2],
                            ]
                        }),
                        0.02,
                        0.0,
                        0.075,
                    )
                }
                // Lorenz (por defecto): la mariposa clásica.
                _ => {
                    let rho = f.cfg.attractor_rho + bass * 3.0;
                    (
                        Box::new(move |p: [f32; 3]| -> [f32; 3] {
                            [
                                10.0 * (p[1] - p[0]),
                                p[0] * (rho - p[2]) - p[1],
                                p[0] * p[1] - 8.0 / 3.0 * p[2],
                            ]
                        }),
                        0.004,
                        25.0,
                        0.016,
                    )
                }
            };

        // En el golpe el atractor salta de tono y recibe un empujón: la
        // trayectoria se descarrila un instante y el caos vuelve a tejerla.
        if f.analysis.beat {
            self.hue = (self.hue + 0.02 * kick).rem_euclid(1.0);
            let jitter = match system {
                1 => 0.30, // Rössler
                2 => 0.05, // Aizawa
                3 => 0.15, // Thomas
                _ => 0.15, // Lorenz
            } * kick;
            let jolts: Vec<[f32; 3]> = (0..self.att_p.len())
                .map(|_| {
                    [
                        (self.random() * 2.0 - 1.0) * jitter,
                        (self.random() * 2.0 - 1.0) * jitter,
                        (self.random() * 2.0 - 1.0) * jitter,
                    ]
                })
                .collect();
            for (p, j) in self.att_p.iter_mut().zip(jolts) {
                p[0] += j[0];
                p[1] += j[1];
                p[2] += j[2];
            }
        }

        // Integración (Runge-Kutta 2) de todas las trayectorias.
        let steps = ((f.cfg.attractor_speed * 5.0).round() as usize).clamp(0, 20);
        let cap = 380;
        for _ in 0..steps {
            for pi in 0..self.att_p.len() {
                let p = self.att_p[pi];
                let k1 = deriv(p);
                let mid_p = [
                    p[0] + k1[0] * h * 0.5,
                    p[1] + k1[1] * h * 0.5,
                    p[2] + k1[2] * h * 0.5,
                ];
                let k2 = deriv(mid_p);
                let np = [p[0] + k2[0] * h, p[1] + k2[1] * h, p[2] + k2[2] * h];
                if np[0].is_finite() && np[1].is_finite() && np[2].is_finite() {
                    self.att_p[pi] = np;
                } else {
                    // Un sistema desbordado se re-siembra en su semilla.
                    self.att_p[pi] = seeds[pi.min(seeds.len() - 1)];
                    self.att_tail[pi].clear();
                }
                self.att_tail[pi].push(self.att_p[pi]);
                if self.att_tail[pi].len() > cap {
                    let excess = self.att_tail[pi].len() - cap;
                    self.att_tail[pi].drain(0..excess);
                }
            }
        }

        // Proyección: giro lento alrededor de Y (los medios la aceleran),
        // centrado en el corazón de cada sistema.
        let yaw = f.time * (0.25 + 0.4 * mid);
        let (sin_y, cos_y) = yaw.sin_cos();
        let scale = f.min_dim() * scale_f * f.cfg.attractor_scale;
        // Profundidad normalizada: la unidad de cada sistema entra igual
        // de cerca en la perspectiva.
        let depth_d = 20.0 * 0.016 / scale_f;
        let project = |p: &[f32; 3]| -> (f32, f32, f32) {
            let (x, y) = (p[0] * cos_y - p[1] * sin_y, p[0] * sin_y + p[1] * cos_y);
            // Perspectiva leve: la profundidad es el eje Y girado.
            let persp = 2.0 / (2.0 + y / depth_d).max(0.4);
            (
                cx + x * scale * persp,
                cy - (p[2] - center_z) * scale * persp,
                persp,
            )
        };
        let hw = (f.cfg.line_width * f.ppp).max(0.7);
        // Solo Lorenz tiene la simetría de la mariposa: el espejo dibuja
        // la otra ala; los demás sistemas no son simétricos.
        let mirror = system == 0;
        for (pi, tail) in self.att_tail.iter().enumerate() {
            let total = tail.len();
            if total < 2 {
                continue;
            }
            // Cada trayectoria lleva su tono para que se distingan.
            let tone_off = pi as f32 * 0.33;
            for i in 1..total {
                // El trazo nuevo brilla; el viejo se apaga (y la estela lo lleva).
                let u = i as f32 / total.max(1) as f32;
                let bright = u.powf(1.5) * (0.35 + 0.75 * level + 0.5 * kick);
                let tone = self.hue + tone_off + u * 0.15;
                let c = scale_rgb(color_at(tone), bright);
                let (ax, ay, pa) = project(&tail[i - 1]);
                let (bx, by, pb) = project(&tail[i]);
                let w = hw * (0.5 + 0.7 * u) * ((pa + pb) * 0.5);
                push_segment(out, (ax, ay), (bx, by), c, c, w);
                if mirror {
                    // Espejo: la otra ala de la mariposa.
                    let (ax2, bx2) = (cx - (ax - cx), cx - (bx - cx));
                    push_segment(out, (ax2, ay), (bx2, by), c, c, w);
                }
            }
        }

        let frames = self.frames();
        FeedbackParams {
            swirl: 0.0025 * frames.min(2.0),
            rotation: 0.0012 * frames,
            zoom: (1.0 + 0.003 * bass).powf(frames),
            time: f.time,
            hue_shift: 0.004 * f.cfg.color_cycle * frames,
            blur: 0.7,
            inject: 0.65,
            fade: remap_trail(f.cfg.fx_trail, 0.91, 0.98).powf(frames),
            ..self.feedback(f.cfg.fx_trail)
        }
    }
}

/// Lleva el slider `fx_trail` al rango de persistencia propio de un preset:
/// 0.80–0.98 cae en `lo..hi`; fuera de ahí sigue la misma recta.
fn remap_trail(trail: f32, lo: f32, hi: f32) -> f32 {
    let t = (trail - 0.80) / 0.18;
    (lo + (hi - lo) * t).clamp(0.3, 0.998)
}

/// Paleta `base → mid → high` con los colores personalizados del preset.
fn custom_wmp(cfg: &VisualCfg) -> Option<([f32; 3], [f32; 3], [f32; 3])> {
    palette::custom(cfg).map(|[a, b, c]| (srgb_to_linear(a), srgb_to_linear(b), srgb_to_linear(c)))
}

/// Paletas de las visualizaciones Ambience de WMP.
#[derive(Clone, Copy)]
enum PaletteStyle {
    /// Fondo oscuro de un tono y líneas del tono opuesto (Niagara).
    Contrast,
    /// Un solo tono: fondo oscuro, medio y casi blanco (Windmill).
    Mono,
}

/// Paleta `base → mid → high` en espacio lineal. Los valores salen de medir
/// el original (sRGB): Niagara fondo (3,33,33), líneas (230,90,90), núcleo
/// casi blanco; Windmill (71,71,25) → (156,161,97) → (243,246,222).
fn wmp_palette(hue: f32, style: PaletteStyle) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let h = hue.rem_euclid(1.0);
    let (base, mid, high) = match style {
        PaletteStyle::Contrast => (
            hsl_to_rgb(h, 0.83, 0.07),
            hsl_to_rgb((h + 0.5).rem_euclid(1.0), 0.75, 0.63),
            hsl_to_rgb((h + 0.5).rem_euclid(1.0), 1.0, 0.97),
        ),
        PaletteStyle::Mono => (
            hsl_to_rgb(h, 0.48, 0.19),
            hsl_to_rgb(h, 0.3, 0.6),
            hsl_to_rgb(h, 0.6, 0.91),
        ),
    };
    (
        srgb_to_linear(base),
        srgb_to_linear(mid),
        srgb_to_linear(high),
    )
}

fn srgb_to_linear(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
}
