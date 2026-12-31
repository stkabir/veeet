//! Las tres esferas, hechas de partículas libres: cada una tiene posición y
//! velocidad propias, y son las fuerzas las que arman la esfera.
//!
//! - Burbuja: corren por la superficie siguiendo corrientes, como en Seda.
//! - Pulso: cada golpe las avienta desde el centro y se vuelven a juntar.
//! - Gravedad: cada golpe abre un pozo que las arranca y las hace orbitar.

use super::swarm::length;
use super::*;

pub(super) type Vec3 = [f32; 3];

/// Ondas que forman las corrientes de la superficie.
const CURRENTS: usize = 6;
/// Lo más lejos del centro que llega una partícula (radio de la esfera = 1).
const LIMIT: f32 = 2.2;
const SHORE: f32 = 1.35;
const MAX_SPEED: f32 = 9.0;
const MAX_RIPPLES: usize = 3;
const TURNS: usize = 4;

struct Mote {
    at: Vec3,
    speed: Vec3,
    /// Lugar de la superficie que le toca (Pulso y Gravedad).
    home: Vec3,
    age: f32,
    span: f32,
    seed: f32,
    /// Burbuja: velocidad que pide la corriente, su valor y la energía de las
    /// zonas. Cambian lento, así que se refrescan por turnos.
    want: Vec3,
    value: f32,
    energy: f32,
    /// Tono, brillo y blancura con que se dibuja este cuadro.
    tone: f32,
    glow: f32,
    hot: f32,
}

/// Región de la esfera que levanta una banda del espectro.
pub(super) struct Zone {
    pub(super) dir: Vec3,
    /// Lugar 0..1 en el espectro.
    pub(super) band: f32,
    pub(super) energy: f32,
}

/// Ola que recorre la superficie desde donde cayó el golpe.
struct Ripple {
    dir: Vec3,
    age: f32,
    force: f32,
}

/// Pozo de gravedad que flota fuera de la esfera.
struct Well {
    dir: Vec3,
    age: f32,
    force: f32,
    /// Sentido en que orbitan las partículas.
    spin: f32,
}

pub(super) struct Current {
    wave: Vec3,
    phase: f32,
    amp: f32,
}

pub(super) struct Orbs {
    motes: Vec<Mote>,
    pub(super) zones: Vec<Zone>,
    zones_key: (u32, u32),
    phases: [f32; CURRENTS],
    ripples: Vec<Ripple>,
    wells: Vec<Well>,
    pub(super) turn: f32,
    frame: usize,
    pub(super) since_beat: f32,
    /// Tono de Gravedad: salta en cada golpe y `tone` lo alcanza.
    tone: f32,
    tone_to: f32,
}

impl Orbs {
    pub(super) fn new() -> Self {
        Self {
            motes: Vec::new(),
            zones: Vec::new(),
            zones_key: (0, 0),
            phases: std::array::from_fn(|i| i as f32 * 1.7),
            ripples: Vec::new(),
            wells: Vec::new(),
            turn: 0.0,
            frame: 0,
            since_beat: 1.0,
            tone: 0.0,
            tone_to: 0.0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.motes.clear();
        self.ripples.clear();
        self.wells.clear();
        self.since_beat = 1.0;
    }
}

pub(super) fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `a + b·k`.
pub(super) fn add(a: Vec3, b: Vec3, k: f32) -> Vec3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

pub(super) fn scale(a: Vec3, k: f32) -> Vec3 {
    a.map(|v| v * k)
}

pub(super) fn unit(a: Vec3) -> Vec3 {
    scale(a, 1.0 / length(a).max(1e-4))
}

pub(super) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Crece como `x` y se frena al acercarse a `top`: nada sale de la pantalla.
pub(super) fn soft(x: f32, top: f32) -> f32 {
    top * (1.0 - (-x.max(0.0) / top).exp())
}

/// Valor de las corrientes en un punto y hacia dónde crece.
pub(super) fn flow(currents: &[Current; CURRENTS], p: Vec3) -> (f32, Vec3) {
    let (mut value, mut slope) = (0.0, [0.0; 3]);
    for c in currents {
        let (sin, cos) = (dot(c.wave, p) + c.phase).sin_cos();
        value += c.amp * sin;
        slope = add(slope, c.wave, c.amp * cos);
    }
    (value, slope)
}

impl Mote {
    /// Avanza un cuadro sin escaparse.
    fn step(&mut self, dt: f32) {
        let speed = length(self.speed);
        if speed > MAX_SPEED {
            self.speed = scale(self.speed, MAX_SPEED / speed);
        }
        self.at = add(self.at, self.speed, dt);
        let far = length(self.at);
        if far > SHORE {
            // Se frena en la orilla en vez de amontonarse contra un borde.
            self.speed = scale(self.speed, (-dt * 14.0 * (far - SHORE)).exp());
        }
        if far > LIMIT {
            self.at = scale(self.at, LIMIT / far);
        }
    }
}

/// Velocidad que falta para salir a `want` desde donde ya está: dos golpes
/// seguidos no se suman, y lo que ya va lejos casi no recibe empujón.
fn shove(want: f32, rise: f32, far: f32) -> f32 {
    (want * (1.0 - (far - 0.9) / 0.8).clamp(0.05, 1.0) - rise).max(0.0)
}

/// El lugar de cada partícula se desliza despacio con la corriente: nada queda
/// en rejilla. Es tan lento que basta mover una de cada `TURNS` por cuadro.
fn wander(motes: &mut [Mote], currents: &[Current; CURRENTS], turn: usize, pace: f32) {
    for m in motes.iter_mut().skip(turn % TURNS).step_by(TURNS) {
        let (_, slope) = flow(currents, m.home);
        m.home = unit(add(m.home, cross(m.home, slope), pace * TURNS as f32));
    }
}

impl StageState {
    /// Dirección al azar, pareja en toda la esfera.
    pub(super) fn random_dir(&mut self) -> Vec3 {
        let z = self.random() * 2.0 - 1.0;
        let (sin, cos) = (self.random() * TAU).sin_cos();
        let r = (1.0 - z * z).sqrt();
        [r * cos, r * sin, z]
    }

    /// Dirección que en pantalla queda entre `z.0` (0 = la orilla) y `z.1`
    /// (1 = de frente), ya en el espacio de la esfera.
    pub(super) fn facing_dir(&mut self, z: (f32, f32)) -> Vec3 {
        let z = z.0 + (z.1 - z.0) * self.random();
        let (sin, cos) = (self.random() * TAU).sin_cos();
        let r = (1.0 - z * z).sqrt();
        self.orb_view(0.0, (0.0, 0.0)).unturn([r * cos, r * sin, z])
    }

    pub(super) fn orb_view(&self, scale: f32, center: (f32, f32)) -> View {
        let turn = self.orbs.turn;
        let (sin_y, cos_y) = turn.sin_cos();
        let (sin_x, cos_x) = (0.35 + 0.30 * (turn * 0.43).sin()).sin_cos();
        View { sin_y, cos_y, sin_x, cos_x, scale, center }
    }

    /// Las partículas, tantas como pide la densidad.
    fn take_motes(&mut self, density: f32) -> Vec<Mote> {
        let count = (5000.0 + 5500.0 * density) as usize;
        self.orbs.frame = self.orbs.frame.wrapping_add(1);
        let mut motes = std::mem::take(&mut self.orbs.motes);
        motes.truncate(count);
        while motes.len() < count {
            let home = self.random_dir();
            let span = 3.0 + 5.0 * self.random();
            motes.push(Mote {
                at: home,
                speed: [0.0; 3],
                home,
                age: self.random() * span,
                span,
                seed: self.random(),
                want: [0.0; 3],
                value: 0.0,
                energy: 0.0,
                tone: 0.0,
                glow: 0.0,
                hot: 0.0,
            });
        }
        motes
    }

    /// Fuerza del golpe de este cuadro, si lo hay. Los que llegan antes de
    /// `gap` segundos cuentan como uno solo.
    pub(super) fn spaced_beat(&mut self, f: &Frame<'_>, gap: f32) -> Option<f32> {
        self.orbs.since_beat += self.dt;
        if !f.analysis.beat || self.orbs.since_beat < gap {
            return None;
        }
        self.orbs.since_beat = 0.0;
        Some(0.45 + 0.75 * f.analysis.beat_strength.clamp(0.0, 1.0))
    }

    /// Zonas repartidas en espiral y corridas al azar, con las bandas
    /// barajadas. Se rearman al cambiar cuántas son o con «barajar».
    pub(super) fn update_zones(&mut self, count: u32, shuffle: u32) {
        let count = count.max(4);
        if self.orbs.zones_key != (count, shuffle) {
            self.orbs.zones_key = (count, shuffle);
            let n = count as usize;
            let mut order: Vec<usize> = (0..n).collect();
            for i in (1..n).rev() {
                let j = ((self.random() * (i + 1) as f32) as usize).min(i);
                order.swap(i, j);
            }
            let golden = PI * (3.0 - 5.0_f32.sqrt());
            self.orbs.zones.clear();
            for (i, band) in order.into_iter().enumerate() {
                let z = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
                let r = (1.0 - z * z).sqrt();
                let (sin, cos) = (golden * i as f32).sin_cos();
                let shift = self.random_dir();
                let dir = unit(add([r * cos, r * sin, z], shift, 0.25));
                let band = band as f32 / (n - 1) as f32;
                self.orbs.zones.push(Zone { dir, band, energy: 0.0 });
            }
        }
        for i in 0..self.orbs.zones.len() {
            self.orbs.zones[i].energy = self.echo_soft(self.orbs.zones[i].band, 0.0);
        }
    }

    /// Corrientes que doblan las notas: cada una sigue su parte del espectro.
    pub(super) fn orb_currents(&mut self, sens: f32) -> [Current; CURRENTS] {
        std::array::from_fn(|i| {
            let k = i as f32;
            let e = self.echo_soft((k + 0.3) / CURRENTS as f32, 0.0);
            self.orbs.phases[i] += self.dt * (0.10 + 0.05 * k) * (0.6 + 2.2 * e);
            let phase = self.orbs.phases[i];
            let (sin, cos) = (k * 2.4 + 0.4 * (phase * 0.37).sin()).sin_cos();
            let z = (k * 1.9 + phase * 0.23).sin() * 0.8;
            let r = (1.0 - z * z).sqrt();
            Current {
                wave: scale([r * cos, r * sin, z], 1.7 + 0.8 * k),
                phase: phase * 2.0,
                amp: (0.55 + 1.5 * sens * e) / (1.0 + 0.75 * k),
            }
        })
    }

    /// Dibuja las partículas como trazos cortos en su dirección: primero la
    /// mitad de atrás, para que la de enfrente la tape.
    fn draw_motes(&self, out: &mut Vec<Vertex>, f: &Frame<'_>, motes: &[Mote], radius: f32) {
        let view = self.orb_view(f.min_dim() * radius, f.center());
        let custom = palette::custom(f.cfg);
        let size = (f.min_dim() / f.ppp / 900.0).max(0.6);
        let dot = (f.ppp * 0.7 * f.cfg.particles_size).max(0.45) * size;
        let mut draw = |m: &Mote, (at, z, near): Spot| {
            let (from, _, _) = view.project(add(m.at, m.speed, -self.dt));
            let rgb = palette::paint(&custom, m.tone).map(|c| c + (1.0 - c) * m.hot);
            let depth = (0.62 + 0.55 * z).clamp(0.14, 1.4);
            let color = scale_rgb(rgb, (m.glow * depth * (0.6 + 0.8 * m.seed)).min(2.6));
            let half = dot * near * (0.65 + 0.5 * m.seed);
            if (at.0 - from.0).abs() + (at.1 - from.1).abs() > half * 0.5 {
                push_segment(out, from, at, color, color, half);
            } else {
                push_quad(out, at, half, color);
            }
        };
        let mut front = Vec::with_capacity(motes.len());
        for m in motes {
            let spot = view.project(m.at);
            if spot.1 > 0.0 {
                front.push((m, spot));
            } else {
                draw(m, spot);
            }
        }
        for (m, spot) in front {
            draw(m, spot);
        }
    }

    // ------------------------------------------------------------------
    // Esfera burbuja: hilos de luz que corren por una burbuja. Las corrientes
    // los juntan en hebras, cada zona se hincha con su banda y el golpe
    // revienta un punto: salpica y manda una ola por toda la superficie.
    // ------------------------------------------------------------------

    pub(super) fn bubble(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let dt = self.dt;
        let sens = f.sens();
        let level = f.analysis.level.clamp(0.0, 1.0);
        let bass = self.average(0, 4);
        self.update_zones(cfg.sphere_rings, cfg.sphere_shuffle);
        let currents = self.orb_currents(sens);
        let mut motes = self.take_motes(cfg.sphere_density);
        self.orbs.turn += dt * cfg.sphere_speed * (0.6 + 0.6 * level);

        for r in &mut self.orbs.ripples {
            r.age += dt;
        }
        self.orbs.ripples.retain(|r| r.age < 1.4);
        let burst = self.spaced_beat(f, 0.2).map(|force| {
            let dir = self.facing_dir((0.1, 0.9));
            if self.orbs.ripples.len() == MAX_RIPPLES {
                self.orbs.ripples.remove(0);
            }
            self.orbs.ripples.push(Ripple { dir, age: 0.0, force });
            (dir, force)
        });

        let lift = cfg.sphere_bulge * sens;
        // Cada zona alcanza a sus vecinas: la superficie no tiene costuras.
        let edge = (3.2 / (self.orbs.zones.len() as f32).sqrt()).min(1.5).cos();
        let pace = 0.085 * (0.55 + 1.1 * level + 0.8 * self.kick);
        let steer = 1.0 - (-dt * 3.4).exp();
        let settle = (-dt * 6.5).exp();
        for (i, m) in motes.iter_mut().enumerate() {
            m.age += dt;
            if m.age > m.span {
                m.home = self.random_dir();
                m.at = m.home;
                m.speed = [0.0; 3];
                m.age = 0.0;
                m.span = 3.0 + 5.0 * self.random();
            }
            let r = length(m.at).max(1e-3);
            let n = scale(m.at, 1.0 / r);

            if m.age == 0.0 || i % 2 == self.orbs.frame % 2 {
                let (mut energy, mut weight) = (0.0, 0.25);
                for zone in &self.orbs.zones {
                    let w = smooth((dot(n, zone.dir) - edge) / (1.0 - edge));
                    energy += w * zone.energy;
                    weight += w;
                }
                m.energy = energy / weight;
                // A lo largo de la corriente, y hacia la hebra más cercana.
                let (value, slope) = flow(&currents, n);
                let slope = add(slope, n, -dot(slope, n));
                let gather = -(value * 7.0).sin() * 0.11 * (1.0 + level);
                let gather = gather / (dot(slope, slope) + 1.5).sqrt();
                m.want = add(scale(cross(n, slope), pace), slope, gather);
                m.value = value;
            }
            let mut crest = 0.0;
            for ripple in &self.orbs.ripples {
                let angle = dot(n, ripple.dir).clamp(-1.0, 1.0).acos();
                let d = (angle - ripple.age * 2.7) * 5.0;
                if d.abs() < 2.5 {
                    crest += ripple.force * (-d * d).exp() * (1.0 - ripple.age / 1.4);
                }
            }
            let height = soft(lift * (1.5 * m.energy + 0.55 * crest) + 0.06 * bass, 0.65);

            // La superficie jala de regreso; la corriente guía lo demás.
            let mut rise = dot(m.speed, n);
            let mut slide = add(m.speed, n, -rise);
            slide = add(slide, add(m.want, slide, -1.0), steer);
            let shell = 0.94 + height * (0.70 + 0.45 * m.seed);
            rise += (shell - r) * (34.0 + 46.0 * m.seed) * dt;
            rise *= settle;
            if let Some((dir, force)) = burst {
                let away = add(n, dir, -1.0);
                let d = length(away).max(0.05);
                let kick = force * (-d * 3.4).exp() * (0.4 + 1.2 * m.seed);
                slide = add(slide, add(away, n, -dot(away, n)), 2.2 * kick / d);
                rise += shove(2.8 * kick, rise, r);
            }
            m.speed = add(slide, n, rise);
            m.step(dt);

            let fade = (m.age * 2.5).min(1.0) * ((m.span - m.age) * 2.0).clamp(0.0, 1.0);
            let speed = length(m.speed);
            m.hot = ((speed - 0.7) * 0.4).clamp(0.0, 0.6);
            m.tone = self.hue + 0.13 * m.value + 0.30 * height + 0.08 * m.seed;
            m.glow =
                fade * (0.24 + 0.75 * speed.min(1.4) + 0.35 * level + 0.9 * m.energy + 0.7 * crest);
        }
        self.draw_motes(out, f, &motes, 0.32);
        self.orbs.motes = motes;
        FeedbackParams { blur: 0.25, ..self.trail(remap_trail(cfg.fx_trail, 0.88, 0.985), 2.4) }
    }

    // ------------------------------------------------------------------
    // Esfera pulso: un corazón de partículas. Cada golpe las avienta desde el
    // centro y luego la esfera las jala de vuelta; entre golpes, cada zona
    // lanza un chorro con su banda.
    // ------------------------------------------------------------------

    pub(super) fn pulse(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let dt = self.dt;
        let sens = f.sens();
        let level = f.analysis.level.clamp(0.0, 1.0);
        let bass = self.average(0, 4);
        self.update_zones(cfg.sphere_rings, cfg.sphere_shuffle);
        let currents = self.orb_currents(sens);
        let mut motes = self.take_motes(cfg.sphere_density);
        self.orbs.turn += dt * cfg.sphere_speed * (0.6 + 0.6 * level);

        let beat = self.spaced_beat(f, 0.3);
        // Primero vuelan sueltas; luego la esfera las jala cada vez más.
        let age = self.orbs.since_beat;
        let gather = ((age - 0.05) / 0.30).clamp(0.12, 1.0);

        let lift = cfg.sphere_bulge * sens;
        // Cada chorro nace del ancho de su zona y se cierra hasta la punta.
        let zone = 2.0 / (self.orbs.zones.len() as f32).sqrt();
        let tip = cfg.sphere_tip * zone;
        let foot = tip + 1.05 * zone;
        let heart = 0.30 * (1.0 + 0.35 * sens * bass + 0.45 * self.kick);
        // Frente de luz que sale del centro con el golpe.
        let front = 0.2 + age * 3.4;
        let flash = (1.0 - age * 1.8).max(0.0);
        wander(&mut motes, &currents, self.orbs.frame, 0.045 * dt * (0.5 + 1.5 * level));
        for (i, m) in motes.iter_mut().enumerate() {
            let core = i % 4 == 0;
            let (mut jet, mut band) = (0.0_f32, 0.0);
            for zone in &self.orbs.zones {
                let facing = dot(m.home, zone.dir);
                if facing <= 0.0 {
                    continue;
                }
                let angle = (2.0 - 2.0 * facing).max(0.0).sqrt();
                let w = smooth((foot - angle) / (foot - tip)) * zone.energy;
                if w > jet {
                    (jet, band) = (w, zone.band);
                }
            }
            let height = soft(lift * 5.5 * jet * jet, 0.85);
            let shell = if core {
                heart * (0.35 + 0.65 * m.seed)
            } else {
                // Más densa abajo y suelta arriba: chorro, no cáscara.
                0.92 + 0.07 * sens * bass + height * (0.12 + 0.88 * m.seed * m.seed)
            };
            // Medio corazón se queda en su lugar: siempre se ve latir.
            let flies = !core || m.seed > 0.5;
            if let Some(force) = beat.filter(|_| flies) {
                let any = self.random_dir();
                let n = unit(m.at);
                let out_by = if core { 0.6 + 2.8 * m.seed } else { 0.2 + 0.6 * m.seed + 1.4 * jet };
                let rise = dot(m.speed, n);
                m.speed = add(m.speed, n, shove(1.25 * force * out_by, rise, length(m.at)));
                m.speed = add(m.speed, any, force * 0.45 * m.seed);
            }
            let pull = gather * gather * (30.0 + 60.0 * m.seed);
            let drag = (-dt * (1.6 + gather * (6.0 + 5.0 * m.seed))).exp();
            let want = add(scale(m.home, shell), m.at, -1.0);
            m.speed = scale(add(m.speed, want, pull * dt), drag);
            m.step(dt);

            let far = length(m.at);
            let speed = length(m.speed);
            let d = (far - front) * 5.0;
            let shock = flash * (-d * d).exp();
            m.hot = (0.05 * speed + 0.25 * shock).min(0.4);
            m.tone = self.hue
                + if core { 0.55 } else { 0.30 * band }
                + 0.22 * (far - 1.0).max(0.0)
                + 0.06 * m.seed;
            // Un trazo largo reparte la luz de su punto: si no, el golpe quema.
            m.glow = (if core { 1.0 + 0.9 * self.kick } else { 0.70 + 1.9 * jet }
                + 0.35 * level
                + 0.8 * shock)
                / (1.0 + 0.22 * speed);
        }
        self.draw_motes(out, f, &motes, 0.30);
        self.orbs.motes = motes;
        FeedbackParams { blur: 0.3, ..self.trail(remap_trail(cfg.fx_trail, 0.80, 0.965), 1.9) }
    }

    // ------------------------------------------------------------------
    // Gravedad: cada golpe abre un pozo fuera de la esfera. Las partículas de
    // ese lado se desprenden en hebras, lo orbitan y, cuando se apaga, caen
    // de regreso y rebotan. Todas del mismo color, que salta con el golpe.
    // ------------------------------------------------------------------

    pub(super) fn wells(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        const ATTACK: f32 = 0.10;
        const DECAY: f32 = 0.85;
        const LIFE: f32 = 3.5;
        let cfg = f.cfg;
        let dt = self.dt;
        let sens = f.sens();
        let level = f.analysis.level.clamp(0.0, 1.0);
        let bass = self.average(0, 4);
        let currents = self.orb_currents(sens);
        if self.orbs.motes.is_empty() {
            self.orbs.tone = self.hue;
            self.orbs.tone_to = self.hue;
        }
        let mut motes = self.take_motes(cfg.sphere_density);
        self.orbs.turn += dt * cfg.sphere_speed * (0.6 + 0.6 * level);

        for w in &mut self.orbs.wells {
            w.age += dt;
        }
        self.orbs.wells.retain(|w| w.age < LIFE);
        if let Some(force) = self.spaced_beat(f, 0.2) {
            // Hacia la orilla, donde el jalón se ve de perfil.
            let dir = self.facing_dir((-0.15, 0.65));
            let spin = if self.random() < 0.5 { -1.0 } else { 1.0 };
            self.orbs.wells.push(Well { dir, age: 0.0, force, spin });
            // Un paso áureo por la paleta: no repite color seguido.
            self.orbs.tone_to += 0.618;
        }
        let extra = self.orbs.wells.len().saturating_sub(cfg.pull_peaks.max(1) as usize);
        self.orbs.wells.drain(..extra);
        self.orbs.tone += (self.orbs.tone_to - self.orbs.tone) * (1.0 - (-dt * 9.0).exp());
        if self.orbs.tone > 1.0 && self.orbs.tone_to > 1.0 {
            self.orbs.tone -= 1.0;
            self.orbs.tone_to -= 1.0;
        }

        let height = soft(cfg.sphere_bulge * sens * 1.9, 1.0);
        // Punta fina: solo se desprende lo que queda justo debajo del pozo.
        let edge = (0.45 + 0.85 * cfg.sphere_tip).cos();
        let mut lean = [0.0; 3];
        // Centro, dirección, fuerza y giro de cada pozo en este cuadro.
        let wells: Vec<(Vec3, Vec3, f32, f32)> = self
            .orbs
            .wells
            .iter()
            .map(|w| {
                let grow = smooth(w.age / ATTACK);
                let pull = grow * (-w.age / DECAY).exp() * w.force;
                lean = add(lean, w.dir, 0.05 * pull);
                (scale(w.dir, 0.95 + height * grow), w.dir, pull, w.spin)
            })
            .collect();
        let breath = 0.94 + 0.05 * level + 0.10 * sens * bass;
        let drag = (-dt * 2.6).exp();
        wander(&mut motes, &currents, self.orbs.frame, 0.05 * dt * (0.5 + 1.5 * level));
        for m in &mut motes {
            let rest = add(scale(m.home, breath * (0.93 + 0.07 * m.seed)), lean, 1.0);
            let mut force = scale(add(rest, m.at, -1.0), 17.0 + 13.0 * m.seed);
            let mut caught = 0.0_f32;
            for &(center, dir, pull, spin) in &wells {
                let near = smooth((dot(m.home, dir) - edge) / (1.0 - edge));
                let to = add(center, m.at, -1.0);
                let d2 = dot(to, to) + 0.09;
                let g = pull * cfg.pull_slide * (0.35 + 9.0 * near * (0.3 + 0.7 * m.seed));
                let g = g / (d2 * d2.sqrt());
                force = add(force, to, g);
                force = add(force, cross(dir, to), 0.8 * spin * g);
                caught = caught.max(near * pull);
            }
            m.speed = scale(add(m.speed, force, dt), drag);
            m.step(dt);

            let speed = length(m.speed);
            m.hot = (0.05 * speed).min(0.3);
            m.tone = self.orbs.tone + 0.05 * (m.seed - 0.5);
            // Lo atrapado se amontona y ya brilla solo; el cuerpo lleva la luz.
            m.glow = (0.90 + 0.45 * level + 0.35 * speed.min(2.0)) / (1.0 + 1.6 * caught);
        }
        self.draw_motes(out, f, &motes, cfg.pull_radius);
        self.orbs.motes = motes;
        FeedbackParams { blur: 0.3, ..self.trail(remap_trail(cfg.fx_trail, 0.84, 0.97), 2.0) }
    }
}

/// Posición en pantalla, profundidad y aumento por cercanía.
pub(super) type Spot = ((f32, f32), f32, f32);

/// Giro de la esfera y paso a la pantalla. La cámara está en +z.
pub(super) struct View {
    sin_y: f32,
    cos_y: f32,
    sin_x: f32,
    cos_x: f32,
    scale: f32,
    center: (f32, f32),
}

impl View {
    /// Del espacio de la esfera al de la cámara.
    pub(super) fn turn(&self, [x, y, z]: Vec3) -> Vec3 {
        let (x, z) = (x * self.cos_y + z * self.sin_y, z * self.cos_y - x * self.sin_y);
        [x, y * self.cos_x - z * self.sin_x, y * self.sin_x + z * self.cos_x]
    }

    pub(super) fn project(&self, p: Vec3) -> Spot {
        let [x, y, z] = self.turn(p);
        let near = 3.4 / (3.4 - z);
        let k = near * self.scale;
        ((self.center.0 + x * k, self.center.1 + y * k), z, near)
    }

    /// De la cámara al espacio de la esfera: lo contrario del giro.
    fn unturn(&self, [x, y, z]: Vec3) -> Vec3 {
        let (y, z) = (y * self.cos_x + z * self.sin_x, z * self.cos_x - y * self.sin_x);
        [x * self.cos_y - z * self.sin_y, y, z * self.cos_y + x * self.sin_y]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AnalysisFrame;
    use crate::visual::VisualCfg;

    const ORBS: [VisualPreset; 3] =
        [VisualPreset::SphereBubble, VisualPreset::SpherePulse, VisualPreset::Gravity];

    fn frame<'a>(analysis: &'a AnalysisFrame, cfg: &'a VisualCfg, i: usize, dt: f32) -> Frame<'a> {
        let time = i as f32 * dt;
        Frame { analysis, cfg, width: 1920.0, height: 1080.0, time, dt, ppp: 1.0 }
    }

    /// Con audio al máximo, ajustes extremos y cuadros largos nada se va a
    /// infinito ni pasa del presupuesto de vértices.
    #[test]
    fn orbs_stay_finite_and_in_budget() {
        let loud = AnalysisFrame {
            bands: vec![1.0; 64],
            level: 1.0,
            beat: true,
            beat_strength: 1.0,
            ..AnalysisFrame::default()
        };
        for preset in ORBS {
            let mut cfg = VisualCfg::defaults_for(preset);
            cfg.sensitivity = 20.0;
            cfg.sphere_rings = u32::MAX;
            cfg.sphere_density = 99.0;
            cfg.sphere_bulge = 99.0;
            cfg.sphere_tip = 99.0;
            cfg.pull_slide = 99.0;
            cfg.pull_peaks = u32::MAX;
            cfg.clamp();
            let mut stage = StageState::new();
            let mut out = Vec::new();
            for i in 0..60 {
                out.clear();
                stage.build(&mut out, &frame(&loud, &cfg, i, 0.1));
                assert!(!out.is_empty(), "{preset:?} no dibuja");
                assert!(out.len() <= crate::render::wave::MAX_VERTICES, "{preset:?} {}", out.len());
                assert!(
                    out.iter().all(|v| v.position.iter().chain(&v.color).all(|n| n.is_finite())),
                    "{preset:?} cuadro {i}"
                );
            }
        }
    }

    /// Después de un golpe, en silencio, las partículas vuelven a la esfera.
    #[test]
    fn orbs_come_back_after_a_beat() {
        let quiet = AnalysisFrame { bands: vec![0.0; 64], ..AnalysisFrame::default() };
        let hit = AnalysisFrame {
            bands: vec![0.0; 64],
            beat: true,
            beat_strength: 1.0,
            ..AnalysisFrame::default()
        };
        for preset in ORBS {
            let cfg = VisualCfg::defaults_for(preset);
            let mut stage = StageState::new();
            let spread = |stage: &StageState| {
                stage.orbs.motes.iter().map(|m| length(m.at)).fold(0.0_f32, f32::max)
            };
            let mut out = Vec::new();
            let mut widest = 0.0_f32;
            for i in 0..300 {
                out.clear();
                let analysis = if i == 30 { &hit } else { &quiet };
                stage.build(&mut out, &frame(analysis, &cfg, i, 1.0 / 60.0));
                widest = widest.max(spread(&stage));
            }
            let rest = spread(&stage);
            assert!(widest > 1.15, "{preset:?} no reacciona: {widest}");
            assert!(rest < 1.1, "{preset:?} no regresa: {rest}");
        }
    }
}
