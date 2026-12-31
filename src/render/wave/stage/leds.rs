//! Ecualizador LED: columnas de segmentos como las de un estéreo de los 80,
//! con el pico retenido arriba.

use super::spectrum::{Peak, lift};
use super::*;

/// Desde qué altura empiezan el ámbar y el rojo.
const ZONES: [f32; 2] = [0.60, 0.84];
const COLORS: [[f32; 3]; 3] = [[0.10, 0.95, 0.28], [1.0, 0.66, 0.08], [1.0, 0.13, 0.10]];

pub(super) struct Leds {
    peaks: Vec<Peak>,
}

impl Leds {
    pub(super) fn new() -> Self {
        Self { peaks: Vec::new() }
    }

    pub(super) fn clear(&mut self) {
        self.peaks.clear();
    }
}

impl StageState {
    pub(super) fn leds(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let count = cfg.spectrum_bars.max(2) as usize;
        let rows = cfg.leds_rows.max(2) as usize;
        resample_bands(&f.analysis.bands, count, &mut self.bands);
        self.bands.resize(count, 0.0);
        self.leds.peaks.resize(count, Peak::default());

        // Se acerca al alto de la ventana sin pasarse.
        let tall = f.height * 0.95 * cfg.spectrum_height / (cfg.spectrum_height + 0.35);
        let wide = f.width * 0.92;
        let (left, floor) = ((f.width - wide) * 0.5, (f.height + tall) * 0.5);
        let (step_x, step_y) = (wide / count as f32, tall / rows as f32);
        // El mismo hueco a lo ancho y a lo alto.
        let gap = cfg.spectrum_gap * step_x.min(step_y);
        let colors = palette::custom(cfg).unwrap_or(COLORS);
        let glow = 0.88 + 0.22 * self.kick;

        for (i, (&band, peak)) in self.bands.iter().zip(&mut self.leds.peaks).enumerate() {
            let v = lift(band * f.sens()).min(1.0);
            peak.follow(v, self.dt);
            let lit = v * rows as f32;
            let top = (peak.at * rows as f32).ceil() as usize;
            let (l, r) =
                (left + i as f32 * step_x + gap * 0.5, left + (i + 1) as f32 * step_x - gap * 0.5);
            for row in 0..rows {
                let high = (row as f32 + 0.5) / rows as f32;
                let zone = ZONES.iter().filter(|&&from| high > from).count();
                let on = (lit - row as f32).clamp(0.0, 1.0);
                let held = cfg.spectrum_peaks && row + 1 == top;
                let k = if held { 1.0 } else { on };
                // Apagado se alcanza a ver, como en el aparato.
                let k = 0.07 + (glow - 0.07) * k;
                let (upper, lower) =
                    (scale_rgb(colors[zone], k), scale_rgb(colors[zone], k * 0.78));
                let b = floor - row as f32 * step_y - gap * 0.5;
                let t = floor - (row + 1) as f32 * step_y + gap * 0.5;
                push_tri(out, (l, t), (r, t), (r, b), upper, upper, lower);
                push_tri(out, (l, t), (r, b), (l, b), upper, lower, lower);
            }
        }
        FeedbackParams::zeroed()
    }
}
