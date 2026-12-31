//! Espirógrafo: una curva de engranes o de péndulos que se dibuja en vivo. El
//! golpe la transforma en otra.

use super::*;

/// Puntos de cada trazo.
const POINTS: usize = 1500;
/// Trazos de la figura; `spirograph_offset` los separa.
const COPIES: usize = 6;
/// Segundos mínimos entre dos cambios de figura.
const HOLD: f32 = 1.8;

/// Una curva cerrada; `u` de 0 a 1 la recorre entera.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Curve {
    pendulum: bool,
    /// Pétalos (engranes) o vueltas del péndulo chico.
    petals: u32,
    /// Vueltas que tarda en cerrar.
    turns: u32,
    ratio: f32,
}

impl Curve {
    /// Punto en `u`, dentro de un radio de 1.
    fn at(&self, u: f32, ratio: f32) -> (f32, f32) {
        let a = u * TAU;
        if self.pendulum {
            // Dos péndulos por eje: el grande hace la figura y el chico la
            // borda.
            let (big, small) = (self.turns as f32, self.petals as f32);
            let size = 1.0 / (1.0 + 0.5 * ratio);
            let x = (big * a).sin() + 0.5 * ratio * (small * a + 0.6).sin();
            let y = ((big + 1.0) * a + 0.5 * PI).sin() + 0.5 * ratio * ((small + 1.0) * a).sin();
            return (x * size * 0.92, y * size * 0.92);
        }
        // Engrane de radio `r` que rueda dentro de uno de radio 1.
        let r = self.turns as f32 / self.petals as f32;
        let theta = a * self.turns as f32;
        let inner = theta * (1.0 - r) / r;
        let pen = ratio * r;
        let size = 1.0 / (1.0 - r + pen);
        (
            ((1.0 - r) * theta.cos() + pen * inner.cos()) * size,
            ((1.0 - r) * theta.sin() - pen * inner.sin()) * size,
        )
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

pub(super) struct Spirograph {
    from: Curve,
    to: Curve,
    /// Ajustes con los que se armó `to`: si cambian, la figura los sigue.
    made: Option<(u32, u32, f32)>,
    mix: f32,
    age: f32,
    /// Vueltas que lleva la punta.
    head: f32,
    turn: f32,
}

impl Spirograph {
    pub(super) fn new() -> Self {
        let curve = Curve { pendulum: false, petals: 9, turns: 4, ratio: 1.0 };
        Self { from: curve, to: curve, made: None, mix: 1.0, age: 0.0, head: 0.0, turn: 0.0 }
    }

    pub(super) fn clear(&mut self) {
        self.made = None;
        self.head = 0.0;
    }
}

impl StageState {
    /// Figura nueva cerca de los ajustes; `free` es cuánto puede alejarse.
    fn next_curve(&mut self, f: &Frame<'_>, free: f32) -> Curve {
        let cfg = f.cfg;
        let shift = ((self.random() * 2.0 - 1.0) * 4.0 * free).round();
        let petals = (cfg.spirograph_petals as f32 + shift).clamp(2.0, 26.0) as u32;
        let ratio = cfg.spirograph_ratio * (1.0 + free * (self.random() - 0.5));
        let pendulum = cfg.spirograph_figure == 1;
        let turns = if pendulum {
            2 + (self.random() * 3.0 * free) as u32
        } else {
            // El engrane chico da vueltas enteras y sin divisor común con los
            // pétalos, o la figura saldría con menos.
            let first = ((petals as f32 * (0.42 + 0.36 * free * (self.random() - 0.5))) as u32)
                .clamp(1, petals - 1);
            (first..petals).find(|&t| gcd(petals, t) == 1).unwrap_or(1)
        };
        Curve { pendulum, petals, turns, ratio }
    }

    pub(super) fn spirograph(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let dt = self.dt;
        let level = f.analysis.level.clamp(0.0, 1.0);
        let sens = f.sens();
        self.spirograph.age += dt;

        let made = (cfg.spirograph_figure, cfg.spirograph_petals, cfg.spirograph_ratio);
        let moved = self.spirograph.made != Some(made);
        let beat = cfg.spirograph_change && f.analysis.beat && self.spirograph.age > HOLD;
        if moved || beat {
            let next = self.next_curve(f, if beat && !moved { 1.0 } else { 0.0 });
            let s = &mut self.spirograph;
            // Entrando a la escena no hay de dónde transformarse.
            s.from = if s.made.is_none() { next } else { s.to };
            s.mix = if s.made.is_none() { 1.0 } else { 0.0 };
            s.to = next;
            s.made = Some(made);
            s.age = 0.0;
        }
        let s = &mut self.spirograph;
        s.mix = (s.mix + dt / 0.9).min(1.0);
        // La primera pasada siempre se completa: con velocidad 0 queda la figura
        // entera y quieta, no una pantalla vacía.
        let whole = 1.0 + COPIES as f32 * 0.04;
        let pace = cfg.spirograph_speed.max(if s.head < whole { 0.8 } else { 0.0 });
        s.head += dt * pace * (0.10 + 0.22 * level + 0.25 * self.kick);
        s.turn = (s.turn + dt * cfg.spirograph_speed * (0.06 + 0.10 * level)).rem_euclid(TAU);
        let (from, to, head, turn) = (s.from, s.to, s.head, s.turn);
        let mix = s.mix * s.mix * (3.0 - 2.0 * s.mix);

        let bands = self.swell();
        let bass = self.average(0, 4);
        let scale = f.min_dim() * 0.42 * (1.0 + 0.07 * sens * bass + 0.05 * self.kick);
        let (cx, cy) = f.center();
        let custom = palette::custom(cfg);
        let half = (cfg.line_width * f.ppp * 0.5).max(0.5);
        let copies = if cfg.spirograph_offset < 0.01 { 1 } else { COPIES };
        for copy in (0..copies).rev() {
            let away = copy as f32 * cfg.spirograph_offset;
            let size = scale * (1.0 - 0.085 * away);
            let (sin, cos) = (turn + 0.055 * away).sin_cos();
            let point = |i: usize| {
                let u = i as f32 / POINTS as f32;
                let a = from.at(u, from.ratio * (1.0 - 0.10 * away));
                let b = to.at(u, to.ratio * (1.0 - 0.10 * away));
                let (x, y) = (a.0 + (b.0 - a.0) * mix, a.1 + (b.1 - a.1) * mix);
                // Las bandas abren la curva: graves al centro, agudos afuera.
                let r = (x * x + y * y).sqrt().min(1.0);
                let band = pick(&bands, r);
                let push = size * (1.0 + 0.16 * sens.min(3.0) * band * r);
                // Qué tanto hace que pasó la punta por aquí.
                let behind = (head - u - copy as f32 * 0.04).rem_euclid(1.0);
                let drawn = u + copy as f32 * 0.04 < head;
                let glow = (-behind * 5.0).exp() + 2.2 * (-behind * 90.0).exp();
                let k = if drawn { 0.24 + 0.95 * glow + 0.7 * band } else { 0.0 };
                let tone = self.hue + 0.38 * r + 0.05 * copy as f32 + 0.30 * u;
                let rgb = palette::paint(&custom, tone);
                let color = scale_rgb(rgb, k * (1.0 - 0.10 * copy as f32));
                ((cx + (x * cos - y * sin) * push, cy + (x * sin + y * cos) * push), color, drawn)
            };
            let mut last = point(0);
            for i in 1..=POINTS {
                let next = point(i);
                if last.2 && next.2 {
                    push_segment(out, last.0, next.0, last.1, next.1, half);
                }
                last = next;
            }
        }
        self.trail(remap_trail(cfg.fx_trail, 0.45, 0.955), 1.5)
    }
}
