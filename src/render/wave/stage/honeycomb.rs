//! Panal: columnas hexagonales en 3D, graves al centro y agudos en la orilla.
//! Cada golpe manda una ola del centro hacia afuera.

use super::spectrum::lift;
use super::*;

/// Distancia de la cámara, en radios del panal.
const CAMERA: f32 = 3.4;
/// Olas vivas como máximo.
const MAX_WAVES: usize = 6;

pub(super) struct Honeycomb {
    turn: f32,
    /// Radio y fuerza de cada ola.
    waves: Vec<(f32, f32)>,
}

impl Honeycomb {
    pub(super) fn new() -> Self {
        Self { turn: 0.0, waves: Vec::new() }
    }

    pub(super) fn clear(&mut self) {
        self.waves.clear();
    }
}

/// Una columna: centro ya girado (`z` hacia la cámara), alto, color y brillo.
struct Column {
    x: f32,
    z: f32,
    high: f32,
    rgb: [f32; 3],
    light: f32,
}

impl StageState {
    pub(super) fn honeycomb(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let (dt, kick) = (self.dt, self.kick);
        let level = f.analysis.level.clamp(0.0, 1.0);
        let comb = &mut self.honeycomb;
        comb.turn = (comb.turn + dt * cfg.honeycomb_spin * (0.14 + 0.30 * level)).rem_euclid(TAU);
        if f.analysis.beat && comb.waves.len() < MAX_WAVES {
            comb.waves.push((0.0, kick));
        }
        comb.waves.retain_mut(|(at, _)| {
            *at += 1.5 * dt;
            *at < 1.4
        });
        let (sin, cos) = comb.turn.sin_cos();

        let rings = cfg.honeycomb_rings.max(1) as i32;
        // El panal entero mide 1 de radio.
        let size = 1.0 / ((rings as f32 + 0.5) * 3.0_f32.sqrt());
        let tall = 0.62 * cfg.spectrum_height;
        let custom = palette::custom(cfg);
        let mut columns = Vec::with_capacity((1 + 3 * rings * (rings + 1)) as usize);
        for q in -rings..=rings {
            for r in (-rings).max(-q - rings)..=rings.min(-q + rings) {
                let ring = q.abs().max(r.abs()).max((q + r).abs()) as f32 / rings as f32;
                let x = size * 3.0_f32.sqrt() * (q as f32 + r as f32 * 0.5);
                let z = size * 1.5 * r as f32;
                // Alrededor de cada vuelta la nota va y viene un poco.
                let around = (z.atan2(x).abs() / PI) * 0.9 / rings as f32;
                let note = ring * (1.0 - 0.9 / rings as f32) + around;
                let v = lift(self.echo_at(note, 0.10 * ring) * f.sens());
                let away = (x * x + z * z).sqrt();
                let swell = |&(at, power): &(f32, f32)| {
                    let fade = (1.0 - at / 1.4).max(0.0);
                    power * fade * (-((away - at) * 6.5).powi(2)).exp()
                };
                let wave = self.honeycomb.waves.iter().map(swell).sum::<f32>().min(1.0);
                let wave = wave * cfg.honeycomb_wave;
                let light = (0.30 + 0.75 * v + 0.45 * wave.min(1.0)).min(1.25);
                let rgb = palette::paint(&custom, self.hue + 0.10 + 0.70 * ring);
                columns.push(Column {
                    x: x * cos - z * sin,
                    z: x * sin + z * cos,
                    high: 0.03 + tall * v + 0.20 * wave,
                    rgb: rgb.map(|c| c + (1.0 - c) * 0.30 * wave.min(1.0)),
                    light,
                });
            }
        }
        // Lo último que se dibuja tapa lo anterior: de lejos a cerca.
        columns.sort_by(|a, b| a.z.total_cmp(&b.z));

        let (down, level_view) = (0.40 + 0.98 * cfg.honeycomb_tilt).sin_cos();
        let (cx, cy) = f.center();
        // Desde arriba ocupa más alto: se aleja un poco para que quepa.
        let fit = 0.52 - 0.08 * cfg.honeycomb_tilt;
        let scale = (f.width * 0.42).min(f.height * fit) * CAMERA;
        // Baja un poco: las columnas crecen hacia arriba.
        let cy = cy + f.height * 0.02 * level_view;
        let project = |x: f32, y: f32, z: f32| {
            let near = CAMERA - (z * level_view + y * down);
            let k = scale / near.max(0.4);
            (cx + x * k, cy + (z * down - y * level_view) * k)
        };
        let radius = size * (1.0 - 0.8 * cfg.spectrum_gap);
        let corners: [(f32, f32); 6] = std::array::from_fn(|i| {
            let a = self.honeycomb.turn + (i as f32 + 0.5) * TAU / 6.0;
            (a.cos() * radius, a.sin() * radius)
        });
        for c in &columns {
            let at = |i: usize, shrink: f32, y: f32| {
                let (x, z) = corners[i % 6];
                project(c.x + x * shrink, y, c.z + z * shrink)
            };
            for i in 0..6 {
                let (a, b) = (corners[i], corners[(i + 1) % 6]);
                let normal = ((a.0 + b.0) / (2.0 * radius), (a.1 + b.1) / (2.0 * radius));
                let (px, pz) = (c.x + a.0, c.z + a.1);
                // Solo las caras que dan a la cámara.
                if normal.0 * -px + normal.1 * (CAMERA * level_view - pz) <= 0.0 {
                    continue;
                }
                let shade = 0.34 + 0.22 * (normal.0 * 0.8 + normal.1 * 0.6);
                let foot = scale_rgb(c.rgb, 0.12 * c.light);
                let edge = scale_rgb(c.rgb, shade * c.light);
                let (a0, b0) = (at(i, 1.0, 0.0), at(i + 1, 1.0, 0.0));
                let (a1, b1) = (at(i, 1.0, c.high), at(i + 1, 1.0, c.high));
                push_tri(out, a0, b0, b1, foot, foot, edge);
                push_tri(out, a0, b1, a1, foot, edge, edge);
            }
            // Tapa con la orilla encendida.
            let middle = project(c.x, c.high, c.z);
            let (fill, soft) = (scale_rgb(c.rgb, 0.78 * c.light), scale_rgb(c.rgb, 0.52 * c.light));
            let rim = scale_rgb(c.rgb.map(|v| v + (1.0 - v) * 0.25), 1.10 * c.light);
            for i in 0..6 {
                let (a, b) = (at(i, 1.0, c.high), at(i + 1, 1.0, c.high));
                let (ia, ib) = (at(i, 0.84, c.high), at(i + 1, 0.84, c.high));
                push_tri(out, middle, ia, ib, fill, soft, soft);
                push_tri(out, ia, a, b, rim, rim, rim);
                push_tri(out, ia, b, ib, rim, rim, rim);
            }
        }
        FeedbackParams::zeroed()
    }
}
