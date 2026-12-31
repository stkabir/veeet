//! Galaxia: disco de estrellas en brazos espirales, visto de lado. Cada
//! estrella es una partícula: nace en el núcleo, recorre su brazo hacia la
//! orilla y vuelve a nacer. El golpe estalla en el núcleo y en un punto de los
//! brazos; las estrellas salen volando y regresan girando a su lugar.

use super::orbs::{Vec3, add, dot, scale};
use super::swarm::length;
use super::*;

/// Lo más lejos del centro que llega una estrella (radio del disco = 1).
const LIMIT: f32 = 1.6;

#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// Esfera achatada del centro.
    Core,
    /// Disco parejo entre los brazos.
    Disk,
    Arm,
}

struct Star {
    place: Place,
    at: Vec3,
    speed: Vec3,
    /// Avance 0..1 por el brazo; en los demás, su radio.
    along: f32,
    angle: f32,
    /// Qué tan a un lado del brazo va, -1..1.
    side: f32,
    /// Altura sobre el disco.
    lift: f32,
    /// Al azar 0..1: tamaño, tono y fase del titileo.
    seed: f32,
}

impl Star {
    /// Radio y ángulo que le tocan ahora.
    fn orbit(&self, arms: f32, twist: f32) -> (f32, f32) {
        if self.place != Place::Arm {
            return (self.along, self.angle);
        }
        let r = 0.08 + 0.92 * self.along.powf(0.85);
        // Espiral logarítmica; el brazo se abre hacia la orilla.
        let spread = self.side * (0.55 + 0.35 * r) * 2.4 / arms;
        (r, self.angle + twist * (r + 0.12).ln() + spread)
    }
}

pub(super) struct Galaxy {
    stars: Vec<Star>,
    /// Estrellas y brazos con que se armó.
    key: (u32, u32),
    spin: f32,
}

impl Galaxy {
    pub(super) fn new() -> Self {
        Self { stars: Vec::new(), key: (0, 0), spin: 0.0 }
    }

    pub(super) fn clear(&mut self) {
        self.stars.clear();
    }
}

impl StageState {
    fn build_stars(&mut self, count: u32, arms: u32) -> Vec<Star> {
        let mut stars = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let kind = self.random();
            let side = (self.random() + self.random() + self.random()) / 1.5 - 1.0;
            let (place, along, angle, lift) = if kind < 0.20 {
                // Más densa al centro.
                let mut bell = || (0..4).map(|_| self.random()).sum::<f32>() * 0.5 - 1.0;
                let (x, z) = (bell() * 0.24, bell() * 0.24);
                (Place::Core, x.hypot(z), z.atan2(x), side * 0.13)
            } else if kind < 0.42 {
                (Place::Disk, self.random().sqrt(), self.random() * TAU, side * 0.03)
            } else {
                let arm = (self.random() * arms as f32).floor() / arms as f32 * TAU;
                (Place::Arm, self.random(), arm, side * self.random() * 0.03)
            };
            let seed = self.random();
            let zero = [0.0; 3];
            stars.push(Star { place, at: zero, speed: zero, along, angle, side, lift, seed });
        }
        stars
    }

    pub(super) fn galaxy(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let dt = self.dt;
        let sens = f.sens();
        let bass = self.average(0, 4);
        let level = f.analysis.level.clamp(0.0, 1.0);
        let kick = self.kick;
        let (arms, twist) = (cfg.galaxy_arms.max(1), cfg.galaxy_twist);

        let key = (cfg.galaxy_stars, arms);
        let mut stars = std::mem::take(&mut self.galaxy.stars);
        let fresh = stars.is_empty() || self.galaxy.key != key;
        if fresh {
            stars = self.build_stars(cfg.galaxy_stars, arms);
            self.galaxy.key = key;
        }
        let arms = arms as f32;
        self.galaxy.spin += dt * cfg.galaxy_speed * (0.02 + 0.03 * bass);

        // El golpe estalla en el núcleo y junto a una estrella de los brazos.
        let burst = self.spaced_beat(f, 0.2).map(|force| {
            let near = (self.random() * stars.len() as f32) as usize;
            let mut arm = stars.iter().cycle().skip(near).take(stars.len());
            let at = arm.find(|s| s.place == Place::Arm && (0.25..0.8).contains(&s.along));
            (force * sens.min(2.0), at.map_or([0.6, 0.0, 0.0], |s| s.at))
        });

        // Corren hacia la orilla, más rápido con la música y tras el golpe.
        let pace = dt * (0.012 + 0.045 * level + 0.05 * kick);
        let turn = cfg.galaxy_speed.signum();
        let drag = (-dt * 2.7).exp();
        for s in &mut stars {
            let mut reborn = fresh;
            if s.place == Place::Arm {
                s.along += pace * (0.6 + 0.8 * s.seed);
                if s.along >= 1.0 {
                    s.along = 0.0;
                    reborn = true;
                }
            } else {
                // Las de adentro dan la vuelta más rápido.
                s.angle += dt * turn * (0.03 + 0.10 * level) / (s.along + 0.25);
            }
            let (r, angle) = s.orbit(arms, twist);
            let e = self.echo_soft(r, r * 0.18);
            // Los graves inflan el núcleo; cada zona respira con su banda.
            let core = (1.0 - r * 3.0).max(0.0);
            let wide = r * (1.0 + sens * (0.35 * core * bass + 0.10 * e));
            let (sin, cos) = angle.sin_cos();
            let home =
                [cos * wide, s.lift * (1.0 + sens * (1.2 * bass * core + 1.5 * e)), sin * wide];
            if reborn {
                s.at = home;
                s.speed = [0.0; 3];
            }

            if let Some((force, nova)) = burst {
                let any = [self.random() - 0.5, self.random() - 0.5, self.random() - 0.5];
                let far = s.at[0].hypot(s.at[2]).max(0.02);
                let ray = [s.at[0] / far, 0.0, s.at[2] / far];
                // Del núcleo salen en espiral.
                let push = force * (-far * 3.2).exp() * (0.15 + 1.5 * s.seed * s.seed);
                let lack = (push - dot(s.speed, ray)).max(0.0);
                s.speed = add(s.speed, ray, lack);
                s.speed = add(s.speed, [-ray[2], 0.0, ray[0]], 0.7 * turn * lack);
                s.speed = add(s.speed, any, 0.9 * lack);
                // En el brazo, una supernova las avienta hacia todos lados.
                let away = add(s.at, nova, -1.0);
                let d = length(away).max(0.01);
                let push = 1.5 * force * (-d * 8.0).exp() * (0.3 + 1.2 * s.seed);
                s.speed = add(s.speed, scale(away, 1.0 / d), push);
                s.speed = add(s.speed, any, 1.2 * push);
            }
            let want = add(home, s.at, -1.0);
            s.speed = scale(add(s.speed, want, (9.0 + 16.0 * s.seed) * dt), drag);
            s.at = add(s.at, s.speed, dt);
            let far = length(s.at);
            if far > LIMIT {
                s.at = scale(s.at, LIMIT / far);
            }
        }

        let (cx, cy) = f.center();
        let size = f.min_dim() * 0.78;
        // La cámara se mece despacio: el disco muestra su volumen.
        let tilt = (cfg.galaxy_tilt + 0.06 * (f.time * 0.17).sin()).clamp(0.05, 1.0) * PI * 0.5;
        let (sin_t, cos_t) = tilt.sin_cos();
        let roll = 0.22 + 0.08 * (f.time * 0.11).sin();
        let (sin_o, cos_o) = roll.sin_cos();
        let (sin_s, cos_s) = (self.galaxy.spin * PI).sin_cos();
        // Lugar en pantalla (relativo al centro, antes de ladear) y aumento.
        let project = |[x, y, z]: Vec3| {
            let (x, z) = (x * cos_s - z * sin_s, x * sin_s + z * cos_s);
            // Inclina el disco y lo proyecta en perspectiva.
            let (py, pz) = (y * cos_t + z * sin_t, z * cos_t - y * sin_t);
            let near = 2.3 / (2.3 - pz);
            (x * near * size, py * near * size, near)
        };
        let place = |x: f32, y: f32| (cx + x * cos_o - y * sin_o, cy + x * sin_o + y * cos_o);

        // Resplandor del núcleo. Va primero y cada estrella lo suma a su color,
        // porque dibujar encima no mezcla: tapa.
        let custom = palette::custom(cfg);
        let drift = self.drift();
        let heart = match &custom {
            Some(colors) => palette::cycle3(colors, self.hue),
            None => [1.0, 0.62, 0.34],
        };
        let glow_r = size * (0.28 + 0.08 * sens * bass);
        let squash = sin_t.max(0.45);
        let glow = |d: f32| (0.12 + 0.16 * bass + 0.16 * kick) * (1.0 - d.min(1.0)).powi(2);
        const RIMS: usize = 10;
        const SLICES: usize = 40;
        let rim = |k: usize, j: usize| {
            let (d, a) = (k as f32 / RIMS as f32, j as f32 / SLICES as f32 * TAU);
            let at = place(a.cos() * d * glow_r, a.sin() * d * glow_r * squash);
            (at, scale_rgb(heart, glow(d)))
        };
        for k in 0..RIMS {
            for j in 0..SLICES {
                let (a, b, c, d) = (rim(k, j), rim(k, j + 1), rim(k + 1, j + 1), rim(k + 1, j));
                push_tri(out, a.0, b.0, c.0, a.1, b.1, c.1);
                push_tri(out, a.0, c.0, d.0, a.1, c.1, d.1);
            }
        }

        let point =
            (f.ppp * 0.55 * cfg.particles_size).max(0.4) * (f.min_dim() / f.ppp / 900.0).max(0.6);
        for (i, s) in stars.iter().enumerate() {
            let r = s.at[0].hypot(s.at[2]);
            let e = self.echo_soft(r, r * 0.18);
            let core = (1.0 - r * 3.0).max(0.0);
            let nebula = s.seed > 0.93 && r > 0.2;
            let rgb = match &custom {
                Some(colors) => palette::cycle3(colors, self.hue + 0.6 * r + 0.08 * s.seed),
                None if nebula => hsl_to_rgb(0.92 + drift, 0.9, 0.62),
                None => {
                    // Núcleo cálido, brazos azules. El que sale volando se
                    // lleva su color y se enfría en el camino.
                    let k = (r * 2.4).min(1.0);
                    let warm = [1.0, 0.70, 0.42];
                    let cold = hsl_to_rgb(0.58 + 0.12 * s.seed + drift, 0.9, 0.70);
                    [0, 1, 2].map(|c| warm[c] + (cold[c] - warm[c]) * k)
                }
            };
            let speed = length(s.speed);
            let hot = (speed * 0.5 - 0.08).clamp(0.0, 0.5);
            let twinkle = (f.time * (3.0 + 9.0 * s.seed) + i as f32).sin().max(0.0);
            // Nace y muere de a poco.
            let fade = if s.place == Place::Arm {
                (s.along * 14.0).min(1.0) * ((1.0 - s.along) * 9.0).min(1.0)
            } else {
                1.0
            };
            // En el núcleo se enciman: cada una brilla menos.
            let k = fade
                * (0.75 + 1.3 * s.seed * s.seed + 3.0 * e * (0.35 + twinkle) + 1.6 * hot)
                * (1.0 - 0.62 * core);
            let (x, y, near) = project(s.at);
            let under = glow((x * x + (y / squash) * (y / squash)).sqrt() / glow_r);
            let c = [0, 1, 2].map(|c| (rgb[c] + (1.0 - rgb[c]) * hot) * k + heart[c] * under);
            let color = scale_rgb(c, 1.0);
            let half = point * near * if nebula { 2.2 } else { 0.8 + 1.0 * s.seed * s.seed };
            let (from_x, from_y, _) = project(add(s.at, s.speed, -dt));
            if (x - from_x).abs() + (y - from_y).abs() > half {
                push_segment(out, place(from_x, from_y), place(x, y), color, color, half);
            } else {
                push_quad(out, place(x, y), half, color);
            }
        }
        self.galaxy.stars = stars;
        self.trail(remap_trail(cfg.fx_trail, 0.72, 0.95), 1.9)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AnalysisFrame;
    use crate::visual::VisualCfg;

    fn run(cfg: &VisualCfg, frames: usize, dt: f32, loud: impl Fn(usize) -> bool) -> StageState {
        let mut stage = StageState::new();
        let mut out = Vec::new();
        for i in 0..frames {
            let v = if loud(i) { 1.0 } else { 0.0 };
            let analysis = AnalysisFrame {
                bands: vec![v; 64],
                level: v,
                beat: loud(i),
                beat_strength: v,
                ..AnalysisFrame::default()
            };
            let time = i as f32 * dt;
            let (width, height) = (1920.0, 1080.0);
            out.clear();
            stage.build(
                &mut out,
                &Frame { analysis: &analysis, cfg, width, height, time, dt, ppp: 1.0 },
            );
            assert!(!out.is_empty() && out.len() <= crate::render::wave::MAX_VERTICES);
            assert!(out.iter().all(|v| v.position.iter().chain(&v.color).all(|n| n.is_finite())));
        }
        stage
    }

    /// Con audio al máximo, ajustes extremos y cuadros largos nada se va a
    /// infinito ni pasa del presupuesto de vértices.
    #[test]
    fn galaxy_stays_finite_and_in_budget() {
        let mut cfg = VisualCfg::defaults_for(VisualPreset::Galaxy);
        cfg.sensitivity = 20.0;
        cfg.galaxy_stars = u32::MAX;
        cfg.galaxy_arms = u32::MAX;
        cfg.galaxy_twist = 99.0;
        cfg.galaxy_speed = -99.0;
        cfg.clamp();
        run(&cfg, 60, 0.1, |_| true);
    }

    /// Un golpe avienta estrellas y en silencio la espiral se vuelve a armar.
    #[test]
    fn galaxy_rebuilds_after_a_beat() {
        let cfg = VisualCfg::defaults_for(VisualPreset::Galaxy);
        let stray = |stage: &StageState| {
            let off = stage.galaxy.stars.iter().map(|s| {
                let (r, angle) = s.orbit(cfg.galaxy_arms as f32, cfg.galaxy_twist);
                length([s.at[0] - angle.cos() * r, s.at[1] - s.lift, s.at[2] - angle.sin() * r])
            });
            off.fold(0.0_f32, f32::max)
        };
        let hit = |i| i == 30;
        assert!(stray(&run(&cfg, 45, 1.0 / 60.0, hit)) > 0.12, "no reacciona");
        assert!(stray(&run(&cfg, 330, 1.0 / 60.0, hit)) < 0.06, "no regresa");
    }
}
