//! Mallas: superficies de alambre o de caras. Burbuja y Pulso salen de las
//! esferas (`orbs`) y comparten sus zonas, su giro y sus golpes; Elástica y
//! Formas salen de sus hermanas de partículas (`swarm`).
//!
//! Todas arman puntos ([`Node`]) sobre una malla fija ([`Mesh`]) y las pinta
//! [`draw`], de la cara más lejana a la más cercana.

use std::collections::HashMap;

use super::orbs::{Vec3, add, cross, dot, flow, scale, smooth, soft, unit};
use super::swarm::length;
use super::*;

/// Acabados (`mesh_style`): 0 alambre, 1 sólida, 2 facetas.
const WIRE: u32 = 0;
const FACETS: u32 = 2;
/// Detalle máximo de Pulso: sus paneles van sueltos y cuestan casi el doble.
const PULSE_DETAIL: usize = 16;
/// Detalle del corazón de Pulso.
const HEART_DETAIL: usize = 3;
/// Celdas de la malla elástica como máximo (18 vértices cada una).
const SHEET_CELLS: f32 = 6200.0;
/// Una de cada tantas líneas de la malla elástica va más marcada.
const BOLD_EVERY: usize = 4;
/// Figuras de Malla formas.
const FIGURES: usize = 8;

/// Cara de tres o cuatro lados. En las de tres, el último punto se repite.
struct Face {
    at: [u32; 4],
    edges: [u32; 4],
    sides: usize,
}

/// Qué punto se une con cuál. No guarda cómo se mueve.
#[derive(Default)]
struct Mesh {
    points: Vec<Vec3>,
    faces: Vec<Face>,
    edges: Vec<[u32; 2]>,
    /// Caras que comparten cada arista.
    shared: Vec<u8>,
}

impl Mesh {
    fn new(points: Vec<Vec3>, faces: impl Iterator<Item = ([u32; 4], usize)>) -> Self {
        let mut mesh = Self { points, ..Self::default() };
        let mut known: HashMap<[u32; 2], u32> = HashMap::new();
        for (at, sides) in faces {
            let mut edges = [0; 4];
            for (k, slot) in edges.iter_mut().enumerate().take(sides) {
                let (a, b) = (at[k], at[(k + 1) % sides]);
                let key = [a.min(b), a.max(b)];
                *slot = *known.entry(key).or_insert_with(|| {
                    mesh.edges.push(key);
                    mesh.shared.push(0);
                    (mesh.edges.len() - 1) as u32
                });
                mesh.shared[*slot as usize] += 1;
            }
            mesh.faces.push(Face { at, edges, sides });
        }
        mesh
    }

    /// Esfera de radio 1 hecha de triángulos casi iguales: un icosaedro con
    /// cada cara partida en `n`×`n`.
    fn geodesic(n: usize) -> Self {
        const T: f32 = std::f32::consts::GOLDEN_RATIO;
        const CORNERS: [Vec3; 12] = [
            [-1.0, T, 0.0],
            [1.0, T, 0.0],
            [-1.0, -T, 0.0],
            [1.0, -T, 0.0],
            [0.0, -1.0, T],
            [0.0, 1.0, T],
            [0.0, -1.0, -T],
            [0.0, 1.0, -T],
            [T, 0.0, -1.0],
            [T, 0.0, 1.0],
            [-T, 0.0, -1.0],
            [-T, 0.0, 1.0],
        ];
        #[rustfmt::skip]
        const SIDES: [[usize; 3]; 20] = [
            [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
            [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
            [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
            [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
        ];
        let mut points = Vec::new();
        let mut known = HashMap::new();
        let mut faces = Vec::with_capacity(20 * n * n);
        for side in SIDES {
            // Las caras vecinas comparten los puntos de su orilla: se
            // reconocen por cuánto pesa cada esquina, sin comparar decimales.
            let mut point = |i: usize, j: usize| {
                let mut key = [(side[0], n - i - j), (side[1], i), (side[2], j)]
                    .map(|(corner, part)| if part == 0 { (usize::MAX, 0) } else { (corner, part) });
                key.sort_unstable();
                *known.entry(key).or_insert_with(|| {
                    let sum = |p: Vec3, &(corner, part): &(usize, usize)| match part {
                        0 => p,
                        _ => add(p, CORNERS[corner], part as f32),
                    };
                    points.push(unit(key.iter().fold([0.0; 3], sum)));
                    (points.len() - 1) as u32
                })
            };
            for i in 0..n {
                for j in 0..n - i {
                    let (a, b, c) = (point(i, j), point(i + 1, j), point(i, j + 1));
                    faces.push(([a, b, c, c], 3));
                    if i + j + 1 < n {
                        let d = point(i + 1, j + 1);
                        faces.push(([b, d, c, c], 3));
                    }
                }
            }
        }
        Self::new(points, faces.into_iter())
    }

    /// Rejilla de `cols`×`rows` puntos. Con `ring`, la última columna se une
    /// con la primera.
    fn grid(cols: usize, rows: usize, ring: bool) -> Self {
        let across = if ring { cols } else { cols - 1 };
        let at = |i: usize, j: usize| (j * cols + i % cols) as u32;
        let faces = (0..rows - 1).flat_map(|j| {
            (0..across).map(move |i| ([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], 4))
        });
        Self::new(vec![[0.0; 3]; cols * rows], faces)
    }

    /// Las caras de `parts` sueltas: cada una con sus propios puntos.
    fn loose(parts: [&Self; 2]) -> Self {
        let corners = parts.iter().flat_map(|m| {
            m.faces.iter().flat_map(|f| f.at[..3].iter().map(|&i| m.points[i as usize]))
        });
        let points: Vec<Vec3> = corners.collect();
        let count = points.len() as u32 / 3;
        Self::new(points, (0..count).map(|k| ([3 * k, 3 * k + 1, 3 * k + 2, 3 * k + 2], 3)))
    }
}

/// Punto listo para pintar.
struct Node {
    /// Posición vista desde la cámara, que está en +z.
    eye: Vec3,
    at: (f32, f32),
    near: f32,
    rgb: [f32; 3],
    light: f32,
}

/// Panel suelto de Malla pulso.
struct Panel {
    out: f32,
    speed: f32,
    axis: Vec3,
    seed: f32,
}

/// Punto con resorte de Elástica (`at` es lo que se movió) y de Formas.
#[derive(Clone, Copy, Default)]
struct Knot {
    at: Vec3,
    speed: Vec3,
    goal: Vec3,
    normal: Vec3,
}

#[derive(Default)]
pub(super) struct Meshes {
    sphere: Mesh,
    /// Detalle con el que se armó `sphere`.
    detail: usize,
    /// Burbuja: altura y velocidad de cada punto.
    height: Vec<f32>,
    speed: Vec<f32>,
    /// Pulso: los paneles y, al final, el corazón.
    shell: Mesh,
    panels: Vec<Panel>,
    grid: Mesh,
    size: (usize, usize),
    knots: Vec<Knot>,
    figure: usize,
    age: f32,
}

impl Meshes {
    pub(super) fn clear(&mut self) {
        self.height.clear();
        self.speed.clear();
        self.panels.clear();
        self.knots.clear();
        // Elástica y Formas unen su rejilla distinto.
        self.size = (0, 0);
        self.age = 0.0;
    }

    /// Esfera con este detalle; al cambiarlo, todo empieza quieto.
    fn fit_sphere(&mut self, detail: usize) {
        if self.detail != detail {
            self.detail = detail;
            self.sphere = Mesh::geodesic(detail);
            self.height.clear();
            self.speed.clear();
            self.panels.clear();
        }
    }

    fn fit_grid(&mut self, size: (usize, usize), ring: bool) {
        if self.size != size {
            self.size = size;
            self.grid = Mesh::grid(size.0, size.1, ring);
            self.knots.clear();
        }
    }
}

/// Grosor de media línea en pixeles.
fn pen(f: &Frame<'_>) -> f32 {
    (f.cfg.line_width * f.ppp * 0.5).max(0.4) * (f.min_dim() / f.ppp / 900.0).max(0.7)
}

/// Luz según la profundidad: lo de atrás se apaga.
fn depth(z: f32) -> f32 {
    (0.62 + 0.55 * z).clamp(0.12, 1.3)
}

fn ink(custom: &Option<[[f32; 3]; 3]>, tone: f32, hot: f32) -> [f32; 3] {
    palette::paint(custom, tone).map(|c| c + (1.0 - c) * hot.clamp(0.0, 1.0))
}

/// Gira `p` un ángulo `turn` alrededor de `axis` (de largo 1).
fn spin(p: Vec3, axis: Vec3, turn: f32) -> Vec3 {
    let (sin, cos) = turn.sin_cos();
    add(add(scale(p, cos), cross(axis, p), sin), axis, dot(axis, p) * (1.0 - cos))
}

/// Pinta la malla con el acabado de la escena, de lejos a cerca. Cada arista
/// va encima de sus dos caras; `weight` dice cuánto brilla.
fn draw(
    out: &mut Vec<Vertex>,
    f: &Frame<'_>,
    mesh: &Mesh,
    nodes: &[Node],
    weight: impl Fn([u32; 2]) -> f32,
) {
    // Luz de arriba a la izquierda, un poco de frente.
    const SUN: Vec3 = [-0.42, -0.62, 0.66];
    let style = f.cfg.mesh_style;
    let half = pen(f);
    // Las caras no cruzan el umbral del brillo: se encenderían a manchas. Así
    // solo brillan las líneas.
    let top = f.cfg.bloom_threshold.max(0.25);
    let node = |i: u32| &nodes[i as usize];
    let mut order: Vec<(f32, u32)> = mesh
        .faces
        .iter()
        .enumerate()
        .map(|(k, face)| (face.at.iter().map(|&i| node(i).eye[2]).sum(), k as u32))
        .collect();
    order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut left = mesh.shared.clone();
    let hidden = |points: &[u32]| {
        let all = |test: &dyn Fn((f32, f32)) -> bool| points.iter().all(|&i| test(node(i).at));
        all(&|p| p.0 < -20.0)
            || all(&|p| p.0 > f.width + 20.0)
            || all(&|p| p.1 < -20.0)
            || all(&|p| p.1 > f.height + 20.0)
    };
    for (_, k) in order {
        let face = &mesh.faces[k as usize];
        let [a, b, c, d] = face.at.map(node);
        if style != WIRE && !hidden(&face.at) {
            let shade = if style == FACETS {
                let normal = unit(cross(add(c.eye, a.eye, -1.0), add(d.eye, b.eye, -1.0)));
                // Se ven los dos lados: la cara siempre mira a la cámara.
                let normal = if normal[2] < 0.0 { scale(normal, -1.0) } else { normal };
                let lit = dot(normal, SUN).max(0.0);
                0.06 + 0.60 * lit + 0.30 * (1.0 - normal[2]).powi(3)
            } else {
                0.035
            };
            let paint = |n: &Node| scale_rgb(n.rgb, soft(n.light * shade, top));
            push_tri(out, a.at, b.at, c.at, paint(a), paint(b), paint(c));
            if face.sides == 4 {
                push_tri(out, a.at, c.at, d.at, paint(a), paint(c), paint(d));
            }
        }
        for &e in &face.edges[..face.sides] {
            left[e as usize] -= 1;
            let ends = mesh.edges[e as usize];
            if left[e as usize] > 0 || hidden(&ends) {
                continue;
            }
            let (a, b) = (node(ends[0]), node(ends[1]));
            let k = weight(ends) * if style == FACETS { 0.75 } else { 1.0 };
            let paint = |n: &Node| scale_rgb(n.rgb, (n.light * k).min(2.4));
            push_segment(out, a.at, b.at, paint(a), paint(b), half * 0.5 * (a.near + b.near));
        }
    }
}

/// Orilla de un cuadrado de lado 2, recorrida una vez.
fn square(u: f32) -> (f32, f32) {
    let side = (u * 4.0).rem_euclid(4.0);
    let t = side.fract() * 2.0 - 1.0;
    match side as u32 {
        0 => (1.0, t),
        1 => (-t, 1.0),
        2 => (-1.0, -t),
        _ => (t, -1.0),
    }
}

/// Punto de la figura en `(u, v)` de 0 a 1, dentro de un radio de ~1. `u` da
/// la vuelta. Todas usan la misma rejilla: por eso una se vuelve otra sin
/// romperse.
fn figure(which: usize, u: f32, v: f32) -> Vec3 {
    let s = u * TAU;
    // Las que cierran en `v` lo hacen por dentro, donde no se nota.
    let t = v * TAU + PI;
    match which {
        // Esfera.
        0 => {
            let (r, y) = (v * PI).sin_cos();
            scale([r * s.cos(), -y, r * s.sin()], 0.92)
        }
        // Dona.
        1 => {
            let r = 0.70 + 0.31 * t.cos();
            [r * s.cos(), 0.31 * t.sin(), r * s.sin()]
        }
        // Cubo: del centro de la base a la orilla, sube y vuelve al centro.
        2 => {
            let (x, z) = square(u);
            let r = (4.0 * v).min(4.0 * (1.0 - v)).min(1.0);
            let y = (4.0 * v - 2.0).clamp(-1.0, 1.0);
            scale([x * r, y, z * r], 0.62)
        }
        // Nudo de trébol.
        3 => {
            let center = |s: f32| {
                let r = 0.50 + 0.24 * (3.0 * s).cos();
                [r * (2.0 * s).cos(), 0.30 * (3.0 * s).sin(), r * (2.0 * s).sin()]
            };
            let along = unit(add(center(s + 0.01), center(s - 0.01), -1.0));
            let side = unit(cross(along, [0.0, 1.0, 0.0]));
            let up = cross(along, side);
            let tube = add(scale(side, 0.13 * t.cos()), up, 0.13 * t.sin());
            scale(add(center(s), tube, 1.0), 1.2)
        }
        // Diamante.
        4 => {
            let (x, z) = square(u);
            let y = 2.0 * v - 1.0;
            let r = 0.70 * (1.0 - y.abs());
            [x * r, y, z * r]
        }
        // Disco con ondas.
        5 => {
            let r = 1.08 * v;
            [r * s.cos(), 0.16 * (r * 13.0).cos() * (1.0 - 0.5 * r), r * s.sin()]
        }
        // Cinta que se tuerce una vuelta entera.
        6 => {
            let (wide, thin) = (0.33 * t.cos(), 0.08 * t.sin());
            let (sin, cos) = s.sin_cos();
            let r = 0.70 + wide * cos - thin * sin;
            [r * cos, wide * sin + thin * cos, r * sin]
        }
        // Estrella de cinco brazos.
        _ => {
            let (r, y) = (v * PI).sin_cos();
            let r = r * (0.64 + 0.38 * (5.0 * s).cos());
            [r * s.cos(), -0.42 * y, r * s.sin()]
        }
    }
}

/// Lleva los puntos a la figura `which`, con hacia dónde mira cada uno.
fn aim(knots: &mut [Knot], (cols, rows): (usize, usize), which: usize) {
    let place = |i: usize, j: usize| (i as f32 / cols as f32, j as f32 / (rows - 1) as f32);
    for (n, knot) in knots.iter_mut().enumerate() {
        let (u, v) = place(n % cols, n / cols);
        knot.goal = figure(which, u, v);
    }
    let goals: Vec<Vec3> = knots.iter().map(|k| k.goal).collect();
    let mut outward = 0.0;
    for (n, knot) in knots.iter_mut().enumerate() {
        let (i, j) = (n % cols, n / cols);
        let at = |i: usize, j: usize| goals[j * cols + i % cols];
        let across = add(at(i + 1, j), at(i + cols - 1, j), -1.0);
        let along = add(at(i, (j + 1).min(rows - 1)), at(i, j.saturating_sub(1)), -1.0);
        let normal = cross(across, along);
        outward += dot(normal, knot.goal);
        // En los polos la rejilla se cierra en un punto y no hay normal.
        knot.normal = if length(normal) > 1e-6 { unit(normal) } else { [0.0; 3] };
    }
    if outward < 0.0 {
        for knot in knots {
            knot.normal = scale(knot.normal, -1.0);
        }
    }
}

impl StageState {
    // ------------------------------------------------------------------
    // Malla burbuja: una esfera de gelatina. Cada zona se hincha con su banda
    // y el golpe la jala en un punto; la ola corre por la malla de verdad
    // (ecuación de onda entre vecinos) y se cruza del otro lado.
    // ------------------------------------------------------------------

    pub(super) fn mesh_bubble(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        const WAVE: f32 = 1.9;
        let cfg = f.cfg;
        let dt = self.dt;
        let sens = f.sens();
        let level = f.analysis.level.clamp(0.0, 1.0);
        let bass = self.average(0, 4);
        self.update_zones(cfg.sphere_rings, cfg.sphere_shuffle);
        let currents = self.orb_currents(sens);
        self.orbs.turn += dt * cfg.sphere_speed * (0.6 + 0.6 * level);
        let hit = self.spaced_beat(f, 0.2).map(|force| (self.facing_dir((0.1, 0.9)), force));

        let mut net = std::mem::take(&mut self.meshes);
        net.fit_sphere(cfg.mesh_detail as usize);
        let count = net.sphere.points.len();
        net.height.resize(count, 0.0);
        net.speed.resize(count, 0.0);

        let lift = cfg.sphere_bulge * sens;
        // Cada zona alcanza a sus vecinas: la superficie no tiene costuras.
        let edge = (3.2 / (self.orbs.zones.len() as f32).sqrt()).min(1.5).cos();
        // Altura que pide el sonido, su energía y el valor de las corrientes.
        let wants: Vec<(f32, f32, f32)> = net
            .sphere
            .points
            .iter()
            .map(|&n| {
                let (mut energy, mut weight) = (0.0, 0.25);
                for zone in &self.orbs.zones {
                    let w = smooth((dot(n, zone.dir) - edge) / (1.0 - edge));
                    energy += w * zone.energy;
                    weight += w;
                }
                let energy = energy / weight;
                let (value, _) = flow(&currents, n);
                let want =
                    soft(2.6 * lift * energy * energy.sqrt(), 0.60) + 0.06 * bass + 0.035 * value;
                (want, energy, value)
            })
            .collect();
        if let Some((dir, force)) = hit {
            for (v, &n) in net.speed.iter_mut().zip(&net.sphere.points) {
                let away = add(n, dir, -1.0);
                *v += 9.0 * force * cfg.sphere_bulge.min(1.0) * (-6.0 * dot(away, away)).exp();
            }
        }
        // Pasos cortos: la ola no puede cruzar más de media arista por paso.
        let gap = 1.107 / net.detail as f32;
        let steps = (dt * WAVE / gap / 0.5).ceil().max(1.0);
        let h = dt / steps;
        let stiff = (WAVE / gap).powi(2) * 2.0 / 3.0;
        let calm = (-h * 2.6).exp();
        let mut pull = vec![0.0; count];
        for _ in 0..steps as usize {
            pull.fill(0.0);
            for &[a, b] in &net.sphere.edges {
                let (a, b) = (a as usize, b as usize);
                let d = net.height[b] - net.height[a];
                pull[a] += d;
                pull[b] -= d;
            }
            for (i, v) in net.speed.iter_mut().enumerate() {
                let back = 46.0 * (wants[i].0 - net.height[i]);
                *v = (*v + (stiff * pull[i] + back) * h) * calm;
                net.height[i] += *v * h;
            }
        }

        let view = self.orb_view(f.min_dim() * 0.31, f.center());
        let custom = palette::custom(cfg);
        let nodes: Vec<Node> = (0..count)
            .map(|i| {
                let (_, energy, value) = wants[i];
                // Tope suave: un golpe enorme no se sale de la pantalla.
                let height = 0.7 * (net.height[i] / 0.7).tanh();
                let p = scale(net.sphere.points[i], 0.95 + height);
                let (at, z, near) = view.project(p);
                let rush = (net.speed[i].abs() * 0.5).min(1.0);
                let tone = self.hue + 0.12 * value + 0.55 * height;
                let light = 0.42 + 0.30 * level + 0.9 * energy + 0.7 * rush;
                Node {
                    eye: view.turn(p),
                    at,
                    near,
                    rgb: ink(&custom, tone, 0.45 * rush),
                    light: light * depth(z),
                }
            })
            .collect();
        draw(out, f, &net.sphere, &nodes, |_| 1.0);
        self.meshes = net;
        FeedbackParams::zeroed()
    }

    // ------------------------------------------------------------------
    // Malla pulso: una coraza de paneles con un corazón adentro. El golpe
    // avienta los paneles, que giran y se vuelven a acomodar; entre golpes,
    // cada zona sube como montaña con su banda.
    // ------------------------------------------------------------------

    pub(super) fn mesh_pulse(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let dt = self.dt;
        let sens = f.sens();
        let level = f.analysis.level.clamp(0.0, 1.0);
        let bass = self.average(0, 4);
        self.update_zones(cfg.sphere_rings, cfg.sphere_shuffle);
        self.orbs.turn += dt * cfg.sphere_speed * (0.6 + 0.6 * level);
        let beat = self.spaced_beat(f, 0.3);

        let mut net = std::mem::take(&mut self.meshes);
        net.fit_sphere((cfg.mesh_detail as usize).min(PULSE_DETAIL));
        if net.panels.is_empty() {
            net.shell = Mesh::loose([&net.sphere, &Mesh::geodesic(HEART_DETAIL)]);
            for _ in 0..net.sphere.faces.len() {
                let (axis, seed) = (self.random_dir(), self.random());
                net.panels.push(Panel { out: 0.0, speed: 0.0, axis, seed });
            }
        }

        let lift = cfg.sphere_bulge * sens;
        let zone = 2.0 / (self.orbs.zones.len() as f32).sqrt();
        let tip = cfg.sphere_tip * zone;
        let foot = tip + 1.05 * zone;
        // Punto ya levantado por su zona, la fuerza de esta y su banda.
        let raised: Vec<(Vec3, f32, f32)> = net
            .sphere
            .points
            .iter()
            .map(|&n| {
                let (mut jet, mut band) = (0.0_f32, 0.0);
                for zone in &self.orbs.zones {
                    let angle = (2.0 - 2.0 * dot(n, zone.dir)).max(0.0).sqrt();
                    let w = smooth((foot - angle) / (foot - tip)) * zone.energy;
                    if w > jet {
                        (jet, band) = (w, zone.band);
                    }
                }
                let height = soft(4.5 * lift * jet * jet, 0.65);
                (scale(n, 0.92 + 0.05 * sens * bass + height), jet, band)
            })
            .collect();

        // Primero vuelan sueltos; luego la esfera los jala cada vez más.
        let age = self.orbs.since_beat;
        let gather = ((age - 0.05) / 0.30).clamp(0.12, 1.0);
        for p in &mut net.panels {
            if let Some(force) = beat {
                // Pocos vuelan lejos; la mayoría apenas se abre.
                let want = force * (0.55 + 4.6 * p.seed.powi(4));
                p.speed = p.speed.max(want * (1.0 - p.out / 1.1).max(0.0));
            }
            let pull = gather * gather * (60.0 + 40.0 * p.seed);
            p.speed = (p.speed - p.out * pull * dt) * (-dt * (1.2 + 5.5 * gather)).exp();
            p.out = (p.out + p.speed * dt).min(1.1);
            if p.out < 0.0 {
                (p.out, p.speed) = (0.0, 0.0);
            }
        }

        let view = self.orb_view(f.min_dim() * 0.30, f.center());
        let custom = palette::custom(cfg);
        let mut nodes = Vec::with_capacity(net.shell.points.len());
        let mut push = |p: Vec3, tone: f32, hot: f32, light: f32| {
            let (at, z, near) = view.project(p);
            let light = light * depth(z);
            nodes.push(Node { eye: view.turn(p), at, near, rgb: ink(&custom, tone, hot), light });
        };
        for (face, panel) in net.sphere.faces.iter().zip(&net.panels) {
            let corners = [0, 1, 2].map(|k| raised[face.at[k] as usize]);
            let center = corners.iter().fold([0.0; 3], |sum, c| add(sum, c.0, 1.0 / 3.0));
            let away = add(center, unit(center), panel.out);
            // Al regresar, el giro vuelve solo a cero.
            let turn = panel.out * panel.out * (5.0 + 14.0 * panel.seed);
            let size = 0.93 - 0.22 * panel.out.min(1.0);
            for (corner, jet, band) in corners {
                let arm = spin(add(corner, center, -1.0), panel.axis, turn);
                let tone = self.hue + 0.30 * band + 0.25 * panel.out + 0.05 * panel.seed;
                let light = 0.42 + 1.3 * jet + 0.30 * level + 0.9 * panel.out.min(0.8);
                push(add(away, arm, size), tone, 0.35 * panel.out, light);
            }
        }
        let heart = 0.40 * (1.0 + 0.30 * sens * bass.min(1.0) + 0.40 * self.kick);
        for &p in &net.shell.points[3 * net.panels.len()..] {
            push(scale(p, heart), self.hue + 0.55, 0.25, 1.1 + 0.9 * self.kick + 0.4 * level);
        }
        draw(out, f, &net.shell, &nodes, |_| 1.0);
        self.meshes = net;
        FeedbackParams::zeroed()
    }

    // ------------------------------------------------------------------
    // Malla elástica: una red tensa que se estira en las tres dimensiones. El
    // golpe estalla debajo y empuja las líneas hacia afuera; cada grupo de
    // notas es un peso que pasea y las jala hacia él.
    // ------------------------------------------------------------------

    pub(super) fn mesh_sheet(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        // La red sobresale de la pantalla: inclinada no enseña el borde.
        const OVER: f32 = 1.5;
        const WAVE: f32 = 0.60;
        const WEIGHTS: usize = 6;
        /// Lo más que se mueve un nudo, en altos de pantalla.
        const REACH: f32 = 0.16;
        struct Push {
            at: (f32, f32),
            narrow: f32,
            /// Hacia afuera (negativo, hacia adentro) y hacia la cámara.
            open: f32,
            rise: f32,
        }
        let cfg = f.cfg;
        let dt = self.dt;
        let sens = f.sens();
        let level = f.analysis.level.clamp(0.0, 1.0);
        let bass = self.average(0, 4);
        let aspect = f.width / f.height;
        let rows = (cfg.mesh_detail as f32 * 3.0).min((SHEET_CELLS / aspect).sqrt()).max(8.0);
        let (rows, cols) = (rows as usize, ((rows * aspect) as usize).max(8));

        let mut net = std::mem::take(&mut self.meshes);
        net.fit_grid((cols, rows), false);
        net.knots.resize(cols * rows, Knot::default());
        let gap = OVER / rows as f32;
        let spot = |n: usize| {
            let (i, j) = (n % cols, n / cols);
            ((i as f32 - (cols - 1) as f32 * 0.5) * gap, (j as f32 - (rows - 1) as f32 * 0.5) * gap)
        };

        let mut pushes = Vec::with_capacity(WEIGHTS + 2);
        for i in 0..WEIGHTS {
            let k = i as f32;
            let e = self.echo_soft((k + 0.5) / WEIGHTS as f32, 0.0);
            let t = f.time * (0.23 + 0.035 * k) + k * 1.9;
            let force = sens * e * e * dt;
            pushes.push(Push {
                at: (t.sin() * aspect * 0.40, (t * 1.31 + k).cos() * 0.34),
                narrow: 1.0 / 0.13_f32.powi(2),
                open: -26.0 * force,
                rise: -24.0 * force,
            });
        }
        pushes.push(Push {
            at: (0.0, 0.0),
            narrow: 1.0 / 0.36_f32.powi(2),
            open: 1.2 * sens * bass * dt,
            rise: 2.0 * sens * bass * dt,
        });
        if f.analysis.beat && cfg.particles_shock > 0.01 {
            let at = ((self.random() - 0.5) * aspect * 0.66, (self.random() - 0.5) * 0.6);
            let force = cfg.particles_shock * (0.35 + 0.65 * f.analysis.beat_strength);
            let narrow = 1.0 / 0.12_f32.powi(2);
            pushes.push(Push { at, narrow, open: 1.9 * force, rise: 1.3 * force });
        }
        let edge = |n: usize| {
            let (i, j) = (n % cols, n / cols);
            i.min(cols - 1 - i).min(j).min(rows - 1 - j)
        };
        for (n, knot) in net.knots.iter_mut().enumerate() {
            // El marco está fijo: ahí nada tiraría de vuelta.
            if edge(n) == 0 {
                continue;
            }
            let (x, y) = spot(n);
            for p in &pushes {
                let (dx, dy) = (x - p.at.0, y - p.at.1);
                let d = (dx * dx + dy * dy) * p.narrow;
                if d < 9.0 {
                    let k = (-d).exp();
                    let open = p.open * k * p.narrow.sqrt();
                    knot.speed = add(knot.speed, [dx * open, dy * open, p.rise * k], 1.0);
                }
            }
        }
        // Pasos cortos: la onda no puede cruzar más de media celda por paso.
        let steps = (dt * WAVE / gap / 0.5).ceil().max(1.0);
        let h = dt / steps;
        let stiff = (WAVE / gap).powi(2);
        let back = 6.0 + 34.0 * cfg.particles_tension;
        let calm = (-(1.2 + 2.6 * cfg.particles_tension) * h).exp();
        for _ in 0..steps as usize {
            for n in (0..net.knots.len()).filter(|&n| edge(n) > 0) {
                let at = |n: usize| net.knots[n].at;
                let around =
                    add(add(at(n - 1), at(n + 1), 1.0), add(at(n - cols), at(n + cols), 1.0), 1.0);
                let pull = add(scale(around, stiff), at(n), -4.0 * stiff - back);
                // Las orillas se tragan las olas: no rebotan.
                let soak = (1.0 - (6.0 - edge(n) as f32).max(0.0) * 1.6 * h).max(0.0);
                let knot = &mut net.knots[n];
                knot.speed = scale(add(knot.speed, pull, h), calm * soak);
            }
            for knot in &mut net.knots {
                knot.at = add(knot.at, knot.speed, h);
            }
        }

        let (cx, cy) = f.center();
        let tilt = cfg.particles_tilt * 1.15 + 0.05 * (f.time * 0.23).sin();
        let (sin_t, cos_t) = tilt.sin_cos();
        let (sin_r, cos_r) = (0.08 * (f.time * 0.17).sin()).sin_cos();
        let custom = palette::custom(cfg);
        let nodes: Vec<Node> = net
            .knots
            .iter()
            .enumerate()
            .map(|(n, knot)| {
                let far = length(knot.at);
                // Tope suave: un golpe enorme no hace nudos en la red.
                let moved = scale(knot.at, REACH * (far / REACH).tanh() / far.max(1e-4));
                let (x, y) = spot(n);
                let (x, y, z) = (x + moved[0], y + moved[1], 1.5 * moved[2]);
                let (x, y) = (x * cos_r - y * sin_r, x * sin_r + y * cos_r);
                let (y, z) = (y * cos_t - z * sin_t, y * sin_t + z * cos_t);
                let near = 1.7 / (1.7 - z);
                let stretch = (length(moved) / REACH).min(1.0);
                let tone = self.hue + 0.10 * x + 0.50 * stretch + 1.2 * moved[2];
                let fog = (1.0 + 0.8 * z).clamp(0.4, 1.6);
                Node {
                    eye: [x, y, z],
                    at: (cx + x * near * f.height, cy + y * near * f.height),
                    near,
                    rgb: ink(&custom, tone, 0.8 * (stretch - 0.45)),
                    light: fog * (0.62 + 0.30 * level + 1.7 * stretch),
                }
            })
            .collect();
        draw(out, f, &net.grid, &nodes, |[a, b]| {
            let (a, b) = (a as usize, b as usize);
            let line = if a / cols == b / cols { a / cols } else { a % cols };
            if line.is_multiple_of(BOLD_EVERY) { 1.25 } else { 0.55 }
        });
        self.meshes = net;
        FeedbackParams::zeroed()
    }

    // ------------------------------------------------------------------
    // Malla formas: una sola superficie que se vuelve esfera, dona, nudo,
    // cubo… En el golpe se infla, se retuerce y se acomoda en otra; las notas
    // empujan su piel hacia afuera.
    // ------------------------------------------------------------------

    pub(super) fn mesh_shapes(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let dt = self.dt;
        let sens = f.sens();
        let level = f.analysis.level.clamp(0.0, 1.0);
        let bass = self.average(0, 4);
        self.orbs.turn += dt * cfg.shapes_spin * (0.35 + 0.35 * level);

        let mut net = std::mem::take(&mut self.meshes);
        // Múltiplos de 4: las esquinas del cubo y del diamante caen en puntos.
        let bands = (2 * cfg.mesh_detail as usize).next_multiple_of(4);
        let (cols, rows) = ((bands * 5 / 2).next_multiple_of(4), bands + 1);
        net.fit_grid((cols, rows), true);
        net.age += dt;
        if net.knots.is_empty() {
            net.knots.resize(cols * rows, Knot::default());
            aim(&mut net.knots, (cols, rows), net.figure);
            for knot in &mut net.knots {
                knot.at = knot.goal;
            }
        }
        let place = |n: usize| ((n % cols) as f32 / cols as f32, (n / cols) as f32 / bands as f32);
        // Música sin golpes marcados: la figura cambia de todos modos.
        let due = net.age > cfg.shapes_hold && f.analysis.beat;
        let late = net.age > cfg.shapes_hold * 3.0 + 4.0 && level > 0.05;
        if due || late {
            // Cualquiera menos la que ya estaba.
            let skip = 1 + (self.random() * (FIGURES - 1) as f32) as usize;
            net.figure = (net.figure + skip.min(FIGURES - 1)) % FIGURES;
            net.age = 0.0;
            aim(&mut net.knots, (cols, rows), net.figure);
            let force = cfg.shapes_scatter * (0.7 + 0.9 * f.analysis.beat_strength.clamp(0.0, 1.0));
            let phase = self.random() * TAU;
            for (n, knot) in net.knots.iter_mut().enumerate() {
                let (u, v) = place(n);
                // El empujón cambia de a poco de un punto a otro: no la rompe.
                let wave = (2.0 * TAU * u + phase).sin() * (TAU * v + phase).cos();
                // Lo que traía se olvida: dos cambios seguidos no se suman.
                knot.speed = scale(knot.at, force * (1.0 + 1.3 * wave));
                knot.speed = add(knot.speed, cross([0.0, 1.0, 0.0], knot.at), 1.6 * force * wave);
            }
        }

        let bands: [f32; ECHO_BANDS] =
            std::array::from_fn(|i| self.echo_soft(i as f32 / (ECHO_BANDS - 1) as f32, 0.0));
        let swell = 1.0 + 0.08 * sens * bass + 0.07 * self.kick;
        let mut notes = Vec::with_capacity(net.knots.len());
        for (n, knot) in net.knots.iter_mut().enumerate() {
            let (u, v) = place(n);
            let middle = (2.0 * v - 1.0).abs();
            let band = pick(&bands, 0.62 * (2.0 * u - 1.0).abs() + 0.38 * middle);
            // En los polos se juntan muchos puntos: ahí no se levanta.
            let note = band * band * (1.0 - middle.powi(6));
            notes.push(note);
            // El cambio la recorre de un extremo al otro.
            let gather = ((net.age - 0.04 - 0.18 * v) / 0.32).clamp(0.0, 1.0);
            let skin = soft(0.42 * sens * note, 0.24);
            let want = add(add(scale(knot.goal, swell), knot.normal, skin), knot.at, -1.0);
            let drag = (-dt * (2.0 + 9.0 * gather)).exp();
            knot.speed = scale(add(knot.speed, want, 110.0 * gather * gather * dt), drag);
            knot.at = add(knot.at, knot.speed, dt);
            let far = length(knot.at);
            if far > 1.9 {
                knot.at = scale(knot.at, 1.9 / far);
            }
        }

        let view = self.orb_view(f.min_dim() * 0.385, f.center());
        let custom = palette::custom(cfg);
        let nodes: Vec<Node> = net
            .knots
            .iter()
            .zip(&notes)
            .enumerate()
            .map(|(n, (knot, note))| {
                let (at, z, near) = view.project(knot.at);
                let (_, v) = place(n);
                let rush = (length(knot.speed) * 0.35).min(1.0);
                let tone = self.hue + 0.22 * (2.0 * v - 1.0).abs() + 0.35 * note + 0.12 * rush;
                let light = 0.95 + 0.35 * level + 1.1 * note + 0.25 * rush;
                Node {
                    eye: view.turn(knot.at),
                    at,
                    near,
                    rgb: ink(&custom, tone, 0.2 * rush),
                    light: light * depth(z),
                }
            })
            .collect();
        draw(out, f, &net.grid, &nodes, |_| 1.0);
        self.meshes = net;
        FeedbackParams::zeroed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AnalysisFrame;
    use crate::visual::VisualCfg;

    const MESHES: [VisualPreset; 4] = [
        VisualPreset::MeshBubble,
        VisualPreset::MeshPulse,
        VisualPreset::MeshSheet,
        VisualPreset::MeshShapes,
    ];

    /// La esfera cierra: cada arista une dos caras (Euler: V − A + C = 2).
    #[test]
    fn geodesic_is_closed() {
        for n in [1, 5, 20] {
            let mesh = Mesh::geodesic(n);
            assert_eq!(mesh.points.len(), 10 * n * n + 2);
            assert_eq!(mesh.points.len() + mesh.faces.len(), mesh.edges.len() + 2);
            assert!(mesh.shared.iter().all(|&faces| faces == 2), "detalle {n}");
        }
    }

    /// Todas las figuras caben en la pantalla y su `u` da la vuelta.
    #[test]
    fn figures_fit_and_wrap() {
        for which in 0..FIGURES {
            for k in 0..=400 {
                let (u, v) = ((k % 20) as f32 / 20.0, (k / 20) as f32 / 20.0);
                assert!(length(figure(which, u, v)) < 1.25, "figura {which}");
                let seam = add(figure(which, 0.0, v), figure(which, 1.0, v), -1.0);
                assert!(length(seam) < 1e-3, "figura {which} no cierra");
            }
        }
    }

    /// Con audio al máximo, ajustes extremos y cuadros largos nada se va a
    /// infinito ni pasa del presupuesto de vértices.
    #[test]
    fn meshes_stay_finite_and_in_budget() {
        let loud = AnalysisFrame {
            bands: vec![1.0; 64],
            level: 1.0,
            beat: true,
            beat_strength: 1.0,
            ..AnalysisFrame::default()
        };
        // Cada escena por su lado: en serie tardan mucho sin optimizar.
        std::thread::scope(|scope| {
            for preset in MESHES {
                let loud = &loud;
                scope.spawn(move || {
                    let mut cfg = VisualCfg::defaults_for(preset);
                    cfg.sensitivity = 20.0;
                    cfg.mesh_detail = u32::MAX;
                    cfg.mesh_style = FACETS;
                    cfg.sphere_rings = u32::MAX;
                    cfg.sphere_bulge = 99.0;
                    cfg.particles_shock = 99.0;
                    cfg.particles_tension = 0.0;
                    cfg.shapes_hold = 0.0;
                    cfg.shapes_scatter = 99.0;
                    cfg.clamp();
                    let mut stage = StageState::new();
                    let mut out = Vec::new();
                    for i in 0..40 {
                        out.clear();
                        // De ventana normal a ultra ancha, sin reiniciar.
                        let width = if i < 30 { 1920.0 } else { 3840.0 };
                        let frame = Frame {
                            analysis: loud,
                            cfg: &cfg,
                            width,
                            height: 1080.0,
                            time: i as f32 * 0.1,
                            dt: 0.1,
                            ppp: 1.0,
                        };
                        stage.build(&mut out, &frame);
                        assert!(!out.is_empty(), "{preset:?} no dibuja");
                        assert!(out.len() <= MAX_VERTICES, "{preset:?} {}", out.len());
                        let finite =
                            |v: &Vertex| v.position.iter().chain(&v.color).all(|n| n.is_finite());
                        assert!(out.iter().all(finite), "{preset:?} cuadro {i}");
                    }
                });
            }
        });
    }
}
