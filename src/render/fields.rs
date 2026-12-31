//! Escenas que son un shader de pantalla completa (`fields.wgsl`): Metaballs,
//! Aurora, Fractal y Tinta. Núcleo puro: suaviza el audio y mueve gotas y
//! remolinos; el dibujo va en la GPU.

use std::f32::consts::TAU;

use bytemuck::{Pod, Zeroable};

use crate::audio::AnalysisFrame;
use crate::visual::{VisualCfg, VisualPreset};

const POINTS: usize = 24;
/// Tinta: remolinos, chorros y gotas de golpe comparten `points`.
const VORTICES: usize = 12;
const JETS: usize = 8;
const DROPS: usize = 4;
const _: () = assert!(VORTICES + JETS + DROPS == POINTS);
/// Velocidad del fluido en Ambiente y Molino (como `ink_flow` en Tinta).
const AMBIENT_FLOW: f32 = 1.4;

/// Uniform de `fields.wgsl`. Debe coincidir campo a campo con `FieldParams`
/// (496 B).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct FieldParams {
    pub resolution: [f32; 2],
    pub time: f32,
    pub hue: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub level: f32,
    pub beat: f32,
    /// 1 = usar `color_a..c` en vez de la paleta propia.
    pub custom: f32,
    /// Fase propia de la escena: avanza más rápido con la energía.
    pub flow: f32,
    /// Segundos que mueve este cuadro (Tinta).
    pub step: f32,
    /// Ajustes de la escena; cada shader dice qué lee.
    pub knobs: [f32; 4],
    pub color_a: [f32; 4],
    pub color_b: [f32; 4],
    pub color_c: [f32; 4],
    /// Metaballs: x, y, radio, tono. Tinta: remolinos (x, y, fuerza, radio),
    /// chorros y gotas (x, y, radio, caudal). Aurora: energía por zona.
    pub points: [[f32; 4]; POINTS],
}

const _: () = assert!(std::mem::size_of::<FieldParams>() == 496);

/// Shaders de este módulo, en el orden de los pipelines.
pub const ENTRIES: [&str; 6] =
    ["fs_metaballs", "fs_aurora", "fs_fractal", "fs_ink", "fs_ink_move", "fs_ink_map"];
/// Tinta lee su cuadro anterior: su pase es el del feedback.
pub const INK: usize = 3;
/// Mueve como tinta el cuadro anterior de otra escena (Molino).
pub const INK_MOVE: usize = 4;
/// Lleva la cuenta de cuánto arrastró el fluido cada punto (Ambiente).
pub const INK_MAP: usize = 5;

/// Cuánto fluye como tinta una escena que no es Tinta (0 = nada).
pub fn ink_amount(cfg: &VisualCfg) -> f32 {
    match cfg.preset {
        VisualPreset::Ambience => cfg.ambience_ink,
        VisualPreset::Windmill => cfg.windmill_ink,
        _ => 0.0,
    }
}

/// Índice en [`ENTRIES`] si el motor es uno de estos shaders.
pub fn entry(preset: VisualPreset) -> Option<usize> {
    match preset {
        VisualPreset::Metaballs => Some(0),
        VisualPreset::Aurora => Some(1),
        VisualPreset::Fractal => Some(2),
        VisualPreset::Ink => Some(INK),
        _ => None,
    }
}

#[derive(Clone, Copy, Default)]
struct Vortex {
    x: f32,
    y: f32,
    spin: f32,
}

pub struct FieldMotion {
    bands: [f32; 16],
    level: f32,
    kick: f32,
    flow: f32,
    hue: f32,
    rng: u32,
    radius: [f32; 16],
    vortices: [Vortex; VORTICES],
    /// Gotas de golpe: x, y, radio, caudal que se apaga.
    drops: [[f32; 4]; DROPS],
    next_drop: usize,
}

impl FieldMotion {
    pub fn new() -> Self {
        let mut motion = Self {
            bands: [0.0; 16],
            level: 0.0,
            kick: 0.0,
            flow: 0.0,
            hue: 0.0,
            rng: 0x2545_F491,
            radius: [0.0; 16],
            vortices: [Vortex::default(); VORTICES],
            drops: [[0.0; 4]; DROPS],
            next_drop: 0,
        };
        for i in 0..VORTICES {
            let spin = if i % 2 == 0 { 1.0 } else { -1.0 };
            motion.vortices[i] = Vortex {
                x: (motion.random() - 0.5) * 1.4,
                y: (motion.random() - 0.5) * 0.8,
                spin: spin * (0.5 + 0.8 * motion.random()),
            };
        }
        motion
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

    /// Avanza `dt` segundos. `bands` es el espectro en 16 bandas (puede venir
    /// vacío) y `aspect` el ancho entre el alto.
    pub fn update(
        &mut self,
        dt: f32,
        aspect: f32,
        analysis: &AnalysisFrame,
        cfg: &VisualCfg,
        bands: &[f32],
    ) -> FieldParams {
        let sens = cfg.sensitivity.max(0.0) / 1.5;
        // Sube rápido y baja lento: se siente el ataque sin temblar.
        for (i, slot) in self.bands.iter_mut().enumerate() {
            let target = (bands.get(i).copied().unwrap_or(0.0) * sens).min(1.5);
            let tau = if target > *slot { 0.03 } else { 0.18 };
            *slot += (target - *slot) * (1.0 - (-dt / tau).exp());
        }
        self.level += (analysis.level.clamp(0.0, 1.0) - self.level) * (1.0 - (-dt / 0.15).exp());
        if analysis.beat {
            self.kick = self.kick.max(0.55 + 0.45 * analysis.beat_strength.clamp(0.0, 1.0));
        } else {
            self.kick *= (-dt * 5.0).exp();
        }
        self.hue = (self.hue + dt * 0.02 * cfg.color_cycle).rem_euclid(1.0);
        let mean = |r: std::ops::Range<usize>| {
            let n = r.len() as f32;
            self.bands[r].iter().sum::<f32>() / n
        };
        let (bass, mid, treble) = (mean(0..3), mean(4..9), mean(11..16));

        let custom = super::palette::custom(cfg);
        let color = |i: usize| match &custom {
            Some(c) => [c[i][0], c[i][1], c[i][2], 1.0],
            None => [0.0; 4],
        };
        let mut params = FieldParams {
            resolution: [1.0, 1.0],
            time: 0.0,
            hue: self.hue,
            bass,
            mid,
            treble,
            level: self.level,
            beat: self.kick,
            custom: if custom.is_some() { 1.0 } else { 0.0 },
            flow: 0.0,
            step: dt,
            knobs: [0.0; 4],
            color_a: color(0),
            color_b: color(1),
            color_c: color(2),
            points: [[0.0; 4]; POINTS],
        };
        match cfg.preset {
            VisualPreset::Metaballs => self.metaballs(dt, aspect, cfg, &mut params),
            VisualPreset::Aurora => {
                self.flow += dt * cfg.aurora_speed * (0.25 + 0.6 * mid + 0.5 * self.kick);
                params.knobs = [cfg.aurora_height, cfg.aurora_curtains as f32, 0.0, 0.0];
                for (point, band) in params.points.iter_mut().zip(self.bands) {
                    point[0] = band;
                }
            }
            VisualPreset::Fractal => {
                self.flow += dt * cfg.fractal_speed * (0.05 + 0.10 * self.level + 0.22 * self.kick);
                params.knobs = [cfg.fractal_zoom, cfg.fractal_detail as f32, 0.0, 0.0];
            }
            VisualPreset::Ink => self.ink(dt, aspect, analysis.beat, cfg, &mut params),
            VisualPreset::Ambience => {
                self.stir(dt * AMBIENT_FLOW * cfg.ambience_ink, aspect, 1.0, &mut params);
                // El arrastre se olvida en ~2 s: sin eso el gas se enrolla
                // hasta volverse ruido.
                params.knobs = [1.0, (-dt / 2.2).exp(), dt, 0.0];
            }
            VisualPreset::Windmill => {
                self.stir(dt * AMBIENT_FLOW * cfg.windmill_ink, aspect, 1.0, &mut params);
                // Solo se mueve: la nube nace y se apaga en su feedback.
                params.knobs = [1.0, 1.0, dt, 0.0];
            }
            _ => {}
        }
        params.flow = self.flow;
        params
    }

    /// Gotas que flotan como en una lámpara de lava; cada una es una banda.
    fn metaballs(&mut self, dt: f32, aspect: f32, cfg: &VisualCfg, params: &mut FieldParams) {
        self.flow += dt * cfg.metaballs_speed * (0.35 + 0.5 * self.level + 0.8 * self.kick);
        let count = (cfg.metaballs_count as usize).clamp(1, 12);
        params.knobs[0] = count as f32;
        let t = self.flow;
        let push = 1.0 + 0.30 * self.kick;
        for i in 0..count {
            let k = i as f32;
            let band = self.bands[i * 16 / count];
            let goal = 0.075 * cfg.metaballs_size * (0.65 + 1.25 * band + 0.25 * (k * 2.4).sin());
            self.radius[i] += (goal - self.radius[i]) * (1.0 - (-dt * 14.0).exp());
            let (fx, fy) = (0.31 + 0.053 * k, 0.43 + 0.037 * ((k * 5.0) % 7.0));
            let x = (t * fx + k * 2.4).sin() * 0.62 + (t * fx * 1.7 + k).sin() * 0.25;
            let y = (t * fy + k * 1.3).cos() * 0.62 + (t * fy * 0.6 + k * 3.1).sin() * 0.25;
            params.points[i] = [
                x * 0.40 * aspect.min(2.2) * push,
                y * 0.37 * push,
                self.radius[i],
                k / count as f32,
            ];
        }
    }

    /// Fluido 2D de remolinos puntuales: cada uno arrastra a los demás y el
    /// shader mueve la tinta con la suma de todos. Avanza `step` segundos.
    fn stir(&mut self, step: f32, aspect: f32, swirl: f32, params: &mut FieldParams) {
        const CORE: f32 = 0.006;
        self.flow += step * (0.5 + 0.8 * self.level);
        let half = (aspect * 0.5, 0.5);
        let force = 0.042 * swirl * (0.35 + 1.0 * self.level + 2.2 * self.kick);
        params.step = step;
        let before = self.vortices;
        for (i, v) in self.vortices.iter_mut().enumerate() {
            let (mut vx, mut vy) = (0.0, 0.0);
            for (j, other) in before.iter().enumerate() {
                if i != j {
                    let (dx, dy) = (v.x - other.x, v.y - other.y);
                    let k = force * other.spin / (dx * dx + dy * dy + CORE);
                    vx -= dy * k;
                    vy += dx * k;
                }
            }
            // Un resorte suave los mantiene en pantalla.
            vx -= v.x * 0.12 / half.0;
            vy -= v.y * 0.12 / half.1;
            v.x = (v.x + vx * step).clamp(-half.0 * 1.1, half.0 * 1.1);
            v.y = (v.y + vy * step).clamp(-half.1 * 1.1, half.1 * 1.1);
            params.points[i] = [v.x, v.y, force * v.spin, CORE];
        }
    }

    fn ink(&mut self, dt: f32, aspect: f32, beat: bool, cfg: &VisualCfg, params: &mut FieldParams) {
        self.stir(dt * cfg.ink_flow, aspect, cfg.ink_swirl, params);
        let t = self.flow;
        let half_w = aspect * 0.5;

        // Chorros: uno por grupo de bandas, pasean y sueltan tinta al sonar.
        let jets = (cfg.ink_jets as usize).clamp(1, JETS);
        for i in 0..jets {
            let k = i as f32;
            let band = self.bands[i * 16 / jets];
            let a = t * (0.21 + 0.03 * k) + k / jets as f32 * TAU;
            let (x, y) = (
                a.cos() * half_w * (0.62 + 0.2 * (t * 0.31 + k).sin()),
                (a * 1.3 + k).sin() * 0.36,
            );
            params.points[VORTICES + i] = [x, y, 0.014 + 0.030 * band, 6.0 * band * band];
        }

        // Golpe: una gota grande que cae en un punto al azar.
        if beat {
            let drop = [
                (self.random() - 0.5) * aspect * 0.8,
                (self.random() - 0.5) * 0.75,
                0.05 + 0.06 * self.kick,
                9.0 * self.kick,
            ];
            self.drops[self.next_drop] = drop;
            self.next_drop = (self.next_drop + 1) % DROPS;
        }
        for (i, drop) in self.drops.iter_mut().enumerate() {
            params.points[VORTICES + JETS + i] = *drop;
            drop[3] *= (-dt * 14.0).exp();
        }
        // El rastro útil de la tinta dura mucho más que el de las demás.
        let trail = ((cfg.fx_trail - 0.5) / 0.495).clamp(0.0, 1.0);
        let fade = (0.982 + 0.0172 * trail).powf(dt * 60.0);
        params.knobs = [cfg.ink_swirl, fade, dt, 0.0];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Los remolinos no se escapan ni explotan con audio fuerte y cuadros
    /// largos.
    #[test]
    fn ink_stays_on_screen() {
        let mut motion = FieldMotion::new();
        let cfg = VisualCfg {
            ink_flow: 3.0,
            ink_swirl: 3.0,
            ..VisualCfg::defaults_for(VisualPreset::Ink)
        };
        let loud = AnalysisFrame {
            level: 1.0,
            beat: true,
            beat_strength: 1.0,
            ..AnalysisFrame::default()
        };
        for _ in 0..2000 {
            let p = motion.update(0.1, 1.78, &loud, &cfg, &[1.0; 16]);
            for point in p.points {
                assert!(point.iter().all(|v| v.is_finite()));
                assert!(point[0].abs() <= 1.0 && point[1].abs() <= 0.6, "{point:?}");
            }
        }
    }
}
