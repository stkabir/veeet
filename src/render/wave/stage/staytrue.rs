//! Stay True: el logo apilado. Arriba el símbolo, dos tablas unidas por una
//! cuña; abajo el nombre. Se ve entero, en barras o hecho de partículas; con su
//! contorno y con ondas se dibuja en [`super::ripple`].

use super::image::{Look, Sample};
use super::logo::{self, BOARD, SYMBOL, WEDGE, WEDGE_IN, WEDGE_OUT};
use super::ripple::Ripples;
use super::*;
use crate::visual::VisualCfg;
use std::sync::LazyLock;

/// Colores del logo sobre fondo oscuro: tabla izquierda, tabla derecha, cuña y
/// nombre.
const LEFT: [u8; 3] = [90, 11, 153];
const RIGHT: [u8; 3] = [5, 148, 107];
const KEY: [u8; 3] = [244, 241, 222];
const NAME: [u8; 3] = [16, 185, 129];
/// Media altura de la cuña en el centro y en la orilla, con el ancho de cada
/// ala como unidad.
const INNER: f32 = WEDGE_IN / WEDGE;
const OUTER: f32 = WEDGE_OUT / WEDGE;
/// Renglón del nombre: de ahí se estiran las letras.
const BASE: f32 = 151.0;
/// Franjas de cada ala, de arriba a abajo.
const SLATS: usize = 22;
/// Ondas que caben entre el símbolo y la orilla de la pantalla.
const SHELLS: usize = 44;
/// Segundos que tarda una onda en salir, a velocidad 1.
const TRAVEL: f32 = 1.0;
/// Separación de las barras del nombre.
const BAR: f32 = 5.0;
/// Puntos del estilo partículas.
const DOTS: usize = 16_000;

pub(super) struct StayTrue {
    /// Aleteos recientes (el primero es el actual), uno por cuadro de 60 Hz.
    flaps: VecDeque<f32>,
    tick: f32,
    flow: f32,
    /// Ángulo de las alas y su velocidad: un resorte que empuja el golpe.
    pub(super) wing: f32,
    speed: f32,
    pub(super) ripples: Ripples,
}

impl StayTrue {
    pub(super) fn new() -> Self {
        Self {
            flaps: VecDeque::new(),
            tick: 0.0,
            flow: 0.0,
            wing: 0.0,
            speed: 0.0,
            ripples: Ripples::default(),
        }
    }

    pub(super) fn clear(&mut self) {
        self.flaps.clear();
        self.wing = 0.0;
        self.speed = 0.0;
    }

    pub(super) fn flap_at(&self, age: f32) -> f32 {
        let Some(last) = self.flaps.len().checked_sub(1) else { return 0.0 };
        self.flaps[((age * 60.0) as usize).min(last)]
    }
}

/// Tabla izquierda, tabla derecha, cuña y nombre. Con los personalizados, A y
/// B son las tablas y C la cuña; el nombre toma el de la derecha, más claro.
pub(super) fn colors(cfg: &VisualCfg) -> [[f32; 3]; 4] {
    match palette::custom(cfg) {
        Some([a, b, c]) => [a, b, c, b.map(|v| (v * 1.25 + 0.03).min(1.0))],
        None => [LEFT, RIGHT, KEY, NAME].map(palette::rgb8),
    }
}

/// Tramos del símbolo a `y` de su centro: desde, hasta y qué color de
/// [`colors`] llevan.
fn symbol_spans(y: f32) -> Vec<(f32, f32, usize)> {
    let y = y.abs();
    if y > BOARD {
        return Vec::new();
    }
    // Donde empieza la cuña de cada lado.
    let key = if y <= WEDGE_IN {
        0.0
    } else {
        ((y - WEDGE_IN) / (WEDGE_OUT - WEDGE_IN) * WEDGE).min(WEDGE)
    };
    let mut spans = vec![(-BOARD, -WEDGE, 0), (WEDGE, BOARD, 1)];
    if key > 0.0 {
        spans.extend([(-key, 0.0, 0), (0.0, key, 1)]);
    }
    if key < WEDGE {
        spans.extend([(-WEDGE, -key, 2), (key, WEDGE, 2)]);
    }
    spans
}

/// Barra del nombre: su lugar y los tramos que ocupa.
type Bar = (f32, Vec<(f32, f32)>);

/// Todo el logo en renglones: su altura y sus tramos con color.
type Row = (f32, Vec<(f32, f32, usize)>);

fn rows(step: f32) -> impl Iterator<Item = Row> {
    let count = (2.0 * logo::HALF.1 / step) as i32;
    (0..=count).map(move |i| {
        let y = (i as f32 - count as f32 * 0.5) * step;
        let mut spans = symbol_spans(y - SYMBOL.1);
        spans.extend(logo::spans(y, false).into_iter().map(|(a, b)| (a, b, 3)));
        (y, spans)
    })
}

/// Puntos parejos sobre todo el logo, con el alto del logo como unidad, y la
/// separación entre ellos.
pub(super) fn samples(colors: &[[f32; 3]; 4]) -> (Vec<Sample>, f32) {
    let tall = 2.0 * logo::HALF.1;
    let area: f32 = rows(1.0).flat_map(|(_, s)| s).map(|(a, b, _)| b - a).sum();
    let step = (area / DOTS as f32).sqrt();
    let mut dots = Vec::with_capacity(DOTS);
    for (row, (y, spans)) in rows(step).enumerate() {
        // Renglones intercalados, como un panal.
        let shift = 0.5 * (row % 2) as f32;
        for (from, to, color) in spans {
            let first = (from / step - shift).ceil() as i32;
            let last = ((to / step - shift).ceil() as i32).max(first);
            for i in first..last {
                dots.push((((i as f32 + shift) * step / tall, y / tall), colors[color]));
            }
        }
    }
    (dots, 0.5 * step / tall)
}

/// Dónde y de qué tamaño se dibuja el logo en pantalla.
pub(super) struct Place {
    /// Centro del logo y pixeles por unidad.
    at: (f32, f32),
    pub(super) unit: f32,
}

impl Place {
    pub(super) fn put(&self, x: f32, y: f32) -> (f32, f32) {
        (self.at.0 + x * self.unit, self.at.1 + y * self.unit)
    }

    /// Punto de la cuña: `x` 0 centro y 1 orilla, `v` -1 arriba y 1 abajo.
    /// `angle` abre las alas hacia la cámara.
    fn wing(&self, side: f32, x: f32, v: f32, size: f32, angle: f32) -> (f32, f32) {
        let y = v * (INNER + (OUTER - INNER) * x);
        let (sin, cos) = angle.sin_cos();
        let near = 2.6 / (2.6 - (x * sin).clamp(-1.5, 1.5)) * size * WEDGE;
        self.put(SYMBOL.0 + side * x * cos * near, SYMBOL.1 + y * near)
    }

    /// Como [`Self::wing`], con el punto en las medidas del logo.
    pub(super) fn key(&self, p: (f32, f32), size: f32, angle: f32) -> (f32, f32) {
        let x = p.0.abs() / WEDGE;
        let v = p.1 / WEDGE / (INNER + (OUTER - INNER) * x);
        self.wing(p.0.signum(), x, v, size, angle)
    }
}

fn quad(out: &mut Vec<Vertex>, p: [(f32, f32); 4], c: [[f32; 4]; 4]) {
    push_tri(out, p[0], p[1], p[2], c[0], c[1], c[2]);
    push_tri(out, p[0], p[2], p[3], c[0], c[2], c[3]);
}

impl StageState {
    pub(super) fn staytrue(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let bass = self.average(0, 4) * f.sens().min(4.0);
        self.flap(f);
        let fit = (f.height * 0.66 / (2.0 * logo::HALF.1)).min(f.width * 0.74 / 747.0);
        let pulse = 1.0 + 0.05 * bass.min(1.5) + 0.03 * self.kick;
        let place = Place { at: f.center(), unit: fit * cfg.staytrue_size * pulse };
        match cfg.staytrue_style {
            2 => {
                self.logo_field(out, f, &place);
                self.logo_nested(out, f, &place);
            }
            3 => {
                self.logo_rings(out, f, &place);
                // Estela corta: los anillos dejan luz a su paso.
                return FeedbackParams {
                    zoom: 1.002_f32.powf(self.frames()),
                    ..self.trail(0.80, 1.15)
                };
            }
            4 => {
                let tint = colors(cfg);
                self.gather_logo(tint, f.width / f.height);
                let look = Look {
                    scale: place.unit * 2.0 * logo::HALF.1,
                    burst: 0.80 * cfg.staytrue_flap,
                    ripple: 0.75 * cfg.staytrue_waves,
                    effect: 1,
                    dot: 1.2,
                    painted: false,
                };
                self.cloud(out, f, &look);
            }
            style => {
                self.logo_field(out, f, &place);
                self.logo_symbol(out, f, &place, style == 1);
                self.logo_name(out, f, &place, style == 1);
            }
        }
        FeedbackParams::zeroed()
    }

    /// Las alas se abren de golpe y regresan con rebote.
    fn flap(&mut self, f: &Frame<'_>) {
        let (cfg, dt, kick) = (f.cfg, self.dt, self.kick);
        let level = f.analysis.level.clamp(0.0, 1.0);
        let state = &mut self.staytrue;
        if f.analysis.beat {
            state.speed += cfg.staytrue_flap * (6.0 + 7.0 * f.analysis.beat_strength);
        }
        let idle = 0.10 * cfg.staytrue_flap * (0.4 + level) * (f.time * 1.7).sin();
        for _ in 0..4 {
            let h = dt * 0.25;
            state.speed += ((idle - state.wing) * 150.0 - state.speed * 11.0) * h;
            state.wing += state.speed * h;
        }
        state.wing = state.wing.clamp(-1.0, 1.1);
        state.tick += dt * 60.0;
        while state.tick >= 1.0 || state.flaps.is_empty() {
            state.flaps.push_front(state.wing);
            state.tick = (state.tick - 1.0).max(0.0);
        }
        state.flaps.truncate(ECHO_LEN);
        let pace = cfg.staytrue_speed * (0.55 + 0.55 * level + 0.7 * kick);
        state.flow = (state.flow + dt * pace * SHELLS as f32 * 0.16 / TRAVEL).rem_euclid(2.0);
        state.ripples.advance(pace, dt);
    }

    /// Sonido en la orilla de la cuña: graves en medio, agudos en las esquinas.
    pub(super) fn rim(&self, v: f32, age: f32) -> f32 {
        let at = |v: f32| self.echo_soft(v.abs().min(1.0), age);
        0.4 * at(v) + 0.3 * (at(v - 0.14) + at(v + 0.14))
    }

    /// Cuánto separa el golpe las dos tablas; la cuña las vuelve a juntar.
    pub(super) fn split(&self) -> f32 {
        7.0 * self.staytrue.wing.max(0.0)
    }

    /// Ondas con la silueta de la cuña que salen de atrás del símbolo, de la
    /// más lejana a la más cercana. Cada una repite lo que la cuña hacía cuando
    /// salió.
    fn logo_field(&self, out: &mut Vec<Vertex>, f: &Frame<'_>, place: &Place) {
        let cfg = f.cfg;
        if cfg.staytrue_waves < 0.01 {
            return;
        }
        let sens = f.sens().min(4.0);
        let [left, right, ..] = colors(cfg);
        let flow = self.staytrue.flow;
        let reach = {
            // Tamaño con el que la silueta tapa las esquinas de la pantalla.
            let unit = place.unit * WEDGE;
            let across = f.width * 0.5 / unit;
            let up = (f.height * 0.5 / unit + SYMBOL.1.abs() / WEDGE) / INNER;
            across.max(up) * 1.40
        };
        for shell in (0..=SHELLS).rev() {
            let k = (shell as f32 + flow.fract()) / SHELLS as f32;
            // Más juntas cerca del símbolo.
            let size = 1.4 + (reach - 1.4).max(0.5) * k.powf(1.35);
            let age = k * TRAVEL / cfg.staytrue_speed.max(0.2);
            let angle = self.staytrue.flap_at(age) * 0.55 * (1.0 - k);
            // Alternan claro y oscuro; `flow` da dos pasos por ciclo para que
            // el cambio no salte.
            let odd = (shell as i32 + flow.floor() as i32) & 1 == 1;
            let relief = if odd { 1.0 } else { 0.72 };
            for (side, rgb) in [(-1.0_f32, left), (1.0, right)] {
                // Tenues: el logo va encima y se tiene que leer.
                let color = |v: f32| {
                    let e = self.rim(v, age) * sens.min(2.0);
                    let wave = 0.11 + 0.60 * e + 0.15 * e * e;
                    scale_rgb(rgb, wave * cfg.staytrue_waves * relief * (1.0 - 0.45 * k))
                };
                let grow = |v: f32| {
                    1.0 + (0.24 * sens * self.rim(v, age)).min(0.6) * cfg.staytrue_waves.min(1.0)
                };
                for i in 0..SLATS {
                    let v = |i: usize| i as f32 / SLATS as f32 * 2.0 - 1.0;
                    let (v0, v1) = (v(i), v(i + 1));
                    let corners = [
                        place.wing(side, 0.0, v0, size, angle),
                        place.wing(side, grow(v0), v0, size, angle),
                        place.wing(side, grow(v1), v1, size, angle),
                        place.wing(side, 0.0, v1, size, angle),
                    ];
                    let (a, b) = (color(v0), color(v1));
                    quad(out, corners, [a, a, b, b]);
                }
            }
        }
    }

    /// Las tablas y la cuña.
    fn logo_symbol(&self, out: &mut Vec<Vertex>, f: &Frame<'_>, place: &Place, bars: bool) {
        let cfg = f.cfg;
        let sens = f.sens().min(4.0);
        let kick = self.kick;
        let [left, right, key, _] = colors(cfg);
        let split = self.split();
        let wing = self.staytrue.wing;
        let angle = wing * 0.80;
        for (side, rgb) in [(-1.0_f32, left), (1.0, right)] {
            let board = |x: f32, y: f32| {
                place.put(SYMBOL.0 + side * (split + x * BOARD), SYMBOL.1 + y * BOARD)
            };
            // El sonido cruza las tablas de la cuña hacia afuera.
            const CELLS: usize = 10;
            let color = |x: f32, y: f32| {
                let r = (x * x + y * y).sqrt();
                let e = self.echo_soft(0.10 + 0.45 * y.abs(), r * 0.16) * sens.min(2.0);
                scale_rgb(rgb, 1.0 + 0.50 * cfg.staytrue_waves.min(1.5) * e.min(1.0))
            };
            for i in 0..CELLS {
                for j in 0..2 * CELLS {
                    let x = |i: usize| i as f32 / CELLS as f32;
                    let y = |j: usize| j as f32 / CELLS as f32 - 1.0;
                    let p =
                        [(x(i), y(j)), (x(i + 1), y(j)), (x(i + 1), y(j + 1)), (x(i), y(j + 1))];
                    quad(out, p.map(|(x, y)| board(x, y)), p.map(|(x, y)| color(x, y)));
                }
            }
        }

        // La cuña. Un ala inclinada recibe la luz distinto.
        let edge = |v: f32, age: f32| 1.0 + (0.22 * sens * self.rim(v, age)).min(0.5);
        let light = |x: f32| (0.95 + 0.03 * kick - 0.25 * angle.abs() * (1.0 - x)).max(0.2);
        for side in [-1.0_f32, 1.0] {
            let v = |i: usize| i as f32 / SLATS as f32 * 2.0 - 1.0;
            if bars {
                // Un ecualizador recortado con la silueta: graves al centro.
                const BARS: usize = 9;
                for i in 0..BARS {
                    let (x0, x1) = (i as f32 / BARS as f32, (i as f32 + 0.68) / BARS as f32);
                    let e = self.echo_soft((i as f32 + 0.5) / BARS as f32, 0.0) * sens;
                    let v = (0.40 + 1.05 * e).min(1.5);
                    let c = scale_rgb(key, light(x0));
                    let corner = |x: f32, v: f32| place.wing(side, x + 0.018, v, 1.0, angle);
                    let corners = [corner(x0, -v), corner(x1, -v), corner(x1, v), corner(x0, v)];
                    quad(out, corners, [c; 4]);
                }
            } else {
                for i in 0..SLATS {
                    let (v0, v1) = (v(i), v(i + 1));
                    let corners = [
                        place.wing(side, 0.0, v0, 1.0, angle),
                        place.wing(side, edge(v0, 0.0), v0, 1.0, angle),
                        place.wing(side, edge(v1, 0.0), v1, 1.0, angle),
                        place.wing(side, 0.0, v1, 1.0, angle),
                    ];
                    let (a, b) = (scale_rgb(key, light(0.0)), scale_rgb(key, light(1.0)));
                    quad(out, corners, [a, b, b, a]);
                }
            }
        }
    }

    /// Cuánto suena la banda de una letra: graves en medio y agudos a los lados.
    fn letter(&self, f: &Frame<'_>, x: f32) -> f32 {
        let u = x.abs() / logo::HALF.0;
        // Promedio amplio: una nota sola levanta la letra pareja, sin picos.
        let near = |d: f32| self.echo_soft((0.85 * u + d).abs(), 0.0);
        let e = 0.28 * near(0.0)
            + 0.22 * (near(-0.07) + near(0.07))
            + 0.14 * (near(-0.14) + near(0.14));
        (e * f.sens().min(4.0)).min(1.2)
    }

    /// Lugar en pantalla de un punto del nombre, que crece desde el renglón.
    pub(super) fn name_point(&self, f: &Frame<'_>, place: &Place, p: (f32, f32)) -> (f32, f32) {
        let tall = 1.0 + 0.16 * f.cfg.staytrue_flap * self.letter(f, p.0);
        place.put(p.0, BASE + (p.1 - BASE) * tall)
    }

    /// El nombre. Sus letras crecen desde el renglón con la banda que les toca.
    fn logo_name(&self, out: &mut Vec<Vertex>, f: &Frame<'_>, place: &Place, bars: bool) {
        let cfg = f.cfg;
        let [.., name] = colors(cfg);
        let put = |x: f32, y: f32, tall: f32| place.put(x, BASE + (y - BASE) * tall);
        if bars {
            static BARS: LazyLock<Vec<Bar>> = LazyLock::new(|| {
                let count = (2.0 * logo::HALF.0 / BAR) as usize;
                (0..count)
                    .map(|i| (i as f32 + 0.5) * BAR - logo::HALF.0)
                    .map(|x| (x, logo::spans(x, true)))
                    .collect()
            });
            for (x, spans) in BARS.iter() {
                let e = self.letter(f, *x);
                let tall = 1.0 + 0.45 * cfg.staytrue_flap * e;
                let c = scale_rgb(name, 0.80 + 0.35 * e);
                let (a, b) = (x - 0.36 * BAR, x + 0.36 * BAR);
                for &(top, low) in spans {
                    let corners = [
                        put(a, top, tall),
                        put(b, top, tall),
                        put(b, low, tall),
                        put(a, low, tall),
                    ];
                    quad(out, corners, [c; 4]);
                }
            }
        } else {
            let side = |x: f32| {
                let e = self.letter(f, x);
                (1.0 + 0.16 * cfg.staytrue_flap * e, scale_rgb(name, 1.0 + 0.20 * e))
            };
            for column in logo::COLUMNS.iter() {
                let (a, b) = (column.x, column.x + column.wide);
                let ((tall_a, color_a), (tall_b, color_b)) = (side(a), side(b));
                for (l, r) in &column.spans {
                    let corners = [
                        put(a, l[0], tall_a),
                        put(b, r[0], tall_b),
                        put(b, r[1], tall_b),
                        put(a, l[1], tall_a),
                    ];
                    quad(out, corners, [color_a, color_b, color_b, color_a]);
                }
            }
        }
    }
}
