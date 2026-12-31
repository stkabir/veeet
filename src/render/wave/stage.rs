//! Escenas con profundidad y partículas propias: Túnel, Terreno, Fuegos
//! artificiales y Cimática. La Galaxia va en `galaxy`, las de enjambre en
//! `swarm` y las esferas en `orbs`.
//!
//! Como en [`super::fx`], cada builder dibuja su geometría en `out` y devuelve
//! los parámetros del feedback de GPU. El pase de geometría no mezcla: lo
//! último que se dibuja tapa lo anterior, así que todo va de lejos a cerca.

mod bolts;
mod flames;
mod galaxy;
mod honeycomb;
mod image;
mod leds;
mod logo;
mod mesh;
mod orbs;
mod pipes;
mod ripple;
mod spectrum;
mod spirograph;
mod staytrue;
mod swarm;

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

use bytemuck::Zeroable;

use super::fx::{Frame, remap_trail};
use super::{
    MAX_VERTICES, Vertex, hsl_to_rgb, push_disc, push_segment, push_tri, resample_bands, scale_rgb,
};
use crate::render::alchemy::FeedbackParams;
use crate::render::palette;
use crate::visual::VisualPreset;

/// Bandas del espectro que guarda cada cuadro del historial.
const ECHO_BANDS: usize = 32;
/// Cuadros del historial: ~1 s a 60 Hz.
const ECHO_LEN: usize = 64;
/// Chispas vivas como máximo.
const MAX_SPARKS: usize = 7000;
/// Filas de la rejilla donde se calcula la placa de Cimática.
const PLATE_ROWS: usize = 108;
/// Figuras clásicas de Cimática, de la más simple a la más fina.
const FIGURES: [(f32, f32); 14] = [
    (1.0, 2.0),
    (1.0, 3.0),
    (2.0, 3.0),
    (1.0, 4.0),
    (2.0, 4.0),
    (3.0, 4.0),
    (1.0, 5.0),
    (2.0, 5.0),
    (3.0, 5.0),
    (4.0, 5.0),
    (2.0, 7.0),
    (3.0, 7.0),
    (5.0, 6.0),
    (4.0, 7.0),
];

/// Cohete que sube: posición y velocidad en altos de pantalla.
struct Rocket {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    hue: f32,
}

struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// 1 al nacer, 0 al apagarse.
    life: f32,
    decay: f32,
    hue: f32,
    /// Parpadea al final (crepitar).
    crackle: bool,
}

/// Vibración de la placa de Cimática: `cos(nx)·cos(my) + sign·cos(mx)·cos(ny)`.
/// Una figura suma hasta tres, y los pesos `amp` suman 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Wave {
    n: f32,
    m: f32,
    sign: f32,
    amp: f32,
}

type Figure = [Wave; 3];

/// Figura clásica: una sola onda.
fn classic((n, m): (f32, f32)) -> Figure {
    [Wave { n, m, sign: -1.0, amp: 1.0 }, Wave::default(), Wave::default()]
}

struct Grain {
    x: f32,
    y: f32,
    speed: f32,
    /// Qué tan lejos de la línea quieta descansa: le da grosor al montón.
    rest: f32,
}

pub struct StageState {
    dt: f32,
    hue: f32,
    kick: f32,
    rng: u32,
    bands: Vec<f32>,
    /// Espectros recientes (el primero es el actual): el sonido viaja por la
    /// profundidad en vez de mover todo a la vez.
    echo: VecDeque<[f32; ECHO_BANDS]>,
    echo_tick: f32,
    /// Distancia recorrida en Túnel y Terreno.
    travel: f32,
    /// Profundidad de cada anillo de luz del túnel.
    pulses: Vec<f32>,
    rockets: Vec<Rocket>,
    sparks: Vec<Spark>,
    since_launch: f32,
    galaxy: galaxy::Galaxy,
    grains: Vec<Grain>,
    figure: Figure,
    figure_from: Figure,
    /// Modo (`cymatics_mode`) con el que se armó `figure`.
    figure_mode: u32,
    /// Peso propio de cada onda, antes de seguir a su banda.
    figure_base: [f32; 3],
    /// Modo continuo: nota (0..1) y fase de cada onda.
    glide: [f32; 3],
    glide_phase: [f32; 3],
    /// Desplazamiento de la placa y su pendiente en cada punto de la rejilla.
    plate: Vec<[f32; 3]>,
    swarm: swarm::Swarm,
    orbs: orbs::Orbs,
    spectrum: spectrum::Spectrum,
    leds: leds::Leds,
    honeycomb: honeycomb::Honeycomb,
    spirograph: spirograph::Spirograph,
    bolts: bolts::Bolts,
    pipes: pipes::Pipes,
    staytrue: staytrue::StayTrue,
    picture: image::Picture,
    meshes: mesh::Meshes,
    figure_mix: f32,
    figure_age: f32,
    figure_count: usize,
}

/// Valor fijo 0..1 para una celda entera.
fn hash(x: i32, y: i32) -> f32 {
    let mut h =
        (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ 0x27D4_EB2F;
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// Deja los pesos de la figura sumando 1.
fn normalize(figure: &mut Figure) {
    let total: f32 = figure.iter().map(|w| w.amp).sum();
    for wave in figure {
        wave.amp /= total.max(1e-3);
    }
}

/// Valor interpolado de una rejilla de `cols`×`rows` en `(u, v)` de 0 a 1.
fn sample(cells: &[[f32; 3]], cols: usize, rows: usize, u: f32, v: f32) -> [f32; 3] {
    let u = u.clamp(0.0, 1.0) * (cols - 1) as f32;
    let v = v.clamp(0.0, 1.0) * (rows - 1) as f32;
    let (i, j) = ((u as usize).min(cols - 2), (v as usize).min(rows - 2));
    let (fu, fv) = (u - i as f32, v - j as f32);
    let k = j * cols + i;
    let (a, b, c, d) = (cells[k], cells[k + 1], cells[k + cols], cells[k + cols + 1]);
    [0, 1, 2].map(|e| {
        let top = a[e] + (b[e] - a[e]) * fu;
        let bottom = c[e] + (d[e] - c[e]) * fu;
        top + (bottom - top) * fv
    })
}

/// Valor de `bands` en `u` (0 graves, 1 agudos), interpolado.
fn pick(bands: &[f32; ECHO_BANDS], u: f32) -> f32 {
    let x = u.clamp(0.0, 1.0) * (ECHO_BANDS - 1) as f32;
    let i = (x as usize).min(ECHO_BANDS - 2);
    bands[i] + (bands[i + 1] - bands[i]) * (x - i as f32)
}

fn push_quad(out: &mut Vec<Vertex>, p: (f32, f32), half: f32, c: [f32; 4]) {
    let (l, t, r, b) = (p.0 - half, p.1 - half, p.0 + half, p.1 + half);
    push_tri(out, (l, t), (r, t), (r, b), c, c, c);
    push_tri(out, (l, t), (r, b), (l, b), c, c, c);
}

impl StageState {
    pub fn new() -> Self {
        Self {
            dt: 0.0,
            hue: 0.0,
            kick: 0.0,
            rng: 0x51F1_5EED,
            bands: Vec::with_capacity(64),
            echo: VecDeque::with_capacity(ECHO_LEN + 1),
            echo_tick: 0.0,
            travel: 0.0,
            pulses: Vec::new(),
            rockets: Vec::new(),
            sparks: Vec::new(),
            since_launch: 0.0,
            galaxy: galaxy::Galaxy::new(),
            grains: Vec::new(),
            figure: classic(FIGURES[4]),
            figure_from: classic(FIGURES[4]),
            figure_mode: 0,
            figure_base: [1.0, 0.0, 0.0],
            glide: [0.5; 3],
            glide_phase: [0.0, 2.1, 4.2],
            plate: Vec::new(),
            swarm: swarm::Swarm::new(),
            orbs: orbs::Orbs::new(),
            spectrum: spectrum::Spectrum::new(),
            leds: leds::Leds::new(),
            honeycomb: honeycomb::Honeycomb::new(),
            spirograph: spirograph::Spirograph::new(),
            bolts: bolts::Bolts::new(),
            pipes: pipes::Pipes::new(),
            staytrue: staytrue::StayTrue::new(),
            picture: image::Picture::new(),
            meshes: mesh::Meshes::default(),
            figure_mix: 1.0,
            figure_age: 0.0,
            figure_count: 0,
        }
    }

    /// Al cambiar de escena no se arrastra lo que dejó la anterior.
    pub fn enter(&mut self) {
        self.kick = 0.0;
        self.echo.clear();
        self.pulses.clear();
        self.rockets.clear();
        self.sparks.clear();
        self.since_launch = 0.0;
        self.galaxy.clear();
        self.grains.clear();
        self.swarm.clear();
        self.orbs.clear();
        self.spectrum.clear();
        self.leds.clear();
        self.honeycomb.clear();
        self.spirograph.clear();
        self.bolts.clear();
        self.pipes.clear();
        self.staytrue.clear();
        self.picture.clear();
        self.meshes.clear();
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

    /// Dibuja la escena y devuelve el feedback.
    pub fn build(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        self.dt = f.dt;
        self.hue = (self.hue + self.dt * 0.02 * f.cfg.color_cycle).rem_euclid(1.0);
        if f.analysis.beat {
            self.kick = self.kick.max(0.55 + 0.45 * f.analysis.beat_strength.clamp(0.0, 1.0));
        } else {
            self.kick *= (-self.dt * 5.5).exp();
        }
        self.push_echo(f);
        match f.cfg.preset {
            VisualPreset::Tunnel => self.tunnel(out, f),
            VisualPreset::Terrain => self.terrain(out, f),
            VisualPreset::Fireworks => self.fireworks(out, f),
            VisualPreset::Galaxy => self.galaxy(out, f),
            VisualPreset::Cymatics => self.cymatics(out, f),
            VisualPreset::Particles => self.mesh(out, f),
            VisualPreset::Silk => self.silk(out, f),
            VisualPreset::Shapes => self.shapes(out, f),
            VisualPreset::Flock => self.flock(out, f),
            VisualPreset::SphereBubble => self.bubble(out, f),
            VisualPreset::SpherePulse => self.pulse(out, f),
            VisualPreset::Gravity => self.wells(out, f),
            VisualPreset::Spectrum => self.spectrum(out, f),
            VisualPreset::Leds => self.leds(out, f),
            VisualPreset::Flames => self.flames(out, f),
            VisualPreset::Honeycomb => self.honeycomb(out, f),
            VisualPreset::Spirograph => self.spirograph(out, f),
            VisualPreset::Bolts => self.bolts(out, f),
            VisualPreset::Pipes => self.pipes(out, f),
            VisualPreset::StayTrue => self.staytrue(out, f),
            VisualPreset::Image => self.picture(out, f),
            VisualPreset::MeshBubble => self.mesh_bubble(out, f),
            VisualPreset::MeshPulse => self.mesh_pulse(out, f),
            VisualPreset::MeshSheet => self.mesh_sheet(out, f),
            VisualPreset::MeshShapes => self.mesh_shapes(out, f),
            _ => FeedbackParams::zeroed(),
        }
    }

    /// Guarda el espectro 60 veces por segundo, sin importar los fps.
    fn push_echo(&mut self, f: &Frame<'_>) {
        resample_bands(&f.analysis.bands, ECHO_BANDS, &mut self.bands);
        let mut now = [0.0; ECHO_BANDS];
        for (slot, band) in now.iter_mut().zip(&self.bands) {
            *slot = *band;
        }
        self.echo_tick += self.dt * 60.0;
        while self.echo_tick >= 1.0 || self.echo.is_empty() {
            self.echo.push_front(now);
            self.echo_tick = (self.echo_tick - 1.0).max(0.0);
        }
        self.echo.truncate(ECHO_LEN);
    }

    /// Banda en `u` (0 graves, 1 agudos) hace `age` segundos.
    fn echo_at(&self, u: f32, age: f32) -> f32 {
        let Some(last) = self.echo.len().checked_sub(1) else { return 0.0 };
        let row = &self.echo[((age * 60.0) as usize).min(last)];
        let x = u.clamp(0.0, 1.0) * (ECHO_BANDS - 1) as f32;
        let i = (x as usize).min(ECHO_BANDS - 2);
        row[i] + (row[i + 1] - row[i]) * (x - i as f32)
    }

    fn average(&self, from: usize, to: usize) -> f32 {
        let Some(row) = self.echo.front() else { return 0.0 };
        row[from..to].iter().sum::<f32>() / (to - from) as f32
    }

    /// Deriva lenta de tono: colorea sin perder la paleta de la escena.
    fn drift(&self) -> f32 {
        0.07 * (self.hue * TAU).sin()
    }

    /// Como [`Self::echo_at`], promediado con los vecinos: una nota sola hace
    /// una ola y no un pico.
    fn echo_soft(&self, u: f32, age: f32) -> f32 {
        const D: f32 = 0.05;
        0.4 * self.echo_at(u, age)
            + 0.3 * (self.echo_at((u - D).abs(), age) + self.echo_at(u + D, age))
    }

    /// Espectro de ahora con las notas bien repartidas: una curva sin picos
    /// para deformar siluetas y trazos.
    fn swell(&self) -> [f32; ECHO_BANDS] {
        let raw: [f32; ECHO_BANDS] =
            std::array::from_fn(|i| self.echo_at(i as f32 / (ECHO_BANDS - 1) as f32, 0.0));
        std::array::from_fn(|i| {
            let near = |r: i32| {
                let k = (i as i32 + r).clamp(0, ECHO_BANDS as i32 - 1) as usize;
                raw[k] * (-0.12 * (r * r) as f32).exp()
            };
            (-5..=5).map(near).sum::<f32>() / 5.0
        })
    }

    fn frames(&self) -> f32 {
        (self.dt * 60.0).clamp(0.0, 6.0)
    }

    /// Estela de `fade` por cuadro sin mover la imagen. `gain` es el brillo de
    /// algo quieto: se inyecta lo que se apaga, así no se quema al acumular.
    fn trail(&self, fade: f32, gain: f32) -> FeedbackParams {
        FeedbackParams {
            resolution: [1.0, 1.0],
            zoom: 1.0,
            fade: fade.powf(self.frames()),
            blur: 0.4,
            inject: (1.0 - fade) * gain,
            ..FeedbackParams::zeroed()
        }
    }

    // ------------------------------------------------------------------
    // Túnel: vuelo por anillos que ondulan con el espectro. El sonido entra
    // por la boca y corre hacia el fondo; cada golpe manda un anillo de luz
    // desde el fondo hacia la cámara.
    // ------------------------------------------------------------------

    fn tunnel(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        const RINGS: i32 = 46;
        const DEPTH: f32 = RINGS as f32;
        const RADIUS: f32 = 3.0;
        let cfg = f.cfg;
        let bass = self.average(0, 5);
        let speed = cfg.tunnel_speed * (3.0 + 7.0 * bass + 9.0 * self.kick);
        self.travel = (self.travel + speed * self.dt).rem_euclid(100_000.0);
        if f.analysis.beat {
            self.pulses.push(DEPTH);
        }
        let dt = self.dt;
        self.pulses.retain_mut(|z| {
            *z -= 55.0 * dt;
            *z > 0.0
        });

        let sides = cfg.tunnel_sides.max(3) as usize;
        let (cx, cy) = f.center();
        let focal = f.min_dim() * 0.62;
        let custom = palette::custom(cfg);
        let amp = 0.8 * f.sens();
        let half_w = (cfg.line_width * f.ppp * 0.5).max(0.5);
        let path = |s: f32| {
            let k = 6.0 * cfg.tunnel_curve;
            (k * ((s * 0.055).sin() + 0.4 * (s * 0.021).sin()), k * 0.7 * (s * 0.043 + 1.0).sin())
        };
        let eye = path(self.travel);
        let first = self.travel.floor() as i32;

        let mut far: Vec<((f32, f32), [f32; 4])> = Vec::with_capacity(sides);
        let mut near: Vec<((f32, f32), [f32; 4])> = Vec::with_capacity(sides);
        for k in (1..=RINGS).rev() {
            let s = (first + k) as f32;
            let z = s - self.travel;
            if z < 0.35 {
                continue;
            }
            let at = path(s);
            let center = (cx + (at.0 - eye.0) / z * focal, cy + (at.1 - eye.1) / z * focal);
            let twist = s * 0.05 + f.time * 0.08;
            let pulse: f32 =
                self.pulses.iter().map(|p| (-((z - p) * 0.55).powi(2)).exp()).sum::<f32>();
            // Niebla al fondo, y apagado suave al pasar por la cámara.
            let fog = (-z * 0.045).exp() * ((z - 0.35) * 0.8).min(1.0);
            near.clear();
            for i in 0..sides {
                let u = i as f32 / sides as f32;
                // Espejo: graves arriba, agudos abajo, sin costura.
                let e = self.echo_soft((2.0 * u - 1.0).abs(), z * 0.011);
                let r = RADIUS * (1.0 - amp * e * 0.6 + 0.12 * pulse) / z * focal;
                let a = u * TAU + twist - PI * 0.5;

                let rgb = match &custom {
                    Some(colors) => palette::cycle3(colors, self.hue + s * 0.012 + 0.18 * e),
                    // Cian, violeta y magenta por tramos; la energía calienta.
                    None => hsl_to_rgb(
                        0.68 + 0.17 * (s * 0.16).sin() + 0.18 * e + self.drift(),
                        1.0,
                        0.6,
                    ),
                };
                let light = fog * (0.55 + 2.6 * e * e + 0.8 * e + 2.6 * pulse);
                near.push((
                    (center.0 + a.cos() * r, center.1 + a.sin() * r),
                    scale_rgb(rgb, light.min(4.0)),
                ));
            }
            let w = half_w * (3.0 / z).clamp(0.6, 3.0);
            if !far.is_empty() {
                // Las aristas a lo largo dan la sensación de avance.
                let step = (sides / 16).max(1);
                for i in (0..sides).step_by(step) {
                    let (a, b) = (far[i], near[i]);
                    let dim = |c: [f32; 4]| [c[0] * 0.5, c[1] * 0.5, c[2] * 0.5, 1.0];
                    push_segment(out, a.0, b.0, dim(a.1), dim(b.1), w * 0.6);
                }
            }
            for i in 0..sides {
                let (a, b) = (near[i], near[(i + 1) % sides]);
                push_segment(out, a.0, b.0, a.1, b.1, w);
            }
            std::mem::swap(&mut far, &mut near);
        }

        let fade = remap_trail(cfg.fx_trail, 0.55, 0.93);
        FeedbackParams {
            zoom: (1.0 + 0.004 * speed.min(20.0) * 0.5).powf(self.frames()),
            rotation: 0.0015 * self.frames(),
            ..self.trail(fade, 2.6)
        }
    }

    // ------------------------------------------------------------------
    // Terreno: valle de alambre con montañas a los lados que son el espectro
    // (graves junto al camino, agudos en las orillas) y un sol a rayas.
    // ------------------------------------------------------------------

    fn terrain(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        const ROWS: i32 = 44;
        const COLS: i32 = 34;
        const ROW_GAP: f32 = 0.8;
        const COL_GAP: f32 = 0.95;
        const EYE: f32 = 1.5;
        let cfg = f.cfg;
        let bass = self.average(0, 4);
        let treble = self.average(22, 32);
        let kick = self.kick;
        self.travel = (self.travel + self.dt * cfg.terrain_speed * (2.2 + 2.5 * bass + 3.0 * kick))
            .rem_euclid(80_000.0);
        let (w, h) = (f.width, f.height);
        let cx = w * 0.5;
        let horizon = h * 0.52;
        let focal = h * 0.85;
        let custom = palette::custom(cfg);
        let tone = |t: f32, l: f32| match &custom {
            Some(colors) => palette::cycle3(colors, self.hue + t),
            None => hsl_to_rgb(0.86 + t + self.drift(), 1.0, l),
        };

        // Cielo: estrellas fijas que titilan con los agudos.
        for i in 0..150 {
            let (x, y) = (hash(i, 1) * w, hash(i, 2).powf(1.3) * horizon);
            let blink = 0.5 + 0.5 * (f.time * (1.0 + 4.0 * hash(i, 3)) + i as f32).sin();
            let k = 0.12 + 0.35 * hash(i, 4) + 1.6 * treble * blink;
            push_quad(
                out,
                (x, y),
                f.ppp * (0.5 + 0.7 * hash(i, 5)),
                scale_rgb([0.8, 0.85, 1.0], k),
            );
        }

        // Sol: franjas horizontales que se adelgazan hacia abajo.
        if cfg.terrain_sun {
            let r = h * 0.27 * (1.0 + 0.10 * bass + 0.07 * kick);
            let cy = horizon - r * 0.42;
            const STRIPS: usize = 110;
            for i in 0..STRIPS {
                // Por ángulo y no por altura: la punta queda redonda.
                let cut = |k: usize| 0.5 - 0.5 * (k as f32 / STRIPS as f32 * PI).cos();
                let (v0, v1) = (cut(i), cut(i + 1));
                let (y0, y1) = (v0 * 2.0 - 1.0, v1 * 2.0 - 1.0);
                // Cortes cada vez más anchos en la mitad de abajo; bajan solos.
                let phase = ((v0 - f.time * 0.02) * 11.0).rem_euclid(1.0);
                if v0 > 0.38 && phase < 0.12 + (v0 - 0.38) * 1.2 {
                    continue;
                }
                let half = |y: f32| (1.0 - y * y).max(0.0).sqrt() * r;
                let (a, b) = (half(y0), half(y1));
                let color = |v: f32| {
                    let rgb = match &custom {
                        Some(_) => tone(0.15 + 0.35 * v, 0.6),
                        None => hsl_to_rgb(0.13 - 0.24 * v + self.drift() * 0.4, 1.0, 0.5),
                    };
                    scale_rgb(rgb, 0.62 + 0.3 * kick)
                };
                let (c0, c1) = (color(v0), color(v1));
                let (ya, yb) = (cy + y0 * r, cy + y1 * r);
                push_tri(out, (cx - a, ya), (cx + a, ya), (cx + b, yb), c0, c0, c1);
                push_tri(out, (cx - a, ya), (cx + b, yb), (cx - b, yb), c0, c1, c1);
            }
        }

        let first = (self.travel / ROW_GAP).floor() as i32;
        let height = cfg.terrain_height * f.sens();
        // Punto proyectado, su altura y la energía de su banda.
        let point = |row: i32, col: i32| {
            let z = (row as f32 * ROW_GAP - self.travel).max(0.45);
            let x = col as f32 * COL_GAP;
            let side = ((x.abs() - 1.3) / (COLS as f32 * COL_GAP - 1.3)).clamp(0.0, 1.0);
            let e = self.echo_at(side.powf(0.8), z * 0.014);
            let rough = 0.35 + 0.9 * hash(row, col);
            let y = height * (side * 7.0).min(1.0) * rough * (0.25 + 2.9 * e * e + 0.5 * e);
            ((cx + x / z * focal, horizon + (EYE - y) / z * focal), y, e, z)
        };
        let half_w = (cfg.line_width * f.ppp * 0.5).max(0.45);
        let mut back: Vec<_> = (-COLS..=COLS).map(|c| point(first + ROWS, c)).collect();
        for row in (1..ROWS).rev() {
            let front: Vec<_> = (-COLS..=COLS).map(|c| point(first + row, c)).collect();
            let line = |p: &((f32, f32), f32, f32, f32)| {
                let fog = (1.25 - p.3 / (ROWS as f32 * ROW_GAP)).clamp(0.0, 1.0).powi(2);
                let up = (p.1 * 0.35).min(1.0);
                scale_rgb(tone(-0.36 * up, 0.5 + 0.12 * up), fog * (0.35 + 1.1 * p.2 + 0.4 * kick))
            };
            for i in 0..back.len() - 1 {
                let (a, b, c, d) = (&back[i], &back[i + 1], &front[i + 1], &front[i]);
                let off = |p: f32| p < -w || p > 2.0 * w;
                if off(a.0.0) && off(b.0.0) && off(c.0.0) && off(d.0.0) {
                    continue;
                }
                // Relleno casi negro: tapa el sol y las montañas de atrás.
                let fill = |p: &((f32, f32), f32, f32, f32)| {
                    scale_rgb(tone(-0.2, 0.35), 0.015 + 0.05 * (p.1 * 0.4).min(1.0))
                };
                let (ca, cb, cc, cd) = (fill(a), fill(b), fill(c), fill(d));
                push_tri(out, a.0, b.0, c.0, ca, cb, cc);
                push_tri(out, a.0, c.0, d.0, ca, cc, cd);
                let wide = half_w * (5.0 / a.3).clamp(0.7, 2.5);
                push_segment(out, a.0, b.0, line(a), line(b), wide);
                push_segment(out, a.0, d.0, line(a), line(d), wide);
            }
            back = front;
        }
        FeedbackParams::zeroed()
    }

    // ------------------------------------------------------------------
    // Fuegos artificiales: en cada golpe estalla un cohete que ya iba
    // subiendo (o uno nuevo) y sale el siguiente.
    // ------------------------------------------------------------------

    fn launch(&mut self, aspect: f32) {
        let x = (self.random() - 0.5) * aspect * 0.8;
        let rocket = Rocket {
            x,
            y: 0.52,
            vx: (self.random() - 0.5) * 0.12,
            vy: -(0.95 + 0.15 * self.random()),
            age: 0.0,
            hue: self.random(),
        };
        self.rockets.push(rocket);
    }

    fn burst(&mut self, at: (f32, f32), hue: f32, power: f32, f: &Frame<'_>) {
        let count = (f.cfg.fireworks_sparks as f32 * (0.55 + 0.6 * power)) as usize;
        let count = count.min(MAX_SPARKS.saturating_sub(self.sparks.len()));
        let reach = f.cfg.fireworks_size * (0.55 + 0.65 * power);
        let kind = (self.random() * 4.0) as u32;
        let tilt = self.random() * PI;
        let second = hue + 0.12 + 0.4 * self.random();
        for i in 0..count {
            let a = self.random() * TAU;
            // Dirección uniforme en la esfera, proyectada a la pantalla.
            let up = 2.0 * self.random() - 1.0;
            let flat = (1.0 - up * up).sqrt();
            let (mut dx, mut dy) = (a.cos() * flat, a.sin() * flat);
            let mut speed = reach * (0.82 + 0.18 * self.random());
            let mut decay = 0.55 + 0.25 * self.random();
            let mut tone = hue;
            match kind {
                // Anillo inclinado con corazón de otro color.
                1 if i % 3 != 0 => {
                    let (x, y) = (a.cos(), a.sin() * 0.35);
                    (dx, dy) = (x * tilt.cos() - y * tilt.sin(), x * tilt.sin() + y * tilt.cos());
                }
                1 => {
                    speed *= 0.4;
                    tone = second;
                }
                // Sauce: cae largo y dorado.
                2 => {
                    decay = 0.32 + 0.12 * self.random();
                    tone = 0.11;
                    speed *= 0.85;
                }
                // Dos capas.
                3 if i % 2 == 0 => {
                    speed *= 0.55;
                    tone = second;
                }
                _ => {}
            }
            let crackle = self.random() < 0.3;
            let hue = tone + 0.03 * (self.random() - 0.5);
            self.sparks.push(Spark {
                x: at.0,
                y: at.1,
                vx: dx * speed,
                vy: dy * speed,
                life: 1.0,
                decay,
                hue,
                crackle,
            });
        }
    }

    fn fireworks(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let dt = self.dt;
        let aspect = f.width / f.height;
        let gravity = 0.42 * cfg.fireworks_gravity;
        self.since_launch += dt;

        if f.analysis.beat {
            let power = f.analysis.beat_strength.clamp(0.0, 1.0);
            // El más alto que ya vaya arriba; si no hay, uno sale de la nada.
            let ready = (0..self.rockets.len())
                .filter(|&i| self.rockets[i].y < 0.05)
                .min_by(|&a, &b| self.rockets[a].y.total_cmp(&self.rockets[b].y));
            let (at, hue) = match ready {
                Some(i) => {
                    let r = self.rockets.swap_remove(i);
                    ((r.x, r.y), r.hue)
                }
                None => {
                    let x = (self.random() - 0.5) * aspect * 0.75;
                    ((x, -0.32 + 0.3 * self.random()), self.random())
                }
            };
            self.burst(at, hue, power, f);
            self.launch(aspect);
            self.since_launch = 0.0;
        } else if self.since_launch > 1.4 && f.analysis.level > 0.05 {
            // Música sin golpes marcados: el cielo no se queda vacío.
            self.launch(aspect);
            self.since_launch = 0.0;
        }

        let mut spent = Vec::new();
        self.rockets.retain_mut(|r| {
            r.age += dt;
            r.vy += 0.75 * dt;
            r.x += r.vx * dt;
            r.y += r.vy * dt;
            let done = r.vy > -0.08;
            if done {
                spent.push((r.x, r.y, r.hue));
            }
            !done
        });
        for (x, y, hue) in spent {
            self.burst((x, y), hue, 0.25 + 0.4 * f.analysis.level.clamp(0.0, 1.0), f);
        }

        let drag = (-1.9 * dt).exp();
        self.sparks.retain_mut(|s| {
            s.life -= s.decay * dt;
            s.vx *= drag;
            s.vy = s.vy * drag + gravity * dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.life > 0.0 && s.y < 0.6
        });

        let custom = palette::custom(cfg);
        let paint = |hue: f32, light: f32| match &custom {
            Some(colors) => palette::cycle3(colors, hue),
            None => hsl_to_rgb(hue + self.hue, 1.0, light),
        };
        let (cx, cy) = f.center();
        let h = f.height;
        let to_px = |x: f32, y: f32| (cx + x * h, cy + y * h);
        let size = (f.ppp * 0.55 * cfg.particles_size).max(0.5) * (h / f.ppp / 900.0).max(0.6);
        for r in &self.rockets {
            let c = scale_rgb([1.0, 0.75, 0.45], 1.6);
            let tail = to_px(r.x - r.vx * 0.03, r.y - r.vy * 0.03);
            push_segment(
                out,
                tail,
                to_px(r.x, r.y),
                scale_rgb([1.0, 0.5, 0.2], 0.3),
                c,
                size * 1.3,
            );
        }
        let shimmer = f.time * 40.0;
        for (i, s) in self.sparks.iter().enumerate() {
            // Nace casi blanca, toma su color y se apaga.
            let hot = ((s.life - 0.82) * 5.0).clamp(0.0, 1.0);
            let mut k = 4.6 * s.life.powf(1.1) + 2.0 * hot;
            if s.crackle && s.life < 0.45 {
                k *= if (shimmer + i as f32 * 1.7).sin() > 0.3 { 2.2 } else { 0.15 };
            }
            let rgb = paint(s.hue, 0.62 + 0.25 * hot);
            let c = scale_rgb(rgb, k);
            let p = to_px(s.x, s.y);
            let speed = (s.vx * s.vx + s.vy * s.vy).sqrt();
            if speed * dt * h > size {
                let q = to_px(s.x - s.vx * dt, s.y - s.vy * dt);
                push_segment(out, q, p, c, c, size);
            } else {
                push_quad(out, p, size, c);
            }
        }

        self.trail(remap_trail(cfg.fx_trail, 0.86, 0.975), 4.5)
    }

    // ------------------------------------------------------------------
    // Cimática: arena sobre una placa que vibra (figuras de Chladni). Los
    // granos huyen de donde la placa se mueve y se juntan en las líneas
    // quietas. La figura sale de las notas según `cymatics_mode`.
    // ------------------------------------------------------------------

    /// Cambia la figura y deja la anterior para la transición.
    fn set_figure(&mut self, next: Figure) {
        self.figure_from = self.figure;
        self.figure = next;
        self.figure_mix = 0.0;
        self.figure_age = 0.0;
    }

    /// Una de las 14 clásicas según la banda que domina, sin contar el
    /// bombo, que siempre ganaría.
    fn classic_figure(&mut self) -> Figure {
        let mut top = 0;
        if let Some(row) = self.echo.front() {
            for (i, v) in row.iter().enumerate().skip(4) {
                if *v > row[top.max(4)] {
                    top = i;
                }
            }
        }
        self.figure_count += 1;
        // La misma nota repetida alterna entre figuras vecinas.
        let base = top.saturating_sub(4) * (FIGURES.len() - 1) / (ECHO_BANDS - 5);
        classic(FIGURES[(base + (self.figure_count * 3) % 5) % FIGURES.len()])
    }

    /// Dos o tres ondas al azar: notas agudas dan figuras más finas.
    fn random_figure(&mut self) -> Figure {
        let pitch = self.centroid(4, ECHO_BANDS);
        let finest = 3.0 + 4.5 * pitch + 1.5 * self.random();
        let count = if self.random() < 0.4 { 3 } else { 2 };
        let mut figure = Figure::default();
        for wave in figure.iter_mut().take(count) {
            let m = 2.0 + (self.random() * (finest - 1.0)).floor();
            let n = 1.0 + (self.random() * (m - 1.0)).floor();
            let sign = if self.random() < 0.5 { -1.0 } else { 1.0 };
            *wave = Wave { n, m, sign, amp: 0.4 + 0.6 * self.random() };
        }
        self.figure_base = figure.map(|w| w.amp);
        normalize(&mut figure);
        figure
    }

    /// Dónde cae el peso de las bandas `from..to`: 0 en la más grave, 1 en la
    /// más aguda. Sin sonido, a la mitad.
    fn centroid(&self, from: usize, to: usize) -> f32 {
        let Some(row) = self.echo.front() else { return 0.5 };
        let (mut sum, mut total) = (0.0, 0.0);
        for (i, v) in row[from..to].iter().enumerate() {
            sum += i as f32 * v * v;
            total += v * v;
        }
        if total > 1e-4 { sum / total / (to - from - 1) as f32 } else { 0.5 }
    }

    /// Avanza la figura del cuadro según el modo.
    fn update_figure(&mut self, mode: u32, beat: bool, level: f32) {
        self.figure_age += self.dt;
        let blend = if mode == 1 { 3.5 } else { 2.5 };
        self.figure_mix = (self.figure_mix + self.dt * blend).min(1.0);
        let switched = self.figure_mode != mode;
        self.figure_mode = mode;
        match mode {
            1 => {
                // Música sin golpes marcados: la figura cambia de todos modos.
                let quiet = self.figure_age > 4.0 && level > 0.05;
                if switched || quiet || (beat && self.figure_age > 0.45) {
                    let next = self.random_figure();
                    self.set_figure(next);
                }
                // Cada onda pesa según su banda: la figura se deforma con la
                // música sin esperar al golpe.
                let follow = 1.0 - (-self.dt * 5.0).exp();
                let mut goal = self.figure;
                for (wave, base) in goal.iter_mut().zip(self.figure_base) {
                    let band = self.echo_soft((wave.n + wave.m) / 14.0, 0.0);
                    wave.amp = base * (0.25 + 1.6 * band);
                }
                normalize(&mut goal);
                for (wave, goal) in self.figure.iter_mut().zip(goal) {
                    wave.amp += (goal.amp - wave.amp) * follow;
                }
            }
            2 => {
                let mut next = Figure::default();
                let follow = 1.0 - (-self.dt * 1.8).exp();
                for (g, (from, to)) in [(2, 11), (11, 20), (20, 32)].into_iter().enumerate() {
                    self.glide[g] += (self.centroid(from, to) - self.glide[g]) * follow;
                    self.glide_phase[g] = (self.glide_phase[g]
                        + self.dt * (0.10 + 0.55 * level) * (1.0 + 0.23 * g as f32))
                        .rem_euclid(TAU * 100.0);
                    let (k, phase, note) = (g as f32, self.glide_phase[g], self.glide[g]);
                    let old = self.figure[g].amp;
                    next[g] = Wave {
                        n: 1.0 + 0.9 * k + 1.3 * note + 0.45 * phase.sin(),
                        m: 2.6 + 1.3 * k + 1.7 * note + 0.6 * (phase * 0.73 + k).cos(),
                        sign: (phase * 0.41 + 1.7 * k).sin(),
                        amp: old + (0.15 + self.average(from, to) - old) * follow * 1.5,
                    };
                }
                normalize(&mut next);
                if switched {
                    self.set_figure(next);
                }
                self.figure = next;
            }
            _ => {
                if switched || (beat && self.figure_age > 1.6) {
                    let next = self.classic_figure();
                    if next != self.figure {
                        self.set_figure(next);
                    }
                }
            }
        }
    }

    /// Calcula la placa en una rejilla que cubre la pantalla y devuelve sus
    /// columnas. Así el costo por grano no crece con las ondas de la figura.
    fn shape_plate(&mut self, aspect: f32, detail: f32) -> usize {
        let cols = ((PLATE_ROWS as f32 * aspect) as usize).clamp(16, 480);
        self.plate.clear();
        self.plate.resize(cols * PLATE_ROWS, [0.0; 3]);
        let mix = self.figure_mix * self.figure_mix * (3.0 - 2.0 * self.figure_mix);
        let old = self.figure_from.iter().map(|w| (w, 1.0 - mix));
        let new = self.figure.iter().map(|w| (w, mix));
        for (wave, share) in old.chain(new) {
            let amp = wave.amp * share;
            if amp < 1e-4 {
                continue;
            }
            let (n, m, s) = (wave.n * detail, wave.m * detail, wave.sign);
            let at = |i: usize, len: usize, size: f32| (i as f32 / (len - 1) as f32 - 0.5) * size;
            let across: Vec<_> = (0..cols)
                .map(|i| at(i, cols, aspect))
                .map(|x| ((n * x).sin_cos(), (m * x).sin_cos()))
                .collect();
            for (j, row) in self.plate.chunks_exact_mut(cols).enumerate() {
                let y = at(j, PLATE_ROWS, 1.0);
                let ((sny, cny), (smy, cmy)) = ((n * y).sin_cos(), (m * y).sin_cos());
                for (cell, ((snx, cnx), (smx, cmx))) in row.iter_mut().zip(&across) {
                    cell[0] += amp * (cnx * cmy + s * cmx * cny);
                    cell[1] -= amp * (n * snx * cmy + s * m * smx * cny);
                    cell[2] -= amp * (m * cnx * smy + s * n * cmx * sny);
                }
            }
        }
        cols
    }

    fn cymatics(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let dt = self.dt;
        let aspect = f.width / f.height;
        let half = (aspect * 0.5, 0.5_f32);

        let count = cfg.cymatics_grains as usize;
        while self.grains.len() < count {
            let (x, y) = ((self.random() - 0.5) * aspect, self.random() - 0.5);
            let rest = (self.random() + self.random() - 1.0) * (0.3 + 0.7 * self.random()) * 0.42;
            self.grains.push(Grain { x, y, speed: 0.0, rest });
        }
        self.grains.truncate(count);

        let level = f.analysis.level.clamp(0.0, 1.0);
        self.update_figure(cfg.cymatics_mode, f.analysis.beat, level);
        let cols = self.shape_plate(aspect, PI * cfg.cymatics_detail);
        let shake = cfg.cymatics_shake * f.sens() * (0.10 + 0.5 * level + 1.7 * self.kick);
        // Al azar cambia más seguido: la arena se acomoda más rápido para que
        // la figura alcance a leerse.
        // Y parte de los granos cae de nuevo: si no, se amontonan en las líneas
        // viejas y las nuevas salen a medias.
        let fresh = if cfg.cymatics_mode == 1 { 0.05 * (1.0 - self.figure_mix) } else { 0.0 };
        let hurry = if cfg.cymatics_mode == 1 { 2.2 } else { 1.0 };
        let settle = 1.0 - (-dt * hurry * (2.0 + 5.0 * level)).exp();
        let mut rng = self.rng;
        let mut random = || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            (rng >> 8) as f32 / (1u32 << 24) as f32
        };

        let custom = palette::custom(cfg);
        let h = f.height;
        let (cx, cy) = f.center();
        let dot = (f.ppp * 0.62 * cfg.particles_size).max(0.5) * (h / f.ppp / 900.0).max(0.6);
        let warm = 0.10 + self.drift();
        for g in &mut self.grains {
            // Desplazamiento de la placa y su pendiente bajo el grano.
            let [v, gx, gy] = sample(&self.plate, cols, PLATE_ROWS, g.x / aspect + 0.5, g.y + 0.5);
            // Paso de Newton hacia la línea quieta, con tope.
            let slope = gx * gx + gy * gy + 6.0;
            let off = v - g.rest;
            let (mut dx, mut dy) = (-off * gx / slope * settle, -off * gy / slope * settle);
            // Donde la placa vibra, el grano salta al azar.
            let jump = shake * v.abs() * dt * 0.9;
            dx += (random() - 0.5) * jump;
            dy += (random() - 0.5) * jump;
            g.x += dx;
            g.y += dy;
            if g.x.abs() > half.0 || g.y.abs() > half.1 || random() < 0.0015 + fresh {
                g.x = (random() - 0.5) * aspect;
                g.y = random() - 0.5;
            }
            let speed = ((dx * dx + dy * dy).sqrt() / dt * 3.5).min(1.0);
            g.speed += (speed - g.speed) * 0.25;

            let calm = (1.0 - v.abs() * 2.2).max(0.0);
            let far = (g.x * g.x + g.y * g.y).sqrt();
            let rgb = match &custom {
                Some(colors) => palette::cycle3(colors, self.hue + 0.45 * far + 0.3 * g.speed),
                // Arena dorada que se enfría a violeta cuando salta.
                None => {
                    let hue = warm - 0.38 * g.speed - 0.13 * far - 0.25 * g.rest.abs();
                    hsl_to_rgb(hue, 0.95, 0.62)
                }
            };
            let k = 0.45 + 1.1 * calm + 1.4 * g.speed + 0.9 * self.kick * calm;
            push_quad(out, (cx + g.x * h, cy + g.y * h), dot, scale_rgb(rgb, k));
        }
        self.rng = rng;

        self.trail(remap_trail(cfg.fx_trail, 0.4, 0.93), 1.9)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AnalysisFrame;
    use crate::visual::VisualCfg;

    /// Corre `mode` con un golpe cada medio segundo y junta la figura de cada
    /// cuadro.
    fn figures(mode: u32) -> Vec<Figure> {
        let mut stage = StageState::new();
        stage.dt = 1.0 / 60.0;
        (0..1200)
            .map(|i| {
                let mut row = [0.1; ECHO_BANDS];
                row[4 + (i / 45) % 26] = 0.9;
                stage.echo.push_front(row);
                stage.echo.truncate(ECHO_LEN);
                stage.update_figure(mode, i % 30 == 0, 0.6);
                stage.figure
            })
            .collect()
    }

    fn modes(figure: &Figure) -> [(f32, f32, f32); 3] {
        figure.map(|w| (w.n, w.m, w.sign))
    }

    #[test]
    fn cymatics_classic_uses_the_fixed_figures() {
        let known = FIGURES.map(classic);
        assert!(figures(0).iter().all(|f| known.contains(f)));
    }

    /// Golpes seguidos no repiten figura y casi todas son distintas.
    #[test]
    fn cymatics_random_changes_on_every_beat() {
        let all = figures(1);
        let beats: Vec<_> = all.chunks(30).map(|c| modes(&c[29])).collect();
        assert!(beats.windows(2).all(|w| w[0] != w[1]));
        let mut unique = beats.clone();
        unique.sort_by(|a, b| a.partial_cmp(b).unwrap());
        unique.dedup();
        assert!(unique.len() * 10 >= beats.len() * 9, "{} de {}", unique.len(), beats.len());
    }

    /// El modo continuo se mueve siempre, sin saltos ni valores inválidos.
    #[test]
    fn cymatics_continuous_glides() {
        let all = figures(2);
        for pair in all.windows(2) {
            assert_ne!(pair[0], pair[1]);
            for (a, b) in pair[0].iter().zip(&pair[1]) {
                assert!(b.n.is_finite() && b.m.is_finite() && b.amp.is_finite());
                assert!((a.n - b.n).abs() < 0.1 && (a.m - b.m).abs() < 0.1, "{a:?} {b:?}");
            }
        }
        // Los pesos de cada figura suman 1.
        for figure in all {
            assert!((figure.iter().map(|w| w.amp).sum::<f32>() - 1.0).abs() < 1e-3);
        }
    }

    /// Con audio al máximo, cuadros largos y los ajustes en sus dos extremos
    /// nada se va a infinito y todo cabe en el presupuesto de vértices.
    #[test]
    fn engines_stay_finite_and_in_budget() {
        let base = |preset, most: bool| {
            let count = if most { u32::MAX } else { 0 };
            let size = if most { 99.0 } else { -99.0 };
            let mut cfg = VisualCfg {
                sensitivity: if most { 20.0 } else { 1.5 },
                particles_size: size,
                spectrum_bars: count,
                spectrum_height: size,
                spectrum_gap: size,
                spectrum_mirror: most,
                spectrum_spin: size,
                leds_rows: count,
                flames_rise: size,
                flames_sway: size,
                flames_sparks: size,
                honeycomb_rings: count,
                honeycomb_tilt: size,
                honeycomb_spin: size,
                honeycomb_wave: size,
                spirograph_petals: count,
                spirograph_ratio: size,
                spirograph_offset: size,
                spirograph_speed: size,
                bolts_branches: count,
                bolts_jag: size,
                bolts_life: size,
                bolts_sparks: size,
                pipes_count: count,
                pipes_speed: size,
                pipes_size: size,
                pipes_fill: size,
                pipes_spin: size,
                staytrue_size: size,
                staytrue_flap: size,
                staytrue_waves: size,
                staytrue_speed: size,
                image_points: count,
                image_size: size,
                image_scatter: size,
                ..VisualCfg::defaults_for(preset)
            };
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
        let mut cases = Vec::new();
        for most in [false, true] {
            for preset in [VisualPreset::Leds, VisualPreset::Flames, VisualPreset::Honeycomb] {
                cases.push(base(preset, most));
            }
            for shape in 0..4 {
                for layout in 0..3 {
                    cases.push(VisualCfg {
                        spectrum_shape: shape,
                        spectrum_layout: layout,
                        ..base(VisualPreset::Spectrum, most)
                    });
                }
            }
            for option in 0..3 {
                let spirograph = base(VisualPreset::Spirograph, most);
                cases.push(VisualCfg { spirograph_figure: option.min(1), ..spirograph });
                cases.push(VisualCfg { bolts_origin: option, ..base(VisualPreset::Bolts, most) });
                cases.push(VisualCfg { pipes_joints: option, ..base(VisualPreset::Pipes, most) });
                let staytrue = base(VisualPreset::StayTrue, most);
                cases.push(VisualCfg { staytrue_style: option + 2, ..staytrue.clone() });
                cases.push(VisualCfg { staytrue_style: option, ..staytrue });
                cases.push(VisualCfg { image_effect: option, ..base(VisualPreset::Image, most) });
            }
        }
        for cfg in cases {
            let preset = cfg.preset;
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
                assert!(out.len() <= MAX_VERTICES, "{preset:?} cuadro {i}: {}", out.len());
                assert!(
                    out.iter().all(|v| v.position.iter().chain(&v.color).all(|n| n.is_finite())),
                    "{preset:?} cuadro {i}"
                );
            }
            assert!(!out.is_empty(), "{preset:?} no dibuja");
        }
    }
}
