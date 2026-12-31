//! Plenóptico espiral, flor y fuente: escenas propias que trazan la onda con
//! el humo y los colores medidos del original (ver [`FxState::plenoptic`]).

use super::*;

/// Segundos mínimos entre dos cambios de sentido de la espiral.
const HOLD: f32 = 4.0;

/// Lo que las tres guardan de un cuadro a otro.
pub(super) struct Plenoptic {
    angle: f32,
    /// Sentido al que va la espiral (±1) y el que lleva ahora.
    dir: f32,
    turn: f32,
    since: f32,
    /// Graves suavizados: abren la flor.
    open: f32,
}

impl Plenoptic {
    pub(super) fn new() -> Self {
        Self { angle: 0.0, dir: 1.0, turn: 1.0, since: 0.0, open: 0.0 }
    }

    pub(super) fn clear(&mut self) {
        self.turn = self.dir;
        self.since = 0.0;
        self.open = 0.0;
    }
}

/// Traza `steps` tramos de una curva; `point` da el lugar y el brillo en `u`
/// de 0 a 1.
fn trace(
    out: &mut Vec<Vertex>,
    steps: usize,
    half: f32,
    rgb: [f32; 3],
    point: impl Fn(f32) -> ((f32, f32), f32),
) {
    let mut from = point(0.0);
    for i in 1..=steps {
        let to = point(i as f32 / steps as f32);
        push_segment(out, from.0, to.0, scale_rgb(rgb, from.1), scale_rgb(rgb, to.1), half);
        from = to;
    }
}

/// La onda en `u` de 0 a 1, de -1 a 1. Con volumen normal apenas pasa de 0.1:
/// se amplía y se topa sin esquinas.
fn swing(f: &Frame<'_>, u: f32) -> f32 {
    let wave = &f.analysis.waveform;
    let last = wave.len().saturating_sub(1);
    let v = wave.get((u * last as f32) as usize).copied().unwrap_or(0.0);
    (v * 3.5 * f.sens()).tanh()
}

impl FxState {
    /// Los dos colores del momento, con los ciclos del original.
    pub(super) fn plen_colors(&self, f: &Frame<'_>) -> ([f32; 3], [f32; 3]) {
        match palette::custom(f.cfg) {
            Some(colors) => {
                (palette::cycle3(&colors, self.hue), palette::cycle3(&colors, self.hue + 0.3))
            }
            None => {
                let cycle = f.cfg.color_cycle;
                (
                    self.plen_pair([0.0, 0.0, 1.0], [1.0, 1.0, 0.0], f.time, 120.0, cycle),
                    self.plen_pair([0.0, 1.0, 0.0], [1.0, 0.63, 0.0], f.time, 112.64, cycle),
                )
            }
        }
    }

    /// El humo del original: se apaga despacio y se difumina.
    fn smoke(&self, f: &Frame<'_>) -> FeedbackParams {
        FeedbackParams {
            fade: remap_trail(f.cfg.fx_trail, 0.965, 0.9945).powf(self.wmp_frames()),
            blur: 1.0,
            inject: 0.7,
            time: f.time,
            ..self.feedback(f.cfg.fx_trail)
        }
    }

    /// Espiral: dos brazos de onda; el humo gira con ellos y entra al centro.
    pub(super) fn plen_spiral(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        const STEPS: usize = 700;
        let cfg = f.cfg;
        let level = f.analysis.level.clamp(0.0, 1.0);
        self.plen.since += self.dt;
        if f.analysis.beat && self.plen.since > HOLD && self.random() < 0.4 {
            self.plen.dir = -self.plen.dir;
            self.plen.since = 0.0;
        }
        let ease = 1.0 - (-self.dt * 2.2).exp();
        let plen = &mut self.plen;
        plen.turn += (plen.dir - plen.turn) * ease;
        let spin = cfg.plen_spin * (0.35 + 0.8 * level + 0.9 * self.kick);
        plen.angle = (plen.angle + self.dt * spin * plen.turn).rem_euclid(TAU);
        let (angle, turn) = (plen.angle, plen.turn);

        if f.analysis.waveform.len() >= 2 {
            let (c1, c2) = self.plen_colors(f);
            let (cx, cy) = f.center();
            let half = (cfg.line_width * f.ppp * 0.9).max(0.8);
            let turns = cfg.plen_turns.max(1) as f32;
            let outer = f.min_dim() * 0.47;
            // La onda llena el hueco entre dos vueltas, sin encimarse de más.
            let amp = outer * (0.55 / turns).min(0.30);
            let light = 0.7 + 0.5 * level + 0.4 * self.kick;
            for (arm, rgb, flip) in [(0.0, c1, 1.0), (PI, c2, -1.0)] {
                trace(out, STEPS, half, rgb, |u| {
                    let v = swing(f, u) * flip;
                    let r = outer * u.powf(0.85) + v * amp * (0.15 + 0.85 * u);
                    // Al cambiar de sentido se desenrolla y se enrolla al revés.
                    let (sin, cos) = (angle + arm + turn * turns * TAU * u).sin_cos();
                    // Al centro se junta todo: ahí va más tenue.
                    ((cx + cos * r, cy + sin * r), light * (0.25 + 0.75 * u))
                });
            }
        }
        let frames = self.wmp_frames();
        FeedbackParams {
            zoom: 0.972_f32.powf(frames),
            rotation: -0.022 * cfg.plen_spin * turn * frames,
            swirl: -0.020 * cfg.plen_spin * turn * frames,
            ..self.smoke(f)
        }
    }

    /// Flor: dos coronas de pétalos que giran al revés una de otra; los
    /// graves las abren y el humo sale hacia afuera.
    pub(super) fn plen_flower(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        const STEPS: usize = 900;
        let cfg = f.cfg;
        let level = f.analysis.level.clamp(0.0, 1.0);
        resample_bands(&f.analysis.bands, 8, &mut self.bands);
        let bass = self.bands.first().copied().unwrap_or(0.0);
        let ease = 1.0 - (-self.dt * 9.0).exp();
        let plen = &mut self.plen;
        plen.open += ((bass * f.sens()).min(1.2) - plen.open) * ease;
        let spin = cfg.plen_spin * (0.12 + 0.45 * level);
        plen.angle = (plen.angle + self.dt * spin).rem_euclid(TAU);
        let (angle, open) = (plen.angle, plen.open);

        if f.analysis.waveform.len() >= 2 {
            let (c1, c2) = self.plen_colors(f);
            let (cx, cy) = f.center();
            let half = (cfg.line_width * f.ppp * 0.9).max(0.8);
            let petals = cfg.plen_petals.max(1) as f32;
            let whole = f.min_dim() * 0.46;
            let light = 0.7 + 0.5 * level + 0.4 * self.kick;
            // La de adentro va encima, con los pétalos en los huecos.
            for (size, rgb, way, shift) in [(1.0, c1, 1.0, 0.0), (0.56, c2, -1.0, 0.5)] {
                trace(out, STEPS, half, rgb, |u| {
                    // Ida y vuelta sobre la onda: cierra sin costura.
                    let there = 1.0 - (2.0 * u - 1.0).abs();
                    let v = swing(f, there) * way;
                    let petal = 0.5 + 0.5 * ((u + shift / petals) * petals * TAU).cos();
                    let reach = 0.20 + (0.30 + 0.45 * open) * petal.powf(0.7);
                    let r = whole * size * (reach + 0.16 * v * (0.35 + 0.65 * petal));
                    let (sin, cos) = (u * TAU + angle * way).sin_cos();
                    ((cx + cos * r, cy + sin * r), light * (0.55 + 0.45 * petal))
                });
            }
        }
        let frames = self.wmp_frames();
        FeedbackParams {
            zoom: (1.030 + 0.015 * self.kick).powf(frames),
            rotation: -0.006 * cfg.plen_spin * frames,
            // Todo sale del centro y se encima: con menos luz no se quema.
            inject: 0.32,
            ..self.smoke(f)
        }
    }

    /// Fuente: chorros en arco que caen a los dos lados; cada uno vibra con la
    /// onda y sube con su banda. El humo sube y se abre.
    pub(super) fn plen_fountain(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        const STEPS: usize = 200;
        let cfg = f.cfg;
        let level = f.analysis.level.clamp(0.0, 1.0);
        let jets = cfg.plen_jets.max(1) as usize;
        resample_bands(&f.analysis.bands, jets, &mut self.bands);
        self.bands.resize(jets, 0.0);

        if f.analysis.waveform.len() >= 2 {
            let (c1, c2) = self.plen_colors(f);
            let half = (cfg.line_width * f.ppp * 0.9).max(0.8);
            let (cx, floor) = (f.width * 0.5, f.height * 0.94);
            let amp = f.min_dim() * 0.06;
            let light = 0.65 + 0.5 * level + 0.4 * self.kick;
            // De afuera hacia adentro: los del centro, más altos, van encima.
            for j in (0..jets).rev() {
                let t = (j as f32 + 1.0) / jets as f32;
                let band = (self.bands[j] * f.sens()).min(1.2);
                let push = 0.50 + 0.38 * band + 0.10 * self.kick;
                let high = f.height * 0.86 * cfg.plen_height * push * (1.0 - 0.42 * t);
                let reach = f.width * 0.46 * t.powf(0.85);
                for (side, rgb) in [(-1.0, c1), (1.0, c2)] {
                    trace(out, STEPS, half, rgb, |u| {
                        // Cada chorro lee otro tramo de la onda.
                        let v = swing(f, 0.5 * (u + t - 1.0 / jets as f32)) * side;
                        // El arco y su normal: la onda lo mueve de lado.
                        let slope = (side * reach, -high * 4.0 * (1.0 - 2.0 * u));
                        let long = (slope.0 * slope.0 + slope.1 * slope.1).sqrt().max(1.0);
                        let shake = v * amp * (u * PI).sin().max(0.0).sqrt();
                        let x = cx + side * reach * u - slope.1 / long * shake;
                        let y = floor - high * 4.0 * u * (1.0 - u) + slope.0 / long * shake;
                        // El agua corre: tramos más claros que avanzan.
                        let flow = 0.5 + 0.5 * (u * 14.0 - f.time * 7.0 + t * 5.0).sin();
                        // Al llegar al piso se deshace.
                        let end = ((1.0 - u) * 4.0).min(1.0);
                        ((x, y), light * (0.55 + 0.45 * flow) * end)
                    });
                }
            }
        }
        let frames = self.wmp_frames();
        FeedbackParams {
            smear: [0.0, 0.0065 * frames],
            stretch: [1.012_f32.powf(frames), 1.0],
            inject: 0.34,
            ..self.smoke(f)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::wave::MAX_VERTICES;

    /// Al máximo, en los dos extremos de sus ajustes y sin onda, nada se va a
    /// infinito y todo cabe.
    #[test]
    fn plenoptic_scenes_stay_finite() {
        let loud = AnalysisFrame {
            waveform: (0..1024).map(|i| (i as f32 * 0.3).sin()).collect(),
            bands: vec![1.0; 64],
            level: 1.0,
            beat: true,
            beat_strength: 1.0,
            ..AnalysisFrame::default()
        };
        let empty =
            AnalysisFrame { waveform: Vec::new(), bands: Vec::new(), ..AnalysisFrame::default() };
        let scenes =
            [VisualPreset::PlenSpiral, VisualPreset::PlenFlower, VisualPreset::PlenFountain];
        for (preset, most) in scenes.into_iter().flat_map(|p| [(p, false), (p, true)]) {
            let count = if most { u32::MAX } else { 0 };
            let size = if most { 99.0 } else { -99.0 };
            let mut cfg = VisualCfg {
                sensitivity: size,
                line_width: size,
                plen_turns: count,
                plen_petals: count,
                plen_jets: count,
                plen_spin: size,
                plen_height: size,
                ..VisualCfg::defaults_for(preset)
            };
            cfg.clamp();
            let mut fx = FxState::new();
            for i in 0..120 {
                let analysis = if i % 40 == 39 { &empty } else { &loud };
                let mut out = Vec::new();
                let frame = Frame {
                    analysis,
                    cfg: &cfg,
                    width: 1920.0,
                    height: 1080.0,
                    time: i as f32 * 0.1,
                    dt: 0.1,
                    ppp: 1.0,
                };
                let feedback = fx.build(&mut out, &frame);
                assert!(feedback.zoom.is_finite() && feedback.zoom > 0.0, "{preset:?}");
                assert_eq!(out.is_empty(), analysis.waveform.is_empty(), "{preset:?}");
                assert!(out.len() <= MAX_VERTICES, "{preset:?}: {}", out.len());
                assert!(
                    out.iter().all(|v| v.position.iter().chain(&v.color).all(|n| n.is_finite())),
                    "{preset:?} cuadro {i}"
                );
            }
        }
    }
}
