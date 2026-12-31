//! Stay True dibujado con su contorno, como cuando cae una gota en el agua.
//!
//! - Ondas: anillos con la silueta del logo que salen de él y vibran con el
//!   sonido, como los de la escena Anillo.
//! - Contorno: contornos anidados que nacen adentro del logo y crecen hasta su
//!   orilla.
//!
//! Los anillos son curvas de nivel de la distancia a la orilla, que se calcula
//! una sola vez.

use std::sync::LazyLock;

use super::logo::{self, BOARD, SYMBOL, WEDGE, WEDGE_IN, WEDGE_OUT};
use super::staytrue::{Place, colors};
use super::*;

type Point = (f32, f32);

/// Hasta dónde llegan los anillos fuera del logo y cuánto los separa.
const REACH: f32 = 300.0;
const GAP: f32 = 17.0;
/// Celda de la rejilla de afuera y de la de adentro de las letras.
const COARSE: f32 = 5.0;
const FINE: f32 = 1.6;
/// Separación de los contornos dentro de las letras y cuántos caben.
const INSET: f32 = 5.0;
const INSETS: usize = 4;
/// Contornos anidados del símbolo: de la cuña a la orilla de las tablas.
const NESTED: usize = 9;
/// Parte del camino en la que un contorno todavía es la cuña.
const KEY_PART: f32 = 0.45;
/// Puntos con los que se resume la onda: más se verían como ruido.
const WAVE: usize = 160;
/// Lo que avanza el sonido por el logo en un segundo.
const PACE: f32 = 620.0;

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix_point(a: Point, b: Point, t: f32) -> Point {
    (mix(a.0, b.0, t), mix(a.1, b.1, t))
}

/// Trozo corto de una orilla: sus extremos y hacia dónde queda afuera en cada
/// uno.
struct Edge {
    ends: [Point; 2],
    out: [Point; 2],
}

/// Orilla de un polígono en trozos cortos. `way` es 1 si su derecha es afuera
/// al recorrerlo y -1 si es la izquierda.
fn edges(shape: &[Point], way: f32) -> Vec<Edge> {
    const LONGEST: f32 = 4.0;
    let n = shape.len();
    let normal = |i: usize| {
        let (a, b) = (shape[i % n], shape[(i + 1) % n]);
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let len = x.hypot(y).max(1e-3);
        (y / len * way, -x / len * way)
    };
    let corner = |i: usize| {
        let (a, b) = (normal(i + n - 1), normal(i));
        let (x, y) = (a.0 + b.0, a.1 + b.1);
        let len = x.hypot(y).max(0.5);
        (x / len, y / len)
    };
    let mut pieces = Vec::new();
    for i in 0..n {
        let (a, b) = (shape[i], shape[(i + 1) % n]);
        let (from, to) = (corner(i), corner(i + 1));
        let count = ((b.0 - a.0).hypot(b.1 - a.1) / LONGEST).ceil().max(1.0) as usize;
        for k in 0..count {
            let (t0, t1) = (k as f32 / count as f32, (k + 1) as f32 / count as f32);
            pieces.push(Edge {
                ends: [mix_point(a, b, t0), mix_point(a, b, t1)],
                out: [mix_point(from, to, t0), mix_point(from, to, t1)],
            });
        }
    }
    pieces
}

/// Doble del área con signo.
fn turned(shape: &[Point]) -> f32 {
    let next = shape.iter().cycle().skip(1);
    shape.iter().zip(next).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum()
}

/// Orilla del nombre. No lleva los trazos que quedan dentro de otra letra.
static NAME: LazyLock<Vec<Edge>> = LazyLock::new(|| {
    let way = logo::CONTOURS.iter().map(|c| turned(c)).sum::<f32>().signum();
    let inside = |p: Point| logo::spans(p.1, false).iter().any(|s| s.0 < p.0 && p.0 < s.1);
    let mut pieces: Vec<Edge> = logo::CONTOURS.iter().flat_map(|c| edges(c, way)).collect();
    pieces.retain(|e| {
        let p = mix_point(e.ends[0], e.ends[1], 0.5);
        let n = mix_point(e.out[0], e.out[1], 0.5);
        !inside((p.0 + n.0 * 0.5, p.1 + n.1 * 0.5))
    });
    pieces
});

/// Media tabla derecha y la cuña entera, con el centro del símbolo en 0.
static PLANK: LazyLock<Vec<Edge>> =
    LazyLock::new(|| edges(&[(0.0, -BOARD), (BOARD, -BOARD), (BOARD, BOARD), (0.0, BOARD)], 1.0));
static KEY: LazyLock<Vec<Edge>> = LazyLock::new(|| {
    let (w, i, o) = (WEDGE, WEDGE_IN, WEDGE_OUT);
    edges(&[(-w, -o), (0.0, -i), (w, -o), (w, o), (0.0, i), (-w, o)], 1.0)
});

/// Distancia de cada punto de una rejilla a la orilla; negativa adentro.
struct Field {
    from: Point,
    step: f32,
    cols: usize,
    rows: usize,
    far: Vec<f32>,
}

impl Field {
    /// Distancia al nombre en el rectángulo `from`..`to`.
    fn name(from: Point, to: Point, step: f32) -> Self {
        let cols = ((to.0 - from.0) / step).ceil() as usize + 1;
        let rows = ((to.1 - from.1) / step).ceil() as usize + 1;
        let at = |i: usize, j: usize| (from.0 + i as f32 * step, from.1 + j as f32 * step);
        let away = |p: Point, e: &Edge| {
            let [a, b] = e.ends;
            let (x, y) = (b.0 - a.0, b.1 - a.1);
            let t = ((p.0 - a.0) * x + (p.1 - a.1) * y) / (x * x + y * y).max(1e-6);
            let near = mix_point(a, b, t.clamp(0.0, 1.0));
            (p.0 - near.0).hypot(p.1 - near.1)
        };
        // Cada punto recuerda su trozo más cercano y se lo pasa a sus vecinos.
        let mut best = vec![(f32::MAX, usize::MAX); cols * rows];
        for (k, e) in NAME.iter().enumerate() {
            let cell = |v: f32, o: f32, top: usize| (((v - o) / step).max(0.0) as usize).min(top);
            let [a, b] = e.ends;
            let (i0, i1) =
                (cell(a.0.min(b.0), from.0, cols - 1), cell(a.0.max(b.0), from.0, cols - 1));
            let (j0, j1) =
                (cell(a.1.min(b.1), from.1, rows - 1), cell(a.1.max(b.1), from.1, rows - 1));
            for j in j0..=(j1 + 1).min(rows - 1) {
                for i in i0..=(i1 + 1).min(cols - 1) {
                    let d = away(at(i, j), e);
                    if d < best[j * cols + i].0 {
                        best[j * cols + i] = (d, k);
                    }
                }
            }
        }
        let mut ask = |i: usize, j: usize, di: isize, dj: isize| {
            let (Some(x), Some(y)) = (i.checked_add_signed(di), j.checked_add_signed(dj)) else {
                return;
            };
            if x >= cols || y >= rows {
                return;
            }
            let k = best[y * cols + x].1;
            if k != usize::MAX && k != best[j * cols + i].1 {
                let d = away(at(i, j), &NAME[k]);
                if d < best[j * cols + i].0 {
                    best[j * cols + i] = (d, k);
                }
            }
        };
        for _ in 0..2 {
            for j in 0..rows {
                for i in 0..cols {
                    for (di, dj) in [(-1, 0), (-1, -1), (0, -1), (1, -1)] {
                        ask(i, j, di, dj);
                    }
                }
                for i in (0..cols).rev() {
                    ask(i, j, 1, 0);
                }
            }
            for j in (0..rows).rev() {
                for i in (0..cols).rev() {
                    for (di, dj) in [(1, 0), (1, 1), (0, 1), (-1, 1)] {
                        ask(i, j, di, dj);
                    }
                }
                for i in 0..cols {
                    ask(i, j, -1, 0);
                }
            }
        }
        let mut far: Vec<f32> = best.into_iter().map(|b| b.0).collect();
        for j in 0..rows {
            for (a, b) in logo::spans(at(0, j).1, false) {
                for i in 0..cols {
                    let x = at(i, j).0;
                    if a < x && x < b {
                        far[j * cols + i] *= -1.0;
                    }
                }
            }
        }
        Self { from, step, cols, rows, far }
    }

    fn at(&self, i: usize, j: usize) -> Point {
        (self.from.0 + i as f32 * self.step, self.from.1 + j as f32 * self.step)
    }

    /// Las cuatro esquinas de una celda, en orden, y su valor en `values`.
    fn cell(&self, values: &[f32], i: usize, j: usize) -> [(Point, f32); 4] {
        [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
            .map(|(i, j)| (self.at(i, j), values[j * self.cols + i]))
    }
}

/// Distancia a todo el logo, de su orilla hacia afuera.
static OUTSIDE: LazyLock<Field> = LazyLock::new(|| {
    let (x, y) = (logo::HALF.0 + REACH, logo::HALF.1 + REACH);
    let mut field = Field::name((-x, -y), (x, y), COARSE);
    for j in 0..field.rows {
        for i in 0..field.cols {
            let p = field.at(i, j);
            let (x, y) = ((p.0 - SYMBOL.0).abs() - BOARD, (p.1 - SYMBOL.1).abs() - BOARD);
            let square = x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0);
            let far = &mut field.far[j * field.cols + i];
            *far = far.min(square);
        }
    }
    field
});

/// Celdas de adentro de las letras.
static INSIDE: LazyLock<Vec<[(Point, f32); 4]>> = LazyLock::new(|| {
    let (x, y) = logo::HALF;
    let field = Field::name((-x - 2.0, 0.0), (x + 2.0, y + 2.0), FINE);
    let cells = (0..field.rows - 1).flat_map(|j| (0..field.cols - 1).map(move |i| (i, j)));
    cells
        .map(|(i, j)| field.cell(&field.far, i, j))
        .filter(|cell| cell.iter().any(|c| c.1 < -0.5 * INSET))
        .collect()
});

/// Dónde se juntan dos orillas la distancia deja de crecer y sus curvas se
/// rompen en puntos sueltos: ahí se apagan. Va de 0 a 1.
fn steady(cell: &[(Point, f32); 4], step: f32) -> f32 {
    let slope = |a: usize, b: usize, c: usize, d: usize| {
        (cell[a].1 + cell[b].1 - cell[c].1 - cell[d].1) / (2.0 * step)
    };
    let steep = slope(1, 2, 0, 3).hypot(slope(2, 3, 0, 1));
    ((steep - 0.35) / 0.35).clamp(0.0, 1.0)
}

/// Tramos de la curva de nivel `level` dentro de una celda.
fn level_lines(cell: &[(Point, f32); 4], level: f32, mut line: impl FnMut(Point, Point)) {
    let mut cuts = [(0.0, 0.0); 4];
    let mut count = 0;
    for i in 0..4 {
        let ((p, a), (q, b)) = (cell[i], cell[(i + 1) % 4]);
        if (a < level) != (b < level) {
            cuts[count] = mix_point(p, q, (level - a) / (b - a));
            count += 1;
        }
    }
    for [a, b] in cuts[..count].as_chunks().0 {
        line(*a, *b);
    }
}

/// Memoria que se reutiliza de un cuadro a otro.
#[derive(Default)]
pub(super) struct Ripples {
    /// Cuánto lleva recorrido cada anillo hacia el que sigue, de 0 a 1.
    flow: f32,
    heights: Vec<f32>,
}

impl Ripples {
    /// `pace` es la velocidad de la escena, ya con el golpe.
    pub(super) fn advance(&mut self, pace: f32, dt: f32) {
        self.flow = (self.flow + dt * pace * 1.6).rem_euclid(1.0);
    }
}

impl StageState {
    /// Fuerza con la que pasa el golpe a `far` del centro de la cuña: sale de
    /// ahí y recorre el logo.
    fn drop_at(&self, far: f32, speed: f32) -> f32 {
        self.staytrue.flap_at(far / (PACE * speed.max(0.2))).max(0.0)
    }

    /// Anillos de sonido con el contorno del logo.
    pub(super) fn logo_rings(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>, place: &Place) {
        /// Escalones en los que se resume el sonido de cerca a lejos.
        const SHELLS: usize = 48;
        let cfg = f.cfg;
        let sens = f.sens().min(4.0);
        let force = cfg.staytrue_waves;
        let [left, right, key, name] = colors(cfg);
        let half = (cfg.line_width * f.ppp * 0.5).max(0.5);
        let wave = smooth_wave(&f.analysis.waveform);
        // La onda va y vuelve alrededor del logo: cierra sin costura.
        let shake = |p: Point, k: f32| {
            let turn = (p.1 / logo::HALF.1).atan2(p.0 / logo::HALF.0) / TAU + 0.5;
            let x = ((1.0 - (2.0 * turn - 1.0).abs()) * 0.5 + 0.25 * k) * (WAVE - 2) as f32;
            let i = (x as usize).min(WAVE - 2);
            mix(wave[i], wave[i + 1], x - i as f32)
        };
        // Graves junto al logo y agudos lejos, cada uno con lo que sonaba
        // cuando salió.
        let shells: [(f32, f32); SHELLS + 1] = std::array::from_fn(|i| {
            let k = i as f32 / SHELLS as f32;
            let age = k * 0.9 / cfg.staytrue_speed.max(0.2);
            ((self.echo_soft(0.04 + 0.60 * k, age) * sens).min(1.6), self.staytrue.flap_at(age))
        });
        let shell = |far: f32| {
            let x = (far / REACH).clamp(0.0, 1.0) * SHELLS as f32;
            let i = (x as usize).min(SHELLS - 1);
            let (a, b, t) = (shells[i], shells[i + 1], x - i as f32);
            (mix(a.0, b.0, t), mix(a.1, b.1, t))
        };

        if force > 0.01 {
            let field = &*OUTSIDE;
            let mut heights = std::mem::take(&mut self.staytrue.ripples.heights);
            heights.clear();
            heights.extend(field.far.iter().enumerate().map(|(n, &far)| {
                if !(0.0..REACH + GAP).contains(&far) {
                    return far;
                }
                let (loud, flap) = shell(far);
                let p = field.at(n % field.cols, n / field.cols);
                let swing = shake(p, far / REACH) * sens * (1.4 + 7.0 * loud) + 0.6 * flap;
                // Pegado al logo no se mueve, para no meterse en él.
                far - GAP * (swing * force).clamp(-0.9, 0.9) * (far / GAP).min(1.0)
            }));
            // Solo lo que se ve.
            let seen = |half: f32, at: f32, step: f32, count: usize| {
                let edge = half / place.unit;
                let from = ((-edge - at) / step).floor().max(0.0) as usize;
                from..(((edge - at) / step).ceil().max(0.0) as usize).min(count - 1)
            };
            let rows = seen(f.height * 0.5, field.from.1, field.step, field.rows);
            let cols = seen(f.width * 0.5, field.from.0, field.step, field.cols);
            let flow = self.staytrue.ripples.flow;
            // Lugar que se guarda para el logo, que va encima.
            let own = (NAME.len() + 2 * PLANK.len() + KEY.len()) * 6;
            let room = MAX_VERTICES - own - 24;
            for j in rows {
                for i in cols.clone() {
                    let cell = field.cell(&heights, i, j);
                    let low = cell.iter().map(|c| c.1).fold(f32::MAX, f32::min);
                    let high = cell.iter().map(|c| c.1).fold(f32::MIN, f32::max);
                    let clear = steady(&cell, field.step);
                    if clear <= 0.0 {
                        continue;
                    }
                    let mut ring = (low / GAP - flow).ceil().max(0.0);
                    while (ring + flow) * GAP <= high.min(REACH) && out.len() < room {
                        let level = (ring + flow) * GAP;
                        let k = level / REACH;
                        let (loud, flap) = shell(level);
                        // Nacen y se van poco a poco.
                        let fade = (level / GAP).min(1.0) * (1.0 - k).powf(0.7) * clear;
                        let light = (0.30 + 1.3 * loud + 1.1 * flap.max(0.0)) * fade;
                        let side = (cell[0].0.0 / 90.0 * 0.5 + 0.5).clamp(0.0, 1.0);
                        let rgb = std::array::from_fn(|c| mix(left[c], right[c], side));
                        let color = scale_rgb(rgb, light * force.min(1.3) * 1.9);
                        let wide = half * (0.55 + 0.6 * loud.min(1.0));
                        level_lines(&cell, level, |a, b| {
                            let (a, b) = (place.put(a.0, a.1), place.put(b.0, b.1));
                            push_segment(out, a, b, color, color, wide.max(0.5));
                        });
                        ring += 1.0;
                    }
                }
            }
            self.staytrue.ripples.heights = heights;
        }

        // El logo: la misma onda recorre su orilla.
        let (loud, _) = shell(0.0);
        let amp = 14.0 * force * sens * (0.35 + 1.1 * loud);
        let push = |p: Point, n: Point| {
            let d = (shake(p, 0.0) * amp).clamp(-3.6, 3.6);
            (p.0 + n.0 * d, p.1 + n.1 * d)
        };
        let split = self.split();
        for (side, rgb) in [(-1.0_f32, left), (1.0, right)] {
            let color = scale_rgb(rgb, 2.0 + 0.6 * loud);
            for edge in PLANK.iter() {
                let [a, b] = [0, 1].map(|i| {
                    let (p, n) = (edge.ends[i], edge.out[i]);
                    let p = (SYMBOL.0 + side * (p.0 + split), SYMBOL.1 + p.1);
                    let p = push(p, (side * n.0, n.1));
                    place.put(p.0, p.1)
                });
                push_segment(out, a, b, color, color, half);
            }
        }
        let angle = self.staytrue.wing * 0.80;
        let color = scale_rgb(key, 1.5);
        for edge in KEY.iter() {
            let [a, b] = [0, 1].map(|i| {
                let p = push(edge.ends[i], edge.out[i]);
                place.key(p, 1.0, angle)
            });
            push_segment(out, a, b, color, color, half);
        }
        for edge in NAME.iter() {
            let [a, b] = [0, 1].map(|i| {
                let p = push(edge.ends[i], edge.out[i]);
                let light = 1.5 + 0.9 * self.drop_at(reach_of(p), cfg.staytrue_speed);
                (place.put(p.0, p.1), scale_rgb(name, light))
            });
            push_segment(out, a.0, b.0, a.1, b.1, half);
        }
    }

    /// Contornos anidados que nacen adentro del logo y crecen hasta su orilla.
    pub(super) fn logo_nested(&self, out: &mut Vec<Vertex>, f: &Frame<'_>, place: &Place) {
        /// Pasos del canto de cada contorno, que ondula con el sonido.
        const SIDE: usize = 16;
        let cfg = f.cfg;
        let sens = f.sens().min(4.0);
        let speed = cfg.staytrue_speed;
        let [left, right, key, name] = colors(cfg);
        let half = (cfg.line_width * f.ppp * 0.5).max(0.5);
        let thin = (half * 0.72).max(0.5);
        let flow = self.staytrue.ripples.flow;
        let angle = self.staytrue.wing * 0.80;
        let split = self.split();
        let bulge = (0.16 * sens).min(0.5);
        // Entre golpes queda una luz tenue que sigue al volumen.
        let light = |far: f32| {
            let age = far / (PACE * speed.max(0.2));
            let e = (self.echo_soft(0.05, age) * sens).min(1.2);
            0.22 + 0.45 * e + 1.5 * self.drop_at(far, speed)
        };

        // Contorno del símbolo: `t` 0 en el centro de la cuña y 1 en la orilla
        // de las tablas; en medio, la cuña se va haciendo cuadrada.
        let mut symbol = |t: f32, edge: Option<f32>| {
            let far = t * BOARD;
            let age = far / (PACE * speed.max(0.2));
            let wedge = t <= KEY_PART;
            let grow = (t / KEY_PART).min(1.0);
            let m = ((t - KEY_PART) / (1.0 - KEY_PART)).clamp(0.0, 1.0);
            let (x, inner) = (mix(WEDGE, BOARD, m), mix(WEDGE_IN, BOARD, m));
            let outer = mix(WEDGE_OUT, BOARD, m);
            let (c, line) = match edge {
                Some(light) => (light, half),
                // Nacen y llegan a la orilla sin saltos.
                None => (light(far) * (t * 8.0).min(1.0), thin),
            };
            for (side, rgb) in [(-1.0_f32, left), (1.0, right)] {
                let c = scale_rgb(if wedge { key } else { rgb }, if wedge { c } else { c * 1.5 });
                let put = |p: Point| {
                    if wedge {
                        place.key((side * p.0, p.1), grow, angle)
                    } else {
                        let p = (side * (p.0 + split * m), p.1);
                        place.put(SYMBOL.0 + p.0, SYMBOL.1 + p.1)
                    }
                };
                // La orilla de las tablas va derecha.
                let soft = bulge * (1.0 - m);
                let rim = |i: usize| {
                    let v = i as f32 / SIDE as f32 * 2.0 - 1.0;
                    put((x * (1.0 + soft * self.rim(v, age)), v * outer))
                };
                let mut last = put((0.0, -inner));
                for i in 0..=SIDE {
                    let next = rim(i);
                    push_segment(out, last, next, c, c, line);
                    last = next;
                }
                push_segment(out, last, put((0.0, inner)), c, c, line);
                if !wedge && edge.is_some() {
                    push_segment(out, put((0.0, inner)), put((0.0, -inner)), c, c, line);
                }
            }
        };
        for n in 0..NESTED {
            symbol((n as f32 + flow) / NESTED as f32, None);
        }
        symbol(1.0, Some(0.95));
        symbol(KEY_PART, Some(0.95));

        let mut line = |a: Point, b: Point, light: [f32; 2], wide: f32| {
            let [a, b] = [a, b].map(|p| self.name_point(f, place, p));
            push_segment(out, a, b, scale_rgb(name, light[0]), scale_rgb(name, light[1]), wide);
        };
        for cell in INSIDE.iter() {
            let depth = -cell.iter().map(|c| c.1).fold(f32::MAX, f32::min);
            let clear = steady(cell, FINE);
            if clear <= 0.0 {
                continue;
            }
            for n in 0..INSETS {
                let level = (n as f32 + 1.0 - flow) * INSET;
                if level > depth {
                    break;
                }
                level_lines(cell, -level, |a, b| {
                    let c = light(reach_of(a)) * clear;
                    line(a, b, [c; 2], thin);
                });
            }
        }
        for edge in NAME.iter() {
            let [a, b] = edge.ends;
            let shine = |p: Point| 0.90 + 0.35 * self.drop_at(reach_of(p), speed);
            line(a, b, [shine(a), shine(b)], half);
        }
    }
}

/// Distancia de un punto del logo al centro de la cuña.
fn reach_of(p: Point) -> f32 {
    (p.0 - SYMBOL.0).hypot(p.1 - SYMBOL.1)
}

/// La onda en pocos puntos: el promedio de cada tramo.
fn smooth_wave(wave: &[f32]) -> [f32; WAVE] {
    std::array::from_fn(|i| {
        let at = |i: usize| i * wave.len() / WAVE;
        let part = &wave[at(i)..at(i + 1)];
        part.iter().sum::<f32>() / part.len().max(1) as f32
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La distancia que se pasan los vecinos es la de verdad.
    #[test]
    fn field_matches_the_real_distance() {
        let field = &*OUTSIDE;
        for n in (0..field.far.len()).step_by(997) {
            let p = field.at(n % field.cols, n / field.cols);
            let far = field.far[n];
            if far <= 0.0 {
                continue;
            }
            let near = |a: Point| (p.0 - a.0).hypot(p.1 - a.1);
            let name = NAME.iter().map(|e| near(e.ends[0])).fold(f32::MAX, f32::min);
            let x = ((p.0 - SYMBOL.0).abs() - BOARD).max(0.0);
            let y = ((p.1 - SYMBOL.1).abs() - BOARD).max(0.0);
            let real = name.min(x.hypot(y));
            // Los extremos de los trozos están a menos de 4 entre sí.
            assert!(far <= real + 0.5 && real - far < 4.0, "{p:?}: {far} {real}");
        }
    }

    /// Afuera de la orilla es afuera, también en los huecos de las letras.
    #[test]
    fn edges_point_outward() {
        let inside = |p: Point| logo::spans(p.1, false).iter().any(|s| s.0 < p.0 && p.0 < s.1);
        let good = NAME.iter().filter(|e| {
            let p = mix_point(e.ends[0], e.ends[1], 0.5);
            let n = mix_point(e.out[0], e.out[1], 0.5);
            inside((p.0 - n.0 * 0.5, p.1 - n.1 * 0.5))
        });
        assert!(good.count() * 100 >= NAME.len() * 97);
    }

    /// Las letras son lo bastante gruesas para llevar contornos adentro.
    #[test]
    fn letters_hold_several_contours() {
        let deep = INSIDE.iter().flatten().map(|c| -c.1).fold(0.0, f32::max);
        assert!(deep > 2.0 * INSET, "{deep}");
    }
}
