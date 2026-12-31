//! Rayos: relámpagos ramificados en cada golpe. Entre golpes la electricidad
//! chisporrotea con las notas, y los agudos sueltan chispas.

use super::*;

/// Segundos que tarda un rayo en llegar a la punta.
const STRIKE: f32 = 0.055;
const MAX_BOLTS: usize = 40;
/// Tramos por cuadro como máximo.
const MAX_PIECES: usize = 6000;

struct Piece {
    from: (f32, f32),
    to: (f32, f32),
    /// Lugar 0..1 a lo largo del rayo: por ahí llega la descarga.
    at: f32,
    wide: f32,
}

struct Bolt {
    pieces: Vec<Piece>,
    age: f32,
    span: f32,
    power: f32,
    hue: f32,
    seed: i32,
}

pub(super) struct Bolts {
    list: Vec<Bolt>,
    crackle: f32,
    count: i32,
    flash: f32,
}

impl Bolts {
    pub(super) fn new() -> Self {
        Self { list: Vec::new(), crackle: 0.0, count: 0, flash: 0.0 }
    }

    pub(super) fn clear(&mut self) {
        self.list.clear();
        self.flash = 0.0;
    }
}

impl StageState {
    /// Camino quebrado de `a` a `b`: cada mitad se desvía a un lado.
    fn zigzag(&mut self, a: (f32, f32), b: (f32, f32), jag: f32, steps: u32) -> Vec<(f32, f32)> {
        let mut path = vec![a, b];
        let mut sway = 0.22 * jag;
        for _ in 0..steps {
            let mut next = Vec::with_capacity(path.len() * 2);
            for pair in path.windows(2) {
                let (p, q) = (pair[0], pair[1]);
                let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                let shift = (self.random() - 0.5) * 2.0 * sway;
                let k = 0.5 + 0.18 * (self.random() - 0.5);
                next.push(p);
                next.push((p.0 + dx * k - dy * shift, p.1 + dy * k + dx * shift));
            }
            next.push(b);
            path = next;
            // Quiebres chicos casi tan marcados como los grandes.
            sway *= 0.93;
        }
        path
    }

    /// Rayo de `a` a `b` con sus ramas.
    fn bolt(&mut self, a: (f32, f32), b: (f32, f32), power: f32, span: f32, f: &Frame<'_>) {
        if self.bolts.list.len() >= MAX_BOLTS {
            self.bolts.list.remove(0);
        }
        let jag = f.cfg.bolts_jag;
        let mut pieces = Vec::new();
        // Tramos por ramificar: de, a, ancho, cuándo empieza y cuánto queda.
        let mut todo = vec![(a, b, 1.0_f32, 0.0_f32, 0_u32)];
        while let Some((a, b, wide, start, depth)) = todo.pop() {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = (dx * dx + dy * dy).sqrt();
            let steps = if long > 0.35 {
                6
            } else if long > 0.12 {
                5
            } else {
                4
            };
            let path = self.zigzag(a, b, jag, steps);
            let parts = (path.len() - 1) as f32;
            for (i, pair) in path.windows(2).enumerate() {
                let t = i as f32 / parts;
                pieces.push(Piece {
                    from: pair[0],
                    to: pair[1],
                    at: start + (1.0 - start) * t,
                    // Se adelgaza hacia la punta.
                    wide: wide * (1.0 - 0.55 * t),
                });
            }
            if depth >= 3 {
                continue;
            }
            let wish = f.cfg.bolts_branches as f32 * [1.0, 0.45, 0.25][depth as usize];
            let branches = (wish * power.min(1.0) + self.random()) as usize;
            for _ in 0..branches {
                let t = 0.08 + 0.78 * self.random();
                let from = path[(t * parts) as usize];
                let side = if self.random() < 0.5 { -1.0 } else { 1.0 };
                let (sin, cos) = (side * (0.30 + 0.75 * self.random())).sin_cos();
                let reach = (1.0 - t) * (0.35 + 0.55 * self.random());
                let to = (
                    from.0 + (dx * cos - dy * sin) * reach,
                    from.1 + (dx * sin + dy * cos) * reach,
                );
                todo.push((from, to, wide * 0.55, start + (1.0 - start) * t, depth + 1));
            }
        }
        self.bolts.count += 1;
        let hue = 0.10 * self.random();
        let seed = self.bolts.count;
        self.bolts.list.push(Bolt { pieces, age: 0.0, span, power, hue, seed });
    }

    /// De dónde a dónde cae un rayo según `bolts_origin`.
    fn strike(&mut self, origin: u32, aspect: f32, reach: f32) -> ((f32, f32), (f32, f32)) {
        let half = aspect * 0.5;
        match origin {
            1 => {
                let (sin, cos) = (self.random() * TAU).sin_cos();
                ((0.0, 0.0), (cos * half * reach, sin * 0.52 * reach))
            }
            2 => {
                let side = if self.random() < 0.5 { -1.0 } else { 1.0 };
                let (y, z) = (0.7 * (self.random() - 0.5), 0.8 * (self.random() - 0.5));
                ((-side * half * 1.02, y), (side * half * (2.04 * reach - 1.02), z))
            }
            _ => {
                let x = (self.random() - 0.5) * aspect * 0.8;
                let lean = (self.random() - 0.5) * 0.55 * reach;
                ((x, -0.53), (x + lean, -0.53 + 1.0 * reach))
            }
        }
    }

    pub(super) fn bolts(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let dt = self.dt;
        let aspect = f.width / f.height;
        let origin = cfg.bolts_origin;
        let level = f.analysis.level.clamp(0.0, 1.0);
        let treble = self.average(20, 32) * f.sens().min(3.0);
        self.since_launch += dt;

        if f.analysis.beat {
            let power = 0.55 + 0.45 * f.analysis.beat_strength.clamp(0.0, 1.0);
            // Desde el centro salen varios a la vez; en los demás, el más
            // fuerte trae a veces un gemelo.
            let twins = match origin {
                1 => 3 + (3.0 * power) as usize,
                _ => 1 + usize::from(self.random() < power - 0.45),
            };
            for i in 0..twins {
                let reach = if origin == 1 { 0.6 + 0.4 * self.random() } else { 1.0 };
                let (a, b) = self.strike(origin, aspect, reach);
                let part = if i == 0 { 1.0 } else { 0.7 };
                self.bolt(a, b, power * part, cfg.bolts_life, f);
            }
            self.bolts.flash = self.bolts.flash.max(power);
            self.since_launch = 0.0;
        } else if self.since_launch > 1.3 && level > 0.05 {
            // Música sin golpes marcados: igual cae uno de vez en cuando.
            let (a, b) = self.strike(origin, aspect, 0.8);
            self.bolt(a, b, 0.55, cfg.bolts_life, f);
            self.since_launch = 0.3 * self.random();
        }
        // Descargas débiles y cortas que siguen a una nota cada una.
        self.bolts.crackle += dt * (6.0 + 22.0 * level);
        while self.bolts.crackle >= 1.0 {
            self.bolts.crackle -= 1.0;
            let u = self.random();
            let e = (self.echo_soft(u, 0.0) * f.sens()).min(1.2);
            if e > 0.12 {
                let reach = 0.12 + 0.42 * e * self.random();
                let (a, b) = self.strike(origin, aspect, reach);
                self.bolt(a, b, 0.10 + 0.28 * e, 0.10, f);
            }
        }

        let gravity = 0.9;
        self.sparks.retain_mut(|s| {
            s.life -= s.decay * dt;
            s.vy += gravity * dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            if s.y > 0.49 && s.vy > 0.0 {
                // Rebotan en el piso.
                s.y = 0.49;
                s.vy *= -0.45;
                s.vx *= 0.7;
            }
            s.life > 0.0
        });
        let mut list = std::mem::take(&mut self.bolts.list);
        list.retain_mut(|b| {
            b.age += dt;
            b.age < STRIKE + b.span
        });
        // Las chispas salen de los rayos encendidos.
        for b in &list {
            if cfg.bolts_sparks < 0.01 || b.pieces.is_empty() || b.power < 0.3 {
                continue;
            }
            let fade = 1.0 - (b.age / (STRIKE + b.span)).min(1.0);
            let wish = dt * cfg.bolts_sparks * fade * b.power * (60.0 + 900.0 * treble);
            for _ in 0..(wish + self.random()) as usize {
                if self.sparks.len() >= MAX_SPARKS / 2 {
                    break;
                }
                let pick = &b.pieces[(self.random() * b.pieces.len() as f32) as usize];
                let (at, x, y) = (pick.to, pick.to.0 - pick.from.0, pick.to.1 - pick.from.1);
                let (sin, cos) = (self.random() * TAU).sin_cos();
                let fast = 0.10 + 0.40 * self.random();
                let spark = Spark {
                    x: at.0,
                    y: at.1,
                    vx: cos * fast + x * 3.0,
                    vy: sin * fast + y * 3.0 - 0.12,
                    life: 1.0,
                    decay: 0.8 + 1.4 * self.random(),
                    hue: b.hue,
                    crackle: false,
                };
                self.sparks.push(spark);
            }
        }

        let custom = palette::custom(cfg);
        let drift = self.drift();
        let paint = |t: f32| match &custom {
            Some(colors) => palette::cycle3(colors, self.hue + t),
            // De azul eléctrico a violeta.
            None => hsl_to_rgb(0.62 + t + drift, 1.0, 0.62),
        };
        let (cx, cy) = f.center();
        let h = f.height;
        let to_px = |p: (f32, f32)| (cx + p.0 * h, cy + p.1 * h);

        // El cielo se ilumina con cada rayo y respira con los graves.
        self.bolts.flash *= (-dt * 6.5).exp();
        let sky = 0.80 * self.bolts.flash * self.bolts.flash + 0.08 * self.average(0, 4);
        let (glow, dark) = (scale_rgb(paint(0.05), 0.30 * sky), scale_rgb(paint(0.10), 0.03 * sky));
        let w = f.width;
        if origin == 1 {
            const SIDES: usize = 40;
            let edge = |k: usize| {
                let (sin, cos) = (k as f32 / SIDES as f32 * TAU).sin_cos();
                (cx + cos * h * 0.8, cy + sin * h * 0.8)
            };
            let none = [0.0, 0.0, 0.0, 1.0];
            for k in 0..SIDES {
                push_tri(out, (cx, cy), edge(k), edge(k + 1), glow, none, none);
            }
        } else {
            // De lado a lado la luz viene de las dos orillas.
            let sky = if origin == 0 { [glow, glow, dark, dark] } else { [glow, dark, dark, glow] };
            let mut wash = |x0: f32, x1: f32, c: [[f32; 4]; 4]| {
                push_tri(out, (x0, 0.0), (x1, 0.0), (x1, h), c[0], c[1], c[2]);
                push_tri(out, (x0, 0.0), (x1, h), (x0, h), c[0], c[2], c[3]);
            };
            wash(0.0, w * 0.5, sky);
            wash(w, w * 0.5, sky);
        }

        let base = (cfg.line_width * f.ppp * 0.5).max(0.5) * (h / f.ppp / 900.0).max(0.6);
        let tick = (f.time * 24.0) as i32;
        // Primero el halo de color y encima el núcleo casi blanco.
        for core in [false, true] {
            let mut drawn = 0;
            for b in list.iter().rev() {
                let reach = b.age / STRIKE;
                let rest = (b.age - STRIKE).max(0.0) / b.span.max(0.01);
                // Parpadea mientras se apaga, como un rayo de verdad.
                let flicker = 0.55 + 0.75 * hash(tick, b.seed);
                let k = b.power * (-3.2 * rest).exp() * if rest > 0.0 { flicker } else { 1.0 };
                if k < 0.015 {
                    continue;
                }
                let rgb = paint(b.hue);
                for (i, p) in b.pieces.iter().enumerate() {
                    if p.at > reach || drawn >= MAX_PIECES {
                        continue;
                    }
                    drawn += 1;
                    // Tiembla un poco: el aire caliente mueve la descarga.
                    let shake = |i: usize| {
                        let i = i as i32 + b.seed * 131;
                        let k = 0.004 * cfg.bolts_jag * rest.min(1.0);
                        ((hash(i, tick) - 0.5) * k, (hash(i, tick + 9999) - 0.5) * k)
                    };
                    let (s, t) = (shake(i), shake(i + 1));
                    let from = to_px((p.from.0 + s.0, p.from.1 + s.1));
                    let to = to_px((p.to.0 + t.0, p.to.1 + t.1));
                    let wide = base * p.wide * (0.35 + 0.9 * b.power);
                    let thin = 0.35 + 0.65 * p.wide;
                    if core {
                        let c = scale_rgb(rgb.map(|c| c + (1.0 - c) * 0.75), 2.4 * k * thin);
                        push_segment(out, from, to, c, c, wide);
                    } else {
                        let c = scale_rgb(rgb, 0.55 * k * thin);
                        push_segment(out, from, to, c, c, wide * 2.6);
                    }
                }
            }
        }
        self.bolts.list = list;

        let dot = base * 0.55;
        for s in &self.sparks {
            let hot = ((s.life - 0.6) * 2.5).clamp(0.0, 1.0);
            let c = scale_rgb(paint(s.hue - 0.05).map(|c| c + (1.0 - c) * hot), 2.6 * s.life);
            let tail = to_px((s.x - s.vx * 0.012, s.y - s.vy * 0.012));
            push_segment(out, tail, to_px((s.x, s.y)), c, c, dot);
        }
        self.trail(remap_trail(cfg.fx_trail, 0.30, 0.90), 1.7)
    }
}
