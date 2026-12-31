//! Tuberías: el laberinto de tubos en 3D del protector de pantalla de Windows,
//! hecho desde cero. La música lo construye y los golpes mandan luz por dentro.

use super::*;

/// Celdas de la caja donde crecen.
const BOX: [i32; 3] = [14, 10, 14];
const CELLS: usize = (BOX[0] * BOX[1] * BOX[2]) as usize;
/// Tubos dibujados como máximo, en celdas.
const MAX_CELLS: usize = 1000;
/// Franjas de luz a lo ancho del tubo: lo hacen redondo.
const STRIPS: usize = 6;
const DIRS: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
/// Segundos que se queda lleno, y los que tarda en borrarse.
const REST: f32 = 1.5;
const WIPE: f32 = 0.9;

struct Pipe {
    /// Celdas que recorre, en orden.
    cells: Vec<[i32; 3]>,
    /// Bola en cada celda: 0 sin bola, 1 codo, 2 bola grande.
    joints: Vec<u8>,
    dir: usize,
    /// Avance de la punta dentro de la última celda.
    head: f32,
    hue: f32,
    band: f32,
    live: bool,
}

pub(super) struct Pipes {
    taken: Vec<bool>,
    list: Vec<Pipe>,
    used: usize,
    /// Celda por la que va cada pulso de luz.
    pulses: Vec<f32>,
    /// Segundos desde que se llenó la caja.
    full: f32,
    turn: f32,
    items: Vec<Item>,
}

const ELBOW: &[f32] = &[0.0, 0.65, 1.0];
const SPHERE: &[f32] = &[0.0, 0.45, 0.80, 1.0];

/// Pieza por dibujar, ya en pantalla.
enum Item {
    Tube {
        z: f32,
        from: (f32, f32),
        to: (f32, f32),
        wide: (f32, f32),
        rgb: [f32; 3],
        glow: (f32, f32),
    },
    Ball {
        z: f32,
        at: (f32, f32),
        radius: f32,
        /// Anillos de luz: los codos, casi tapados por el tubo, llevan menos.
        rings: &'static [f32],
        rgb: [f32; 3],
        glow: f32,
    },
}

impl Item {
    fn depth(&self) -> f32 {
        match self {
            Self::Tube { z, .. } | Self::Ball { z, .. } => *z,
        }
    }
}

impl Pipes {
    pub(super) fn new() -> Self {
        Self {
            taken: vec![false; CELLS],
            list: Vec::new(),
            used: 0,
            pulses: Vec::new(),
            full: 0.0,
            turn: 0.4,
            items: Vec::new(),
        }
    }

    pub(super) fn clear(&mut self) {
        self.taken.fill(false);
        self.list.clear();
        self.pulses.clear();
        self.used = 0;
        self.full = 0.0;
    }

    fn slot(cell: [i32; 3]) -> Option<usize> {
        let inside = (0..3).all(|a| (0..BOX[a]).contains(&cell[a]));
        inside.then(|| ((cell[2] * BOX[1] + cell[1]) * BOX[0] + cell[0]) as usize)
    }

    fn free(&self, cell: [i32; 3]) -> bool {
        Self::slot(cell).is_some_and(|i| !self.taken[i])
    }

    fn take(&mut self, cell: [i32; 3]) {
        if let Some(i) = Self::slot(cell) {
            self.taken[i] = true;
            self.used += 1;
        }
    }
}

/// Luz de una superficie que mira hacia `n` (x, y de pantalla, z a la cámara):
/// cuánto color y cuánto brillo blanco.
fn shine(n: [f32; 3]) -> (f32, f32) {
    const LIGHT: [f32; 3] = [-0.44, -0.62, 0.65];
    // A medio camino entre la luz y la cámara.
    const HALF: [f32; 3] = [-0.242, -0.341, 0.908];
    let dot = |a: [f32; 3]| n[0] * a[0] + n[1] * a[1] + n[2] * a[2];
    (0.16 + 0.84 * dot(LIGHT).max(0.0), dot(HALF).max(0.0).powi(28))
}

fn gloss(rgb: [f32; 3], n: [f32; 3], glow: f32, fog: f32) -> [f32; 4] {
    let (body, spot) = shine(n);
    let c = rgb.map(|c| {
        let lit = c * (body + glow);
        (lit + 0.75 * spot + 0.30 * (glow - 0.5).max(0.0)) * fog
    });
    [c[0], c[1], c[2], 1.0]
}

impl StageState {
    fn next_pipe(&mut self) {
        // Celda libre al azar; con la caja casi llena, la primera que haya.
        let mut cell = None;
        for _ in 0..40 {
            let any = [0, 1, 2].map(|a| ((self.random() * BOX[a] as f32) as i32).min(BOX[a] - 1));
            if self.pipes.free(any) {
                cell = Some(any);
                break;
            }
        }
        let Some(cell) = cell else { return };
        self.pipes.take(cell);
        let pipe = Pipe {
            cells: vec![cell],
            joints: vec![2],
            dir: ((self.random() * 6.0) as usize).min(5),
            head: 0.0,
            // Con la proporción áurea dos tubos seguidos nunca se parecen.
            hue: (self.pipes.list.len() as f32 * 0.618 + 0.13 * self.random()).fract(),
            band: self.random(),
            live: true,
        };
        self.pipes.list.push(pipe);
    }

    /// Mete la punta del tubo `i` en la celda siguiente, o lo termina si no
    /// tiene a dónde ir.
    fn grow_pipe(&mut self, i: usize, joints: u32) {
        let (cell, dir) = {
            let p = &self.pipes.list[i];
            (p.cells[p.cells.len() - 1], p.dir)
        };
        let step = |d: usize| [0, 1, 2].map(|a| cell[a] + DIRS[d][a]);
        let straight = self.pipes.free(step(dir)) && self.random() < 0.72;
        let next = if straight {
            Some(dir)
        } else {
            let first = (self.random() * 6.0) as usize;
            (0..6).map(|k| (first + k) % 6).find(|&d| self.pipes.free(step(d)))
        };
        let Some(next) = next else {
            let p = &mut self.pipes.list[i];
            p.live = false;
            p.head = 0.0;
            if let Some(last) = p.joints.last_mut() {
                *last = 2;
            }
            return;
        };
        let to = step(next);
        let ball = match joints {
            0 => 1,
            1 => 2,
            _ => 1 + u8::from(self.random() < 0.4),
        };
        self.pipes.take(to);
        let p = &mut self.pipes.list[i];
        if next != p.dir
            && p.cells.len() > 1
            && let Some(last) = p.joints.last_mut()
        {
            *last = ball;
        }
        p.dir = next;
        p.cells.push(to);
        p.joints.push(0);
    }

    pub(super) fn pipes(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let dt = self.dt;
        let sens = f.sens().min(4.0);
        let level = f.analysis.level.clamp(0.0, 1.0);
        let kick = self.kick;
        let room = (cfg.pipes_fill * MAX_CELLS as f32) as usize;

        // Construye mientras quepa; llena, espera un golpe y vuelve a empezar.
        if self.pipes.used < room && self.pipes.full <= 0.0 {
            while self.pipes.list.iter().filter(|p| p.live).count() < cfg.pipes_count as usize {
                let before = self.pipes.list.len();
                self.next_pipe();
                if self.pipes.list.len() == before {
                    self.pipes.used = room;
                    break;
                }
            }
            let pace = cfg.pipes_speed * (3.0 + 7.0 * level + 16.0 * kick) * dt;
            for i in 0..self.pipes.list.len() {
                if !self.pipes.list[i].live {
                    continue;
                }
                self.pipes.list[i].head += pace;
                while self.pipes.list[i].live
                    && self.pipes.list[i].head >= 1.0
                    && self.pipes.used < room
                {
                    self.pipes.list[i].head -= 1.0;
                    self.grow_pipe(i, cfg.pipes_joints);
                }
            }
        } else {
            let waiting =
                self.pipes.full < REST || f.analysis.beat || self.pipes.full > REST + 0.05;
            // Ya descansó: aguanta ahí hasta el siguiente golpe.
            let quiet = level < 0.05;
            if waiting || quiet {
                self.pipes.full += dt;
            }
            if self.pipes.full > REST + WIPE {
                self.pipes.clear();
            }
        }
        let wipe = ((self.pipes.full - REST) / WIPE).clamp(0.0, 1.0);

        if f.analysis.beat {
            self.pipes.pulses.push(0.0);
        }
        self.pipes.pulses.retain_mut(|p| {
            *p += dt * 34.0;
            *p < 110.0
        });

        self.pipes.turn += dt * cfg.pipes_spin * (0.10 + 0.10 * level);
        let (sin_y, cos_y) = self.pipes.turn.sin_cos();
        let (sin_x, cos_x) = (0.30 + 0.16 * (f.time * 0.13).sin()).sin_cos();
        let (cx, cy) = f.center();
        let eye = 27.0 - 0.6 * kick;
        let focal = f.min_dim() * 2.05;
        let project = |p: [f32; 3]| {
            let [x, y, z] = [0, 1, 2].map(|a| p[a] - (BOX[a] - 1) as f32 * 0.5);
            let (x, z) = (x * cos_y + z * sin_y, z * cos_y - x * sin_y);
            let (y, z) = (y * cos_x - z * sin_x, y * sin_x + z * cos_x);
            // `z` crece hacia la cámara.
            let near = focal / (eye - z).max(1.5);
            ((cx + x * near, cy + y * near), near, z)
        };
        let custom = palette::custom(cfg);
        let bands: [f32; ECHO_BANDS] =
            std::array::from_fn(|i| self.echo_soft(i as f32 / (ECHO_BANDS - 1) as f32, 0.0) * sens);
        let radius = 0.22 * cfg.pipes_size;
        let mut items = std::mem::take(&mut self.pipes.items);
        items.clear();
        for pipe in &self.pipes.list {
            let e = bands[(pipe.band * (ECHO_BANDS - 1) as f32) as usize].min(1.3);
            let rgb = match &custom {
                Some(colors) => palette::cycle3(colors, self.hue + pipe.hue),
                None => hsl_to_rgb(pipe.hue + self.hue, 0.80, 0.50),
            };
            let fat = radius * (1.0 + 0.16 * e);
            // La luz entra por donde empezó el tubo.
            let glow = |at: f32| {
                let light: f32 =
                    self.pipes.pulses.iter().map(|p| (-((at - p) * 0.55).powi(2)).exp()).sum();
                0.22 * e + 0.75 * light.min(1.2)
            };
            let last = pipe.cells.len() - 1;
            for (i, cell) in pipe.cells.iter().enumerate() {
                let here = cell.map(|v| v as f32);
                // Al borrarse, los tubos se van deshaciendo por celdas.
                if hash(cell[0] * 100 + cell[1], cell[2]) < wipe {
                    continue;
                }
                if i < last {
                    let next = pipe.cells[i + 1].map(|v| v as f32);
                    let reach = if i + 1 == last && pipe.live { pipe.head.min(1.0) } else { 1.0 };
                    // En dos mitades: así se ordena bien cuál tapa a cuál.
                    for half in [0.0, 0.5] {
                        let end = (half + 0.5_f32).min(reach);
                        if end <= half {
                            break;
                        }
                        let spot = |k: f32| [0, 1, 2].map(|a| here[a] + (next[a] - here[a]) * k);
                        let (a, b) = (project(spot(half)), project(spot(end)));
                        items.push(Item::Tube {
                            z: (a.2 + b.2) * 0.5,
                            from: a.0,
                            to: b.0,
                            wide: (a.1 * fat, b.1 * fat),
                            rgb,
                            glow: (glow(i as f32 + half), glow(i as f32 + end)),
                        });
                    }
                }
                let grow = match pipe.joints[i] {
                    0 => continue,
                    1 => 1.0,
                    _ => 1.55,
                };
                // La bola de la punta aparece cuando el tubo la alcanza.
                if i == last && i > 0 && pipe.live && pipe.head < 0.98 {
                    continue;
                }
                let (at, near, z) = project(here);
                items.push(Item::Ball {
                    z,
                    at,
                    radius: near * fat * grow,
                    rings: if grow > 1.0 { SPHERE } else { ELBOW },
                    rgb,
                    glow: glow(i as f32),
                });
            }
        }
        items.sort_unstable_by(|a, b| a.depth().total_cmp(&b.depth()));

        // Con muchas vueltas las bolas se dibujan con menos lados, para que todo
        // quepa en el presupuesto de vértices.
        let (mut tubes, mut balls) = (0, 0);
        for item in &items {
            match item {
                Item::Tube { .. } => tubes += STRIPS * 6,
                // Lo que cuesta cada lado de la bola.
                Item::Ball { rings, .. } => balls += rings.len() * 6 - 9,
            }
        }
        let sides = (MAX_VERTICES.saturating_sub(tubes) / balls.max(1)).clamp(5, 14);
        let fade = 1.0 - 0.35 * wipe;
        for item in &items {
            let fog = ((item.depth() + 12.0) / 17.0).clamp(0.15, 1.1) * fade * (0.85 + 0.25 * kick);
            match item {
                Item::Tube { from, to, wide, rgb, glow, .. } => {
                    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                    let long = (dx * dx + dy * dy).sqrt();
                    if long < 0.01 {
                        continue;
                    }
                    let (nx, ny) = (-dy / long, dx / long);
                    let edge = |s: usize| {
                        let a = (s as f32 / STRIPS as f32 * 2.0 - 1.0) * PI * 0.5;
                        let (sin, cos) = a.sin_cos();
                        let n = [nx * sin, ny * sin, cos];
                        (
                            (from.0 + nx * sin * wide.0, from.1 + ny * sin * wide.0),
                            (to.0 + nx * sin * wide.1, to.1 + ny * sin * wide.1),
                            gloss(*rgb, n, glow.0, fog),
                            gloss(*rgb, n, glow.1, fog),
                        )
                    };
                    let mut a = edge(0);
                    for s in 1..=STRIPS {
                        let b = edge(s);
                        push_tri(out, a.0, a.1, b.1, a.2, a.3, b.3);
                        push_tri(out, a.0, b.1, b.0, a.2, b.3, b.2);
                        a = b;
                    }
                }
                Item::Ball { at, radius, rings, rgb, glow, .. } => {
                    let spot = |ring: usize, k: usize| {
                        let (sin, cos) = (k as f32 / sides as f32 * TAU).sin_cos();
                        let r = rings[ring];
                        let n = [cos * r, sin * r, (1.0 - r * r).max(0.0).sqrt()];
                        (
                            (at.0 + cos * r * radius, at.1 + sin * r * radius),
                            gloss(*rgb, n, *glow, fog),
                        )
                    };
                    for k in 0..sides {
                        let (o, a, b) = (spot(0, 0), spot(1, k), spot(1, k + 1));
                        push_tri(out, o.0, a.0, b.0, o.1, a.1, b.1);
                        for ring in 1..rings.len() - 1 {
                            let (a, b) = (spot(ring, k), spot(ring, k + 1));
                            let (c, d) = (spot(ring + 1, k + 1), spot(ring + 1, k));
                            push_tri(out, a.0, b.0, c.0, a.1, b.1, c.1);
                            push_tri(out, a.0, c.0, d.0, a.1, c.1, d.1);
                        }
                    }
                }
            }
        }
        self.pipes.items = items;
        FeedbackParams::zeroed()
    }
}
