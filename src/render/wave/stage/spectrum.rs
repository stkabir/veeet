//! Espectro: las bandas como barras, columnas de puntos, línea o relleno, en
//! recta, del centro hacia afuera o alrededor de un círculo.

use super::*;

/// Segundos que un pico se queda arriba antes de caer.
const HOLD: f32 = 0.30;
/// Tramos entre dos bandas al dibujar línea y relleno.
const SMOOTH: usize = 4;

/// Marca que se queda arriba un momento y luego cae.
#[derive(Clone, Copy, Default)]
pub(super) struct Peak {
    pub(super) at: f32,
    speed: f32,
    age: f32,
}

impl Peak {
    pub(super) fn follow(&mut self, v: f32, dt: f32) {
        self.age += dt;
        if self.age > HOLD {
            self.speed += 1.6 * dt;
            self.at -= self.speed * dt;
        }
        if v >= self.at {
            *self = Self { at: v, speed: 0.0, age: 0.0 };
        }
    }
}

/// Alto de una banda: aplana lo bajo para que lo fuerte resalte.
pub(super) fn lift(v: f32) -> f32 {
    (v * (0.45 + 0.55 * v)).min(1.15)
}

pub(super) struct Spectrum {
    peaks: Vec<Peak>,
    values: Vec<f32>,
    turn: f32,
}

impl Spectrum {
    pub(super) fn new() -> Self {
        Self { peaks: Vec::new(), values: Vec::new(), turn: 0.0 }
    }

    pub(super) fn clear(&mut self) {
        self.peaks.clear();
    }
}

/// Dónde cae cada punto del espectro: `u` recorre las bandas (0 a 1) y `rise`
/// es cuánto sube, en altos de pantalla.
struct Layout {
    center: (f32, f32),
    height: f32,
    /// Medio ancho de la recta.
    half: f32,
    /// Altura de la base de la recta, desde el centro.
    base: f32,
    /// Radio del círculo; 0 es recta.
    radius: f32,
    turn: f32,
}

impl Layout {
    fn at(&self, u: f32, rise: f32) -> (f32, f32) {
        if self.radius > 0.0 {
            let (sin, cos) = (u * TAU + self.turn).sin_cos();
            let r = (self.radius + rise).max(0.0) * self.height;
            (self.center.0 + sin * r, self.center.1 - cos * r)
        } else {
            (
                self.center.0 + (u * 2.0 - 1.0) * self.half,
                self.center.1 + (self.base - rise) * self.height,
            )
        }
    }
}

/// Interpola `values` en `x` (índice con decimales) sin esquinas.
fn smooth(values: &[f32], x: f32, wrap: bool) -> f32 {
    let n = values.len();
    let i = x.floor();
    let k = x - i;
    let k = k * k * (3.0 - 2.0 * k);
    let get = |i: isize| {
        let i = if wrap { i.rem_euclid(n as isize) } else { i.clamp(0, n as isize - 1) };
        values[i as usize]
    };
    let (a, b) = (get(i as isize), get(i as isize + 1));
    a + (b - a) * k
}

impl StageState {
    pub(super) fn spectrum(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let count = cfg.spectrum_bars.max(2) as usize;
        let circle = cfg.spectrum_layout == 2;
        // Al centro y en círculo el espectro va dos veces, en espejo: los
        // graves quedan juntos y el círculo no tiene costura.
        let folded = cfg.spectrum_layout != 0;
        let distinct = if folded { count.div_ceil(2) } else { count };
        let mut bands = std::mem::take(&mut self.bands);
        resample_bands(&f.analysis.bands, distinct, &mut bands);
        bands.resize(distinct, 0.0);
        let mut values = std::mem::take(&mut self.spectrum.values);
        values.clear();
        values.extend((0..count).map(|i| {
            let k = if folded {
                // Distancia al punto donde se juntan los graves.
                let middle = (count as f32 - 1.0) * 0.5;
                let away = if circle { i.min(count - i) as f32 } else { (i as f32 - middle).abs() };
                (away as usize).min(distinct - 1)
            } else {
                i
            };
            lift(bands[k] * f.sens())
        }));
        self.bands = bands;

        let dt = self.dt;
        self.spectrum.peaks.resize(count, Peak::default());
        for (peak, &v) in self.spectrum.peaks.iter_mut().zip(&values) {
            peak.follow(v, dt);
        }
        self.spectrum.turn = (self.spectrum.turn
            + dt * cfg.spectrum_spin * (0.35 + 0.8 * self.kick))
            .rem_euclid(TAU);

        let mirror = cfg.spectrum_mirror;
        let aspect = f.width / f.height;
        let bass = self.average(0, 4);
        let radius = if circle { 0.20 * (1.0 + 0.10 * bass + 0.05 * self.kick) } else { 0.0 };
        let layout = Layout {
            center: f.center(),
            height: f.height * if circle { (aspect * 0.95).min(1.0) } else { 1.0 },
            half: f.width * 0.46,
            base: if mirror { 0.0 } else { 0.30 },
            radius,
            turn: self.spectrum.turn,
        };
        // Alto que ocupa una banda al máximo.
        let tall = cfg.spectrum_height
            * match (circle, mirror) {
                (true, _) => 0.26,
                (false, true) => 0.34,
                (false, false) => 0.62,
            };
        // Hacia dentro del círculo no hay tanto lugar.
        let inward = if circle { 0.45 } else { 1.0 };
        let sides: &[f32] = if mirror { &[1.0, -1.0] } else { &[1.0] };
        let rise = |v: f32, side: f32| v * tall * if side < 0.0 { -inward } else { 1.0 };

        let custom = palette::custom(cfg);
        let hue = self.hue;
        let kick = self.kick;
        let tone = |u: f32, v: f32| {
            let t = if folded { (u * 2.0 - 1.0).abs() } else { u };
            let t = if circle { 1.0 - t } else { t };
            palette::paint(&custom, hue + 0.08 + 0.72 * t).map(|c| c + (1.0 - c) * 0.25 * v)
        };
        let light = |v: f32| 0.50 + 0.65 * v + 0.15 * kick;
        let quad = |out: &mut Vec<Vertex>, p: [(f32, f32); 4], a: [f32; 4], b: [f32; 4]| {
            push_tri(out, p[0], p[1], p[2], a, a, b);
            push_tri(out, p[0], p[2], p[3], a, b, b);
        };
        let slot = 1.0 / count as f32;
        // En círculo la banda 0 va centrada arriba; en recta, a media celda.
        let middle = |i: usize| (i as f32 + if circle { 0.0 } else { 0.5 }) * slot;
        let peaks = &self.spectrum.peaks;

        match cfg.spectrum_shape {
            0 => {
                let wide = slot * 0.5 * (1.0 - cfg.spectrum_gap);
                let thin = 0.0035;
                for (i, &v) in values.iter().enumerate() {
                    let u = middle(i);
                    let rgb = tone(u, v);
                    let (foot, tip) =
                        (scale_rgb(rgb, 0.40 * light(v)), scale_rgb(rgb, 1.15 * light(v)));
                    for &side in sides {
                        // Siempre asoma un hilo, aun en silencio.
                        let top = rise(v, side) + side * thin;
                        let corners = [
                            layout.at(u - wide, 0.0),
                            layout.at(u + wide, 0.0),
                            layout.at(u + wide, top),
                            layout.at(u - wide, top),
                        ];
                        quad(out, corners, foot, tip);
                        if cfg.spectrum_peaks {
                            let p = rise(peaks[i].at, side) + side * thin * 3.0;
                            let cap = scale_rgb(rgb.map(|c| c + (1.0 - c) * 0.5), 0.95);
                            let corners = [
                                layout.at(u - wide, p),
                                layout.at(u + wide, p),
                                layout.at(u + wide, p + side * thin * 1.6),
                                layout.at(u - wide, p + side * thin * 1.6),
                            ];
                            quad(out, corners, cap, cap);
                        }
                    }
                    if !circle && !mirror {
                        // Reflejo en el piso.
                        let low = -rise(v, 1.0) * 0.35;
                        let corners = [
                            layout.at(u - wide, -thin),
                            layout.at(u + wide, -thin),
                            layout.at(u + wide, low - thin),
                            layout.at(u - wide, low - thin),
                        ];
                        quad(out, corners, scale_rgb(rgb, 0.16 * light(v)), scale_rgb(rgb, 0.0));
                    }
                }
            }
            1 => {
                // Columnas de puntos: tantos como quepan sin apretarse.
                const CORNERS: usize = 6;
                let step = if circle { TAU * (radius + tall * 0.4) } else { 0.92 * aspect } * slot;
                let room = MAX_VERTICES / (count * sides.len() * CORNERS * 3) - 1;
                let rows = ((tall / step).round().clamp(3.0, 60.0) as usize).min(room);
                let gap = tall / rows as f32;
                let dot = gap.min(step) * 0.5 * (1.0 - 0.8 * cfg.spectrum_gap) * layout.height;
                for (i, &v) in values.iter().enumerate() {
                    let u = middle(i);
                    let lit = v * rows as f32;
                    let top = (peaks[i].at * rows as f32) as usize;
                    for row in 0..rows {
                        let k = (lit - row as f32).clamp(0.0, 1.0);
                        let peak = cfg.spectrum_peaks && row == top && top > 0;
                        if k <= 0.02 && !peak && row > 0 {
                            continue;
                        }
                        let high = row as f32 / rows as f32;
                        let k =
                            if peak { 1.1 } else { k.max(0.12) * (0.45 + 0.8 * high) * light(v) };
                        let color = scale_rgb(tone(u, high), k);
                        for &side in sides {
                            let away = (row as f32 + 0.5) * gap / tall;
                            let at = layout.at(u, rise(away, side));
                            push_disc(out, at, dot, color, CORNERS);
                        }
                    }
                }
            }
            shape => {
                let half = (cfg.line_width * f.ppp * 0.5).max(0.5);
                let steps = if circle { count } else { count - 1 } * SMOOTH;
                let tops: Vec<f32> = peaks.iter().map(|p| p.at).collect();
                let curve = |out: &mut Vec<Vertex>, list: &[f32], side: f32, k: f32, fill| {
                    let point = |s: usize| {
                        let x = s as f32 / SMOOTH as f32;
                        let u = (x + if circle { 0.0 } else { 0.5 }) * slot;
                        let v = smooth(list, x, circle);
                        (u, v, layout.at(u, rise(v, side)))
                    };
                    let mut from = point(0);
                    for s in 1..=steps {
                        let to = point(s);
                        let ink = |p: &(f32, f32, (f32, f32)), k: f32| {
                            scale_rgb(tone(p.0, p.1), k * light(p.1))
                        };
                        if fill {
                            let (a, b) = (layout.at(from.0, 0.0), layout.at(to.0, 0.0));
                            let (ca, cb) = (ink(&from, 0.10), ink(&to, 0.10));
                            let (cc, cd) = (ink(&to, 0.62), ink(&from, 0.62));
                            push_tri(out, a, b, to.2, ca, cb, cc);
                            push_tri(out, a, to.2, from.2, ca, cc, cd);
                        } else {
                            push_segment(out, from.2, to.2, ink(&from, k), ink(&to, k), half);
                        }
                        from = to;
                    }
                };
                for &side in sides {
                    if shape == 3 {
                        curve(out, &values, side, 1.0, true);
                    }
                    if cfg.spectrum_peaks {
                        curve(out, &tops, side, 0.35, false);
                    }
                    curve(out, &values, side, 1.4, false);
                }
            }
        }
        self.spectrum.values = values;
        FeedbackParams::zeroed()
    }
}
