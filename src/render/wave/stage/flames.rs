//! Fuego: una llama por banda. La estela sube y se dobla, y cada golpe suelta
//! chispas.

use super::*;

/// Tramos de cada llama.
const STEPS: usize = 12;
/// Capas de afuera hacia adentro: alto, ancho y color.
const LAYERS: [(f32, f32, [f32; 3]); 3] = [
    (1.00, 0.78, [0.72, 0.07, 0.01]),
    (0.74, 0.56, [1.00, 0.36, 0.03]),
    (0.44, 0.34, [1.00, 0.82, 0.32]),
];
/// Chispas vivas como máximo.
const MAX_EMBERS: usize = 900;

impl StageState {
    pub(super) fn flames(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let count = cfg.spectrum_bars.max(2) as usize;
        let mut bands = std::mem::take(&mut self.bands);
        resample_bands(&f.analysis.bands, count, &mut bands);
        bands.resize(count, 0.0);
        let slot = f.width / count as f32;
        let tall = f.height * 0.52 * cfg.spectrum_height;
        let sway = cfg.flames_sway;
        let time = f.time;
        // Cada llama tiembla a su ritmo; en silencio queda la brasa.
        for (i, v) in bands.iter_mut().enumerate() {
            let own = hash(i as i32, 7);
            let shiver = 0.10 * (time * (8.0 + 5.0 * own) + own * 40.0).sin()
                + 0.07 * (time * (15.0 + 6.0 * own) + own * 90.0).sin();
            let v_now = (*v * f.sens()).min(1.3);
            *v = (0.07 + v_now) * (1.0 + shiver + 0.12 * self.kick);
        }

        let colors = match palette::custom(cfg) {
            Some(colors) => [0.0, 1.0, 2.0].map(|k| palette::cycle3(&colors, self.hue + k / 3.0)),
            None => LAYERS.map(|layer| layer.2),
        };
        for ((high, wide, _), rgb) in LAYERS.into_iter().zip(colors) {
            for (i, &v) in bands.iter().enumerate() {
                let own = hash(i as i32, 3);
                let rise = tall * v * high;
                let half = slot * wide * (0.85 + 0.3 * own);
                let base = (i as f32 + 0.5) * slot;
                let point = |s: usize| {
                    let t = s as f32 / STEPS as f32;
                    // Panza abajo y punta arriba.
                    let body = (1.0 - t).powf(0.75) * (0.72 + 0.55 * (t * PI).sin());
                    let bend = (time * (3.1 + 1.7 * own) - t * 4.2 + own * TAU).sin()
                        + 0.5 * (time * 6.3 - t * 7.5 + own * 17.0).sin();
                    let lean = sway * t * t * (0.10 * rise).min(slot * 1.6) * bend;
                    let y = f.height - rise * t;
                    let color = scale_rgb(rgb, 1.0 - 0.55 * t);
                    ((base + lean - half * body, y), (base + lean + half * body, y), color)
                };
                let mut from = point(0);
                for s in 1..=STEPS {
                    let to = point(s);
                    push_tri(out, from.0, from.1, to.1, from.2, from.2, to.2);
                    push_tri(out, from.0, to.1, to.0, from.2, to.2, to.2);
                    from = to;
                }
            }
        }
        self.embers(out, f, &bands, tall, colors[2]);
        self.bands = bands;

        let frames = self.frames();
        FeedbackParams {
            time: time * 1.6,
            smear: [0.0, 0.0075 * cfg.flames_rise * (1.0 + 0.8 * self.kick) * frames],
            warp_amp: 0.0016 * sway * frames,
            warp_freq: 13.0,
            blur: 1.0,
            ..self.trail(remap_trail(cfg.fx_trail, 0.80, 0.965), 0.95)
        }
    }

    /// Chispas: `x` y `y` en altos de pantalla, desde la esquina de arriba.
    fn embers(
        &mut self,
        out: &mut Vec<Vertex>,
        f: &Frame<'_>,
        bands: &[f32],
        tall: f32,
        rgb: [f32; 3],
    ) {
        let cfg = f.cfg;
        let (dt, h) = (self.dt, f.height);
        // Unas cuantas siempre, según el volumen, y un puño en cada golpe.
        let steady = f.analysis.level.clamp(0.0, 1.0) * 14.0 * dt;
        let burst = if f.analysis.beat { 26.0 * self.kick } else { 0.0 };
        let wanted = (steady + burst) * cfg.flames_sparks;
        let extra = self.random() < wanted.fract();
        let room = MAX_EMBERS.saturating_sub(self.sparks.len());
        for _ in 0..(wanted as usize + extra as usize).min(room) {
            let u = self.random();
            let v = bands[((u * bands.len() as f32) as usize).min(bands.len() - 1)];
            let spark = Spark {
                x: u * f.width / h,
                y: 1.0 - tall / h * v * (0.3 + 0.6 * self.random()),
                vx: (self.random() - 0.5) * 0.16,
                vy: -(0.22 + 0.45 * self.random()) * (0.6 + 0.5 * cfg.flames_rise),
                life: 1.0,
                decay: 0.5 + 0.8 * self.random(),
                hue: self.random(),
                crackle: false,
            };
            self.sparks.push(spark);
        }
        let time = f.time;
        self.sparks.retain_mut(|s| {
            s.x += dt * (s.vx + 0.10 * cfg.flames_sway * (time * 2.6 + s.hue * TAU).sin());
            s.y += dt * s.vy;
            s.life -= dt * s.decay;
            s.life > 0.0 && s.y > -0.05
        });
        let size = (h * 0.0022).max(1.0);
        for s in &self.sparks {
            let color = scale_rgb(rgb, 2.6 * s.life);
            push_quad(out, (s.x * h, s.y * h), size * (0.6 + 0.8 * s.hue), color);
        }
    }
}
