//! Imagen: una foto o un logo hechos de puntos de luz que se mueven con la
//! música y siempre vuelven a formar la imagen. Stay True arma su logo con la
//! misma nube.

use super::swarm::length;
use super::*;
use crate::picture::{ImageData, Pixels};

struct Dot {
    /// Lugar en la imagen, con el centro en 0 y el alto de la pantalla en 1.
    home: (f32, f32),
    at: [f32; 3],
    speed: [f32; 3],
    rgb: [f32; 3],
    /// Luz del punto en la imagen, 0..1: su altura en el efecto profundidad.
    light: f32,
    seed: f32,
}

/// De dónde salieron los puntos: si cambia, se arman otra vez.
enum Source {
    /// Imagen de la escena y cuántos puntos.
    Image(ImageData, u32),
    /// Logo de Stay True, con sus colores.
    Logo([[f32; 3]; 4]),
}

/// Cómo se mueve y se pinta la nube.
pub(super) struct Look {
    /// Pixeles por unidad de `home`.
    pub scale: f32,
    /// Fuerza del golpe y de los anillos de sonido.
    pub burst: f32,
    pub ripple: f32,
    /// 0 onda, 1 explosión, 2 profundidad.
    pub effect: u32,
    /// Tamaño de los puntos; con 1 casi se tocan.
    pub dot: f32,
    /// Con los colores de la paleta en vez de los propios.
    pub painted: bool,
}

pub(super) struct Picture {
    source: Option<Source>,
    dots: Vec<Dot>,
    /// Media distancia entre puntos, en altos de pantalla y a tamaño 1.
    gap: f32,
    turn: f32,
    /// Luz media de la imagen: el relieve sube y baja a partir de ahí.
    middle: f32,
    /// Segundos desde que se armó: al principio los puntos llegan volando.
    age: f32,
}

impl Picture {
    pub(super) fn new() -> Self {
        Self { source: None, dots: Vec::new(), gap: 0.0, turn: 0.0, middle: 0.5, age: 0.0 }
    }

    pub(super) fn clear(&mut self) {
        self.source = None;
        self.dots.clear();
    }
}

fn luma(rgb: [f32; 3]) -> f32 {
    0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]
}

/// Color y opacidad en `(u, v)`, interpolados.
fn read(pixels: &Pixels, u: f32, v: f32) -> ([f32; 3], f32) {
    let (w, h) = (pixels.width as i32, pixels.height as i32);
    let (x, y) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
    let (i, j) = (x.floor(), y.floor());
    let (fu, fv) = (x - i, y - j);
    let mut rgb = [0.0; 3];
    let mut alpha = 0.0;
    for (dx, dy, k) in [
        (0, 0, (1.0 - fu) * (1.0 - fv)),
        (1, 0, fu * (1.0 - fv)),
        (0, 1, (1.0 - fu) * fv),
        (1, 1, fu * fv),
    ] {
        let at = |v: f32, d: i32, max: i32| (v as i32 + d).clamp(0, max - 1);
        let n = ((at(j, dy, h) * w + at(i, dx, w)) * 4) as usize;
        let pixel = &pixels.rgba[n..n + 4];
        let a = pixel[3] as f32 / 255.0 * k;
        for c in 0..3 {
            rgb[c] += pixel[c] as f32 / 255.0 * a;
        }
        alpha += a;
    }
    (rgb.map(|c| c / alpha.max(1e-4)), alpha)
}

/// Lugar y color de un punto de la nube.
pub(super) type Sample = ((f32, f32), [f32; 3]);

/// Reparte hasta `count` puntos sobre lo visible de la imagen: su lugar, su
/// color y la separación entre ellos.
fn scatter(pixels: &Pixels, count: u32) -> (Vec<Sample>, f32) {
    let total = (pixels.width * pixels.height) as f32;
    let (mut seen, mut light) = (0.0, 0.0);
    for p in pixels.rgba.as_chunks::<4>().0 {
        if p[3] > 100 {
            seen += 1.0;
            light += luma([p[0], p[1], p[2]].map(|c| c as f32 / 255.0));
        }
    }
    if seen < 1.0 {
        return (Vec::new(), 1.0);
    }
    // Un logo negro no se vería sobre el fondo negro: se dibuja en claro.
    let dark = light / seen < 0.10;
    let aspect = pixels.width as f32 / pixels.height as f32;
    let mut cells = count as f32 * total / seen;
    loop {
        // Filas intercaladas, como un panal: no se notan las columnas.
        let rows = (cells / aspect).sqrt().max(2.0) as usize;
        let cols = ((rows as f32 * aspect) as usize).max(2);
        let mut dots = Vec::new();
        for j in 0..rows {
            let v = (j as f32 + 0.5) / rows as f32;
            for i in 0..cols {
                let u = (i as f32 + 0.25 + 0.5 * (j % 2) as f32) / cols as f32;
                let (rgb, alpha) = read(pixels, u, v);
                if alpha < 0.4 {
                    continue;
                }
                let rgb = if dark { rgb.map(|c| 0.92 - 0.6 * c) } else { rgb };
                // Lo negro no brilla: no gasta puntos.
                if luma(rgb) > 0.02 {
                    dots.push(((u - 0.5, v - 0.5), rgb));
                }
            }
        }
        if dots.len() <= count as usize {
            return (dots, 0.5 / rows as f32);
        }
        cells *= 0.97;
    }
}

impl StageState {
    pub(super) fn picture(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>) -> FeedbackParams {
        let cfg = f.cfg;
        let aspect = f.width / f.height;
        let trail = self.trail(remap_trail(cfg.fx_trail, 0.2, 0.9), 1.0);

        let fresh = !matches!(&self.picture.source, Some(Source::Image(image, points))
            if *points == cfg.image_points && image.same(&cfg.image));
        if fresh {
            self.picture.source = Some(Source::Image(cfg.image.clone(), cfg.image_points));
            // Lo que llega de un archivo ya se revisó al leerlo.
            let Ok(pixels) = cfg.image.pixels() else {
                self.picture.dots.clear();
                return trail;
            };
            let shape = pixels.width as f32 / pixels.height as f32;
            // Que quepa a lo alto y a lo ancho.
            let fit = 0.80_f32.min(0.86 * aspect / shape);
            let (mut spots, gap) = scatter(&pixels, cfg.image_points);
            for ((u, v), _) in &mut spots {
                (*u, *v) = (*u * shape * fit, *v * fit);
            }
            self.gather(spots, gap * fit, aspect);
        }
        let bass = self.average(0, 4) * f.sens().min(4.0);
        let look = Look {
            scale: f.height * cfg.image_size * (1.0 + 0.03 * bass.min(1.5) + 0.02 * self.kick),
            burst: cfg.image_scatter,
            ripple: if cfg.image_effect == 0 { cfg.image_scatter } else { 0.0 },
            effect: cfg.image_effect,
            // Con la raíz, los puntos chicos no apagan la foto ni los grandes
            // la vuelven una mancha.
            dot: cfg.particles_size.sqrt(),
            painted: cfg.image_colors == 1,
        };
        self.cloud(out, f, &look);
        trail
    }

    /// Arma la nube con el logo de Stay True, si no lo tiene ya.
    pub(super) fn gather_logo(&mut self, colors: [[f32; 3]; 4], aspect: f32) {
        if matches!(&self.picture.source, Some(Source::Logo(had)) if *had == colors) {
            return;
        }
        self.picture.source = Some(Source::Logo(colors));
        let (spots, gap) = super::staytrue::samples(&colors);
        self.gather(spots, gap, aspect);
    }

    /// Da a cada punto su lugar. Los que ya estaban vuelan a él.
    fn gather(&mut self, spots: Vec<Sample>, gap: f32, aspect: f32) {
        let first = self.picture.dots.is_empty();
        self.picture.gap = gap;
        let mut dots = std::mem::take(&mut self.picture.dots);
        dots.truncate(spots.len());
        for (i, (home, rgb)) in spots.into_iter().enumerate() {
            if i == dots.len() {
                let (sin, cos) = (self.random() * TAU).sin_cos();
                let far = 0.4 + 0.8 * self.random();
                dots.push(Dot {
                    at: [cos * far * aspect, sin * far, self.random() - 0.5],
                    speed: [0.0; 3],
                    home,
                    rgb,
                    light: 0.0,
                    seed: self.random(),
                });
            }
            let dot = &mut dots[i];
            dot.home = home;
            dot.rgb = rgb;
            dot.light = luma(rgb);
        }
        let light: f32 = dots.iter().map(|d| d.light).sum();
        self.picture.middle = light / dots.len().max(1) as f32;
        self.picture.dots = dots;
        if first {
            self.picture.age = 0.0;
        }
    }

    /// Mueve los puntos y los dibuja.
    pub(super) fn cloud(&mut self, out: &mut Vec<Vertex>, f: &Frame<'_>, look: &Look) {
        let cfg = f.cfg;
        let dt = self.dt;
        self.picture.age += dt;

        let sens = f.sens().min(4.0);
        let level = f.analysis.level.clamp(0.0, 1.0);
        let bass = self.average(0, 4) * sens;
        let bands = self.swell();
        let loose = look.burst;
        let effect = look.effect;
        let middle = self.picture.middle;
        let mut dots = std::mem::take(&mut self.picture.dots);

        if f.analysis.beat && loose > 0.01 {
            let power = loose * (0.4 + 0.6 * f.analysis.beat_strength);
            // La explosión sale de un punto distinto cada vez.
            let from = ((self.random() - 0.5) * 0.5, (self.random() - 0.5) * 0.5);
            for d in &mut dots {
                let any = [0; 3].map(|_| self.random() * 2.0 - 1.0);
                match effect {
                    1 => {
                        let (x, y) = (d.home.0 - from.0, d.home.1 - from.1);
                        let away = (x * x + y * y).sqrt();
                        let push = power * 1.15 * (-away * 3.0).exp() / away.max(0.03);
                        d.speed[0] += x * push + any[0] * 0.22 * power;
                        d.speed[1] += y * push + any[1] * 0.22 * power;
                        d.speed[2] += any[2] * 0.9 * power;
                    }
                    // Golpes muy seguidos no se suman, o los puntos acabarían
                    // detrás de la cámara.
                    2 => {
                        let push = (0.3 + d.light) * power * (0.6 + 0.8 * d.seed);
                        d.speed[2] = d.speed[2].max(push);
                    }
                    _ => {
                        for (speed, any) in d.speed.iter_mut().zip(any) {
                            *speed += 0.12 * power * any;
                        }
                    }
                }
            }
        }

        // Al entrar los jala poco a poco; después, con firmeza.
        let gather = (self.picture.age / 1.4).min(1.0).powi(2);
        // La explosión deja volar los puntos antes de recogerlos.
        let (pull, drag) = if effect == 1 { (55.0, 6.5) } else { (70.0, 9.0) };
        let drag = (-dt * drag).exp();
        for d in &mut dots {
            let (x, y) = d.home;
            let r = (x * x + y * y).sqrt();
            let band = pick(&bands, d.seed);
            let mut goal = [x, y, 0.0];
            match effect {
                1 => {
                    let puff = 1.0 + 0.05 * bass;
                    goal[0] *= puff;
                    goal[1] *= puff;
                    goal[2] = 0.10 * loose * sens * band * (d.seed - 0.3);
                }
                2 => {
                    let deep = (0.28 + 0.35 * bass.min(1.5)) * loose.max(0.2);
                    goal[2] = ((d.light - middle) * deep).min(0.9);
                }
                _ => {}
            }
            if look.ripple > 0.01 {
                // Anillos que salen del centro con lo que sonó hace un
                // instante.
                let u = 0.05 + 0.35 * r;
                let near = |d: f32| self.echo_soft(u, (r * 0.55 + d).max(0.0));
                let e = 0.25 * (near(-0.05) + near(-0.02) + near(0.02) + near(0.05));
                let push = 0.10 * look.ripple * (e * sens).min(1.5).powi(2);
                goal[0] += x / r.max(0.05) * push * 0.8;
                goal[1] += y / r.max(0.05) * push * 0.8;
                // Sin tope, a todo volumen pasarían detrás de la cámara.
                goal[2] += (3.0 * push).min(0.9);
            }
            let stiff = gather * pull * (0.6 + 0.8 * d.seed);
            for ((at, speed), goal) in d.at.iter_mut().zip(&mut d.speed).zip(goal) {
                *speed = (*speed + (goal - *at) * stiff * dt) * drag;
                *at += *speed * dt;
            }
        }

        // La cámara se mece; en profundidad más, para que se note el relieve.
        self.picture.turn += dt * (0.5 + 0.6 * level);
        let turn = self.picture.turn;
        let sway = if effect == 2 { 0.42 } else { 0.10 };
        let (sin_y, cos_y) = (sway * turn.sin()).sin_cos();
        let (sin_x, cos_x) = (sway * 0.45 * (turn * 0.73).cos()).sin_cos();
        let (cx, cy) = f.center();
        let scale = look.scale;
        let custom = palette::custom(cfg);
        let half = self.picture.gap * scale * 0.80 * look.dot;
        // Dos vueltas: la mitad de enfrente tapa a la de atrás.
        for front in [false, true] {
            for d in &dots {
                let [x, y, z] = d.at;
                let (x, z) = (x * cos_y + z * sin_y, z * cos_y - x * sin_y);
                let (y, z) = (y * cos_x - z * sin_x, y * sin_x + z * cos_x);
                if (z > 0.0) != front || z > 1.6 {
                    continue;
                }
                let near = 2.0 / (2.0 - z);
                let speed = (length(d.speed) * 0.5).min(1.0);
                let band = pick(&bands, d.seed);
                let rgb = if look.painted {
                    let tone = self.hue + 0.55 * d.light + 0.25 * d.home.0;
                    palette::paint(&custom, tone).map(|c| c * (0.25 + 0.95 * d.light))
                } else {
                    d.rgb
                };
                let rgb = rgb.map(|c| c + (1.0 - c) * 0.35 * speed);
                let k = 0.74 + 0.35 * band * sens.min(2.0) + 0.4 * speed + 0.5 * z.clamp(-0.5, 0.3);
                let at = (cx + x * near * scale, cy + y * near * scale);
                push_quad(out, at, (half * near).max(0.5), scale_rgb(rgb, k));
            }
        }
        self.picture.dots = dots;
    }
}
