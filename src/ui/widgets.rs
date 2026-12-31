//! Controles del dock pintados a mano: riel de slider, interruptor,
//! pestañas, chips de preset, botones de icono y glifos.

use std::ops::RangeInclusive;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use super::describe::describe;
use super::theme::{
    BRAND_BLUE, BRAND_VIOLET, EDGE_HOVER, EDGE_REST, INK, INK_FAINT, INK_MUTED, INK_SOFT,
    ON_ACCENT, WELL, body, display, hairline, mono, with_alpha,
};
use crate::config::VisualPreset;

/// Línea tenue bajo un campo que explica qué cambia en la escena.
fn description(ui: &mut Ui, desc: Option<&str>) {
    if let Some(text) = desc {
        ui.add(egui::Label::new(RichText::new(text).font(body(9.5)).color(INK_FAINT)).wrap());
    }
}

pub fn fmt_2_dec(v: f64) -> String {
    format!("{v:.2}")
}

pub fn fmt_3_dec(v: f64) -> String {
    format!("{v:.3}")
}

/// Segundos con un decimal.
pub fn fmt_secs(v: f64) -> String {
    format!("{v:.1} s")
}

/// Segundos enteros.
pub fn fmt_secs_int(v: f64) -> String {
    format!("{} s", v.round() as i64)
}

/// Multiplicador.
pub fn fmt_times(v: f64) -> String {
    format!("{v:.2}×")
}

pub fn fmt_int(v: f64) -> String {
    format!("{}", v.round() as i64)
}

/// Lo que valía un ajuste antes de los cambios sin guardar.
pub enum Was {
    Text(String),
    Color([u8; 3]),
    /// Cambió, pero su valor anterior no se puede escribir (una imagen).
    Other,
}

/// Etiqueta de un control y, si tiene cambios sin guardar, lo que valía.
pub struct Title<'a> {
    text: &'a str,
    was: Option<Was>,
}

impl<'a> Title<'a> {
    pub fn new(text: &'a str, was: Option<Was>) -> Self {
        Self { text, was }
    }
}

impl<'a> From<&'a str> for Title<'a> {
    fn from(text: &'a str) -> Self {
        Self { text, was: None }
    }
}

/// Punto violeta de lo que cambió, a la derecha de `label`. Con el puntero
/// sobre `row` dice además lo que valía, sin pasar de `right`.
pub fn mark_changed(ui: &Ui, was: Option<&Was>, label: Rect, right: f32, row: Rect) {
    let Some(was) = was else { return };
    let dot = pos2(label.right() + 8.0, label.center().y);
    ui.painter().circle_filled(dot, 3.0, BRAND_VIOLET);
    if !ui.rect_contains_pointer(row) {
        return;
    }
    let text = match was {
        Was::Text(value) => format!("antes {value}"),
        Was::Color(_) => "antes".to_owned(),
        Was::Other => "cambió".to_owned(),
    };
    let left = dot.x + 8.0;
    let mut job =
        egui::text::LayoutJob::single_section(text, egui::TextFormat::simple(mono(9.5), INK_SOFT));
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - 6.0 - left).max(0.0));
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let size = galley.size();
    ui.painter().galley(pos2(left, dot.y - size.y * 0.5), galley, INK_SOFT);
    if let Was::Color([r, g, b]) = *was {
        let chip = Rect::from_center_size(pos2(left + size.x + 14.0, dot.y), vec2(16.0, 12.0));
        ui.painter().rect(
            chip,
            3.0,
            Color32::from_rgb(r, g, b),
            Stroke::new(1.0, hairline(EDGE_HOVER)),
            StrokeKind::Outside,
        );
    }
}

const RAIL_HEIGHT: f32 = 4.0;
const THUMB_RADIUS: f32 = 6.0;
/// Distancia en píxeles a la que un imán atrapa el valor.
const MAGNET_PX: f32 = 7.0;

/// Paso "redondo" (1, 2 o 5 × 10ⁿ) de unos 200 pasos por riel.
fn nice_step(span: f32) -> f32 {
    let raw = (span / 200.0).max(1e-6);
    let mag = 10f32.powf(raw.log10().floor());
    let n = raw / mag;
    let k = if n < 1.5 {
        1.0
    } else if n < 3.5 {
        2.0
    } else if n < 7.5 {
        5.0
    } else {
        10.0
    };
    k * mag
}

/// Valores que atraen al pulgar: extremos, cuartos, el 0 y el 1, y los
/// enteros cuando el rango es corto.
fn magnets(min: f32, max: f32) -> Vec<f32> {
    let span = max - min;
    let mut out: Vec<f32> = [0.0, 0.25, 0.5, 0.75, 1.0].iter().map(|f| min + span * f).collect();
    for v in [0.0, 1.0] {
        if v > min && v < max {
            out.push(v);
        }
    }
    if span <= 8.0 {
        let mut i = min.ceil();
        while i <= max {
            out.push(i);
            i += 1.0;
        }
    }
    out
}

/// Ajusta `v` al imán más cercano (si está a menos de `MAGNET_PX`) o al
/// paso redondo. Con Shift el paso es diez veces más fino y no hay imanes.
fn snap(v: f32, min: f32, max: f32, px_per_unit: f32, fine: bool) -> f32 {
    let v = v.clamp(min, max);
    if !fine {
        let best = magnets(min, max)
            .into_iter()
            .map(|m| (m, (v - m).abs() * px_per_unit))
            .filter(|(_, d)| *d < MAGNET_PX)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((m, _)) = best {
            return m;
        }
    }
    let step = nice_step(max - min) * if fine { 0.1 } else { 1.0 };
    ((v / step).round() * step).clamp(min, max)
}

/// Riel fino con relleno de acento y pulgar circular. Magnético: el valor
/// se ajusta a pasos redondos y se pega a los imanes (marcas del riel).
/// Tomar el pulgar no lo mueve; el arrastre es relativo y con Shift va diez
/// veces más lento. Un clic en otro punto del riel salta ahí.
fn rail(
    ui: &mut Ui,
    value: &mut f32,
    range: RangeInclusive<f32>,
    accent: Color32,
    width: f32,
) -> Response {
    let (min, max) = (*range.start(), *range.end());
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(width.max(40.0), 18.0), Sense::click_and_drag());
    let track = rect.x_range().shrink(THUMB_RADIUS);
    let span = (max - min).max(f32::EPSILON);
    let px_per_unit = track.span().max(1.0) / span;
    let fine = ui.input(|i| i.modifiers.shift);
    let anchor_id = response.id.with("anchor");
    let thumb_of = |v: f32| track.min + ((v - min) / span).clamp(0.0, 1.0) * track.span();

    let pressed = response.is_pointer_button_down_on() && ui.input(|i| i.pointer.any_pressed());
    let mut next = None;
    if let Some(pointer) = response.interact_pointer_pos() {
        if pressed || response.clicked() {
            // Lejos del pulgar: salta ahí. Sobre el pulgar: lo toma sin moverlo.
            let start = if (pointer.x - thumb_of(*value)).abs() > THUMB_RADIUS + 3.0 {
                let t = ((pointer.x - track.min) / track.span().max(1.0)).clamp(0.0, 1.0);
                snap(min + t * span, min, max, px_per_unit, fine)
            } else {
                *value
            };
            ui.ctx().data_mut(|d| d.insert_temp(anchor_id, (pointer.x, start)));
            next = Some(start);
        } else if response.dragged() {
            let (x0, v0) = ui
                .ctx()
                .data(|d| d.get_temp::<(f32, f32)>(anchor_id))
                .unwrap_or((pointer.x, *value));
            let gain = if fine { 0.1 } else { 1.0 };
            let raw = v0 + (pointer.x - x0) / px_per_unit * gain;
            next = Some(snap(raw, min, max, px_per_unit, fine));
            if fine {
                // Shift cambia la ganancia: se re-ancla para que no salte.
                ui.ctx().data_mut(|d| d.insert_temp(anchor_id, (pointer.x, raw.clamp(min, max))));
            }
        }
    }
    if let Some(next) = next
        && (next - *value).abs() > f32::EPSILON
    {
        *value = next;
        response.mark_changed();
    }

    let thumb_x = thumb_of(*value);
    let cy = rect.center().y;
    let rail_rect = Rect::from_min_max(
        pos2(track.min, cy - RAIL_HEIGHT * 0.5),
        pos2(track.max, cy + RAIL_HEIGHT * 0.5),
    );
    let fill_rect = Rect::from_min_max(rail_rect.min, pos2(thumb_x, rail_rect.max.y));

    let painter = ui.painter();
    painter.rect_filled(rail_rect, 2.0, WELL);
    painter.rect_stroke(rail_rect, 2.0, Stroke::new(1.0, hairline(EDGE_REST)), StrokeKind::Outside);
    painter.rect_filled(fill_rect, 2.0, accent);
    // Marcas de los imanes, bajo el riel.
    for m in magnets(min, max) {
        let x = thumb_of(m);
        painter.circle_filled(pos2(x, rail_rect.max.y + 3.5), 1.0, hairline(70));
    }

    let engaged = response.hovered() || response.dragged();
    let center = pos2(thumb_x, cy);
    if engaged {
        painter.circle_filled(center, THUMB_RADIUS + 4.0, with_alpha(accent, 34));
    }
    painter.circle_filled(center, THUMB_RADIUS, INK);
    painter.circle_stroke(
        center,
        THUMB_RADIUS,
        Stroke::new(1.5, if engaged { accent } else { ON_ACCENT }),
    );

    if engaged {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Cápsula de valor en Geist Mono: se arrastra para ajuste fino o se hace
/// clic para escribir el número.
fn value_capsule(
    ui: &mut Ui,
    value: &mut f32,
    range: RangeInclusive<f32>,
    accent: Color32,
    fmt: fn(f64) -> String,
) -> Response {
    let (min, max) = (*range.start(), *range.end());
    // Arrastre de la cápsula: lento, para ajuste fino.
    let speed = ((max - min) / 600.0).max(0.0005);
    // DragValue usa Button al mostrar y Body/Monospace al editar.
    for style in [egui::TextStyle::Body, egui::TextStyle::Button, egui::TextStyle::Monospace] {
        ui.style_mut().text_styles.insert(style, mono(10.0));
    }
    let response = ui.add(
        egui::DragValue::new(value)
            .range(min..=max)
            .speed(speed)
            .min_size(vec2(50.0, 18.0))
            .custom_formatter(move |v, _| fmt(v))
            // Al escribir, la unidad (s, ×) se ignora.
            .custom_parser(|text| {
                text.trim().trim_end_matches(|c: char| !c.is_ascii_digit()).trim().parse().ok()
            }),
    );
    let border = if response.hovered() || response.has_focus() || response.dragged() {
        with_alpha(accent, 140)
    } else {
        hairline(EDGE_REST)
    };
    ui.painter().rect_stroke(response.rect, 6.0, Stroke::new(1.0, border), StrokeKind::Inside);
    response
}

/// Fila de control: etiqueta + cápsula de valor arriba, descripción y riel
/// debajo.
pub fn slider_row<'a>(
    ui: &mut Ui,
    title: impl Into<Title<'a>>,
    desc: Option<&str>,
    value: &mut f32,
    range: RangeInclusive<f32>,
    accent: Color32,
    fmt: fn(f64) -> String,
) -> Response {
    let title = title.into();
    let (label, capsule) = ui
        .horizontal(|ui| {
            let label = ui.label(field_label(title.text)).rect;
            let capsule = ui
                .with_layout(Layout::right_to_left(Align::Center), |ui| {
                    value_capsule(ui, value, range.clone(), accent, fmt).rect
                })
                .inner;
            (label, capsule)
        })
        .inner;
    description(ui, desc);
    let response = rail(ui, value, range, accent, ui.available_width()).on_hover_text(RAIL_HINT);
    let row = label.union(capsule).union(response.rect);
    mark_changed(ui, title.was.as_ref(), label, capsule.left(), row);
    ui.add_space(8.0);
    response
}

/// Ayuda del riel de los sliders.
const RAIL_HINT: &str =
    "Arrastra para ajustar · Shift: ajuste fino sin imanes · Doble clic: valor de fábrica";

/// Slider entero sobre el mismo riel.
pub fn slider_u32_row<'a>(
    ui: &mut Ui,
    title: impl Into<Title<'a>>,
    desc: Option<&str>,
    value: &mut u32,
    range: RangeInclusive<u32>,
    accent: Color32,
) -> Response {
    let (lo, hi) = (*range.start() as f32, *range.end() as f32);
    let mut tmp = *value as f32;
    let response = slider_row(ui, title, desc, &mut tmp, lo..=hi, accent, fmt_int);
    *value = tmp.round().clamp(lo, hi) as u32;
    response
}

/// [`slider_row`] con la descripción común de su etiqueta.
pub fn slider_fmt<'a>(
    ui: &mut Ui,
    title: impl Into<Title<'a>>,
    value: &mut f32,
    range: RangeInclusive<f32>,
    accent: Color32,
    fmt: fn(f64) -> String,
) -> Response {
    let title = title.into();
    let desc = describe(title.text);
    slider_row(ui, title, desc, value, range, accent, fmt)
}

pub fn slider<'a>(
    ui: &mut Ui,
    title: impl Into<Title<'a>>,
    value: &mut f32,
    range: RangeInclusive<f32>,
    accent: Color32,
) -> Response {
    slider_fmt(ui, title, value, range, accent, fmt_2_dec)
}

pub fn slider_u32<'a>(
    ui: &mut Ui,
    title: impl Into<Title<'a>>,
    value: &mut u32,
    range: RangeInclusive<u32>,
    accent: Color32,
) -> Response {
    let title = title.into();
    let desc = describe(title.text);
    slider_u32_row(ui, title, desc, value, range, accent)
}

/// Interruptor con la descripción común de su etiqueta.
pub fn toggle<'a>(
    ui: &mut Ui,
    on: &mut bool,
    title: impl Into<Title<'a>>,
    accent: Color32,
) -> Response {
    let title = title.into();
    let desc = describe(title.text);
    toggle_row(ui, on, title, desc, accent)
}

/// Interruptor de fila completa: etiqueta a la izquierda, pista a la derecha.
pub fn toggle_row<'a>(
    ui: &mut Ui,
    on: &mut bool,
    title: impl Into<Title<'a>>,
    desc: Option<&str>,
    accent: Color32,
) -> Response {
    let Title { text: label, was } = title.into();
    let width = ui.available_width();
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(ui.scope_id().with(("knob", label)), *on, 0.12);

    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect.expand2(vec2(4.0, 0.0)), 6.0, hairline(6));
    }
    let text = painter.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        label,
        body(11.0),
        if *on { INK } else { INK_SOFT },
    );

    let track =
        Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(30.0, 16.0));
    let track_fill = lerp_color(WELL, with_alpha(accent, 70), t);
    painter.rect_filled(track, 8.0, track_fill);
    painter.rect_stroke(
        track,
        8.0,
        Stroke::new(1.0, lerp_color(hairline(EDGE_HOVER), with_alpha(accent, 170), t)),
        StrokeKind::Inside,
    );
    let knob_x = egui::lerp((track.left() + 8.0)..=(track.right() - 8.0), t);
    painter.circle_filled(pos2(knob_x, track.center().y), 5.0, lerp_color(INK_MUTED, accent, t));
    mark_changed(ui, was.as_ref(), text, track.left(), rect);
    description(ui, desc);
    response
}

/// Fila de opciones tipo radio: cápsulas en línea, la seleccionada lleva el
/// acento. `value` es el índice de la opción marcada.
pub fn choice_row<'a>(
    ui: &mut Ui,
    title: impl Into<Title<'a>>,
    desc: Option<&str>,
    value: &mut u32,
    options: &[&str],
    accent: Color32,
) {
    let title = title.into();
    let label = ui.horizontal(|ui| ui.label(field_label(title.text)).rect).inner;
    let options_row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let gaps = options.len().saturating_sub(1) as f32;
        // Partes iguales mientras quepan los textos; si no, cada una según el suyo.
        let count = options.len().max(1) as f32;
        let room = ui.available_width() - gaps * 6.0;
        let equal = (room / count).max(40.0);
        let texts: Vec<f32> = options
            .iter()
            .map(|opt| ui.painter().layout_no_wrap((*opt).to_owned(), body(10.5), INK).size().x)
            .collect();
        let fits = texts.iter().all(|text| text + 12.0 <= equal);
        let spare = (room - texts.iter().sum::<f32>()) / count;
        for (i, opt) in options.iter().enumerate() {
            let w = if fits { equal } else { (texts[i] + spare).max(24.0) };
            let selected = *value as usize == i;
            let (rect, mut resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
            if resp.clicked() {
                *value = i as u32;
                resp.mark_changed();
            }
            let (fill, edge, ink) = if selected {
                (with_alpha(accent, 46), with_alpha(accent, 190), INK)
            } else if resp.hovered() {
                (hairline(EDGE_HOVER), hairline(EDGE_HOVER), INK_SOFT)
            } else {
                (WELL, hairline(EDGE_REST), INK_MUTED)
            };
            let painter = ui.painter();
            painter.rect_filled(rect, 7.0, fill);
            painter.rect_stroke(rect, 7.0, Stroke::new(1.0, edge), StrokeKind::Inside);
            painter.text(rect.center(), Align2::CENTER_CENTER, *opt, body(10.5), ink);
        }
    });
    let row = label.union(options_row.response.rect);
    mark_changed(ui, title.was.as_ref(), label, ui.max_rect().right(), row);
    description(ui, desc);
    ui.add_space(8.0);
}

/// Microetiqueta de grupo dentro del cajón.
pub fn group_label(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(
        Rect::from_min_size(rect.left_center() - vec2(0.0, 4.0), vec2(2.0, 8.0)),
        1.0,
        BRAND_BLUE,
    );
    painter.text(
        rect.left_center() + vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        text,
        display(10.0),
        INK_MUTED,
    );
    ui.add_space(2.0);
}

#[derive(Clone, Copy)]
pub enum Glyph {
    Gear,
    Close,
    Undo,
    Redo,
    /// Dado: modo aleatorio.
    Dice,
    /// Barra de título: minimizar, maximizar, restaurar y pantalla completa.
    Minimize,
    Maximize,
    Restore,
    Fullscreen,
    /// Deslizadores: ajustes de la app.
    Sliders,
    /// Guardar como nueva.
    Plus,
    /// Volver a lo guardado: arco hacia una barra.
    Revert,
    /// Menú de más opciones.
    More,
    /// Fuente de audio.
    Wave,
    Save,
    Copy,
    Export,
    Trash,
    Check,
}

/// Chip de la navegación del menú: la sección elegida, rellena del acento.
/// `changed` le pone el punto de los cambios sin guardar.
pub fn nav_chip(
    ui: &mut Ui,
    label: &str,
    selected: bool,
    changed: bool,
    accent: Color32,
) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), display(11.5), INK);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 14.0, 26.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    let (fill, edge, ink) = if selected {
        (with_alpha(accent, 60), with_alpha(accent, 200), INK)
    } else if hovered {
        (hairline(18), hairline(EDGE_HOVER + 20), INK)
    } else {
        (Color32::from_black_alpha(60), hairline(EDGE_HOVER), INK_SOFT)
    };
    painter.rect(rect, 13.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    painter.galley_with_override_text_color(rect.center() - galley.size() * 0.5, galley, ink);
    if changed {
        painter.circle_filled(rect.right_top() + vec2(-5.0, 4.0), 3.0, BRAND_VIOLET);
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Botón cuadrado de icono (32 × 32).
pub fn icon_button(ui: &mut Ui, glyph: Glyph, accent: Color32, active: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    let painter = ui.painter();
    let fill = if response.hovered() {
        hairline(14)
    } else if active {
        with_alpha(accent, 26)
    } else {
        Color32::TRANSPARENT
    };
    painter.rect_filled(rect, 10.0, fill);
    let color = if active {
        accent
    } else if response.hovered() {
        INK
    } else {
        INK_SOFT
    };
    paint_glyph(painter, rect.center(), glyph, color);
    response
}

pub fn paint_glyph(painter: &egui::Painter, c: egui::Pos2, glyph: Glyph, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    match glyph {
        Glyph::Gear => {
            painter.circle_stroke(c, 5.0, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                painter.circle_filled(c + vec2(a.cos(), a.sin()) * 7.6, 1.4, color);
            }
            painter.circle_filled(c, 1.6, color);
        }
        Glyph::Close => {
            painter.line_segment([c + vec2(-4.5, -4.5), c + vec2(4.5, 4.5)], stroke);
            painter.line_segment([c + vec2(4.5, -4.5), c + vec2(-4.5, 4.5)], stroke);
        }
        Glyph::Undo | Glyph::Redo => {
            // Arco de ~270° con punta de flecha a la izquierda; rehacer es
            // su espejo.
            let s = if matches!(glyph, Glyph::Redo) { -1.0 } else { 1.0 };
            let r = 5.5;
            let points: Vec<egui::Pos2> = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.0 - 1.5 * i as f32 / 16.0);
                    c + vec2(s * a.cos(), -a.sin()) * r + vec2(s * 0.5, 1.0)
                })
                .collect();
            let start = points[0];
            painter.add(egui::Shape::line(points, stroke));
            painter.line_segment([start, start + vec2(s * -2.5, -3.0)], stroke);
            painter.line_segment([start, start + vec2(s * 3.0, -2.0)], stroke);
        }
        Glyph::Plus => {
            painter.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], stroke);
            painter.line_segment([c + vec2(0.0, -5.0), c + vec2(0.0, 5.0)], stroke);
        }
        Glyph::Revert => {
            // Barra a la izquierda (lo guardado) y un arco que vuelve a ella.
            painter.line_segment([c + vec2(-6.0, -5.5), c + vec2(-6.0, 5.5)], stroke);
            let r = 4.5;
            let points: Vec<egui::Pos2> = (0..=12)
                .map(|i| {
                    let a = std::f32::consts::PI * (0.5 - i as f32 / 12.0);
                    c + vec2(1.5 + a.cos() * r, -a.sin() * r)
                })
                .collect();
            painter.add(egui::Shape::line(points, stroke));
            // Punta apuntando a la barra, arriba.
            let tip = c + vec2(-3.5, -4.5);
            painter.line_segment([c + vec2(1.5, -4.5), tip], stroke);
            painter.line_segment([tip, tip + vec2(2.2, -2.2)], stroke);
            painter.line_segment([tip, tip + vec2(2.2, 2.2)], stroke);
        }
        Glyph::Sliders => {
            // Tres rieles con su perilla en distinta posición.
            for (row, knob) in [(-4.5, 2.5), (0.0, -2.5), (4.5, 1.0)] {
                let y = c.y + row;
                painter.line_segment(
                    [egui::pos2(c.x - 6.5, y), egui::pos2(c.x + 6.5, y)],
                    Stroke::new(1.3, color),
                );
                painter.circle_filled(egui::pos2(c.x + knob, y), 2.2, color);
            }
        }
        Glyph::More => {
            for x in [-5.0, 0.0, 5.0] {
                painter.circle_filled(c + vec2(x, 0.0), 1.5, color);
            }
        }
        Glyph::Wave => {
            for (x, h) in [(-6.0, 2.0), (-3.0, 5.0), (0.0, 3.0), (3.0, 6.0), (6.0, 2.0)] {
                painter.line_segment([c + vec2(x, -h), c + vec2(x, h)], Stroke::new(1.4, color));
            }
        }
        Glyph::Save => {
            // Flecha que baja a una bandeja.
            let thin = Stroke::new(1.4, color);
            painter.line_segment([c + vec2(0.0, -6.0), c + vec2(0.0, 2.0)], thin);
            painter.line_segment([c + vec2(-3.0, -1.0), c + vec2(0.0, 2.0)], thin);
            painter.line_segment([c + vec2(3.0, -1.0), c + vec2(0.0, 2.0)], thin);
            tray(painter, c, thin);
        }
        Glyph::Export => {
            let thin = Stroke::new(1.4, color);
            painter.line_segment([c + vec2(0.0, -6.0), c + vec2(0.0, 2.0)], thin);
            painter.line_segment([c + vec2(-3.0, -3.0), c + vec2(0.0, -6.0)], thin);
            painter.line_segment([c + vec2(3.0, -3.0), c + vec2(0.0, -6.0)], thin);
            tray(painter, c, thin);
        }
        Glyph::Copy => {
            let thin = Stroke::new(1.4, color);
            let front = Rect::from_min_max(c + vec2(-2.0, -2.0), c + vec2(6.0, 6.0));
            painter.rect_stroke(front, 1.5, thin, StrokeKind::Middle);
            let back = vec![
                c + vec2(-3.5, 2.5),
                c + vec2(-6.0, 2.5),
                c + vec2(-6.0, -6.0),
                c + vec2(2.5, -6.0),
                c + vec2(2.5, -3.5),
            ];
            painter.add(egui::Shape::line(back, thin));
        }
        Glyph::Trash => {
            let thin = Stroke::new(1.4, color);
            painter.line_segment([c + vec2(-5.5, -4.0), c + vec2(5.5, -4.0)], thin);
            painter.line_segment([c + vec2(-2.0, -6.0), c + vec2(2.0, -6.0)], thin);
            let bin = vec![
                c + vec2(-4.0, -4.0),
                c + vec2(-3.2, 6.0),
                c + vec2(3.2, 6.0),
                c + vec2(4.0, -4.0),
            ];
            painter.add(egui::Shape::line(bin, thin));
        }
        Glyph::Check => {
            let check = vec![c + vec2(-5.0, 0.0), c + vec2(-1.5, 3.5), c + vec2(5.0, -4.0)];
            painter.add(egui::Shape::line(check, stroke));
        }
        Glyph::Minimize => {
            painter
                .line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], Stroke::new(1.2, color));
        }
        Glyph::Maximize => {
            let rect = egui::Rect::from_center_size(c, vec2(10.0, 10.0));
            painter.rect_stroke(rect, 1.5, Stroke::new(1.2, color), egui::StrokeKind::Middle);
        }
        Glyph::Restore => {
            let thin = Stroke::new(1.2, color);
            let front = egui::Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(8.0, 8.0));
            painter.rect_stroke(front, 1.5, thin, egui::StrokeKind::Middle);
            // Ventana de atrás: solo el borde que asoma arriba a la derecha.
            let (l, t, r, b) = (c.x - 1.5 + 2.5, c.y - 5.0, c.x + 5.0, c.y + 2.0);
            painter.line_segment([egui::pos2(l, t), egui::pos2(r, t)], thin);
            painter.line_segment([egui::pos2(r, t), egui::pos2(r, b)], thin);
        }
        Glyph::Fullscreen => {
            let thin = Stroke::new(1.2, color);
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = c + vec2(sx * 5.5, sy * 5.0);
                painter.line_segment([corner, corner - vec2(sx * 3.5, 0.0)], thin);
                painter.line_segment([corner, corner - vec2(0.0, sy * 3.5)], thin);
            }
        }
        Glyph::Dice => {
            let rect = egui::Rect::from_center_size(c, vec2(13.0, 13.0));
            painter.rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Middle);
            for (x, y) in [(-3.0, -3.0), (3.0, 3.0), (0.0, 0.0), (3.0, -3.0), (-3.0, 3.0)] {
                painter.circle_filled(c + vec2(x, y), 1.2, color);
            }
        }
    }
}

/// Bandeja de los glifos de guardar y exportar.
fn tray(painter: &egui::Painter, c: egui::Pos2, stroke: Stroke) {
    let points =
        vec![c + vec2(-6.0, 2.5), c + vec2(-6.0, 6.0), c + vec2(6.0, 6.0), c + vec2(6.0, 2.5)];
    painter.add(egui::Shape::line(points, stroke));
}

/// Control de dos o más opciones a todo lo ancho. Devuelve la que se eligió.
pub fn segments(ui: &mut Ui, options: &[(&str, &str)], selected: usize) -> Option<usize> {
    let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    ui.painter().rect(
        track,
        9.0,
        with_alpha(WELL, 150),
        Stroke::new(1.0, hairline(EDGE_REST)),
        StrokeKind::Inside,
    );
    let width = track.width() / options.len() as f32;
    let mut picked = None;
    for (i, (label, hint)) in options.iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(track.left() + i as f32 * width, track.top()),
            vec2(width, track.height()),
        );
        let response = ui
            .interact(rect, ui.scope_id().with(("segment", *label)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(*hint);
        let on = i == selected;
        if on {
            ui.painter().rect_filled(rect.shrink(3.0), 6.0, hairline(34));
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.shrink(3.0),
                6.0,
                Stroke::new(1.0, INK_SOFT),
                StrokeKind::Inside,
            );
        }
        let ink = if on || response.hovered() { INK } else { INK_MUTED };
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, display(12.0), ink);
        response
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, *label));
        if response.clicked() {
            picked = Some(i);
        }
    }
    picked
}

pub fn accent_button(ui: &mut Ui, text: &str, accent: Color32) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).font(body(11.0)).strong().color(ON_ACCENT))
            .fill(accent)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(vec2(84.0, 30.0)),
    )
}

/// Botón de un grupo de opciones: con acento el elegido, fantasma el resto.
pub fn seg_button(ui: &mut Ui, text: &str, selected: bool, accent: Color32) -> Response {
    if selected { accent_button(ui, text, accent) } else { ghost_button(ui, text) }
}

/// Etiqueta de un campo del cajón.
pub fn field_label(text: &str) -> RichText {
    RichText::new(text).font(body(11.0)).color(INK_SOFT)
}

pub fn ghost_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).font(body(11.0)).color(INK_SOFT))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0, hairline(16)))
            .corner_radius(CornerRadius::same(8))
            .min_size(vec2(0.0, 30.0)),
    )
}

/// Separador vertical capilar entre grupos del dock.
/// Iconos de preset dibujados con la misma lógica que el visualizador.
pub fn draw_preset_icon(painter: &egui::Painter, rect: Rect, preset: VisualPreset, color: Color32) {
    // Los motores hermanos (pulso, líneas, barras) se distinguen en el icono.
    let variant = match preset {
        VisualPreset::SpherePulse | VisualPreset::PlenLines => 1,
        VisualPreset::PlenBars => 2,
        _ => 0,
    };
    match preset {
        VisualPreset::WavyForm3 => {
            for layer in 0..2 {
                let points: Vec<egui::Pos2> = (0..24)
                    .map(|i| {
                        let t = i as f32 / 23.0;
                        let x = rect.left() + t * rect.width();
                        let envelope = (t * std::f32::consts::PI).sin();
                        let y = rect.center().y
                            + (t * std::f32::consts::TAU * 1.5 + layer as f32 * 0.9).sin()
                                * rect.height()
                                * 0.32
                                * envelope;
                        pos2(x, y)
                    })
                    .collect();
                let stroke = if layer == 0 {
                    Stroke::new(1.5, color)
                } else {
                    Stroke::new(1.0, with_alpha(color, 110))
                };
                painter.add(egui::Shape::line(points, stroke));
            }
        }
        VisualPreset::WaveRing => {
            // Anillo con borde ondulado, como la onda envuelta en círculo.
            let center = rect.center();
            let radius = rect.width().min(rect.height()) * 0.36;
            for layer in 0..2 {
                let points: Vec<egui::Pos2> = (0..=48)
                    .map(|i| {
                        let a = i as f32 / 48.0 * std::f32::consts::TAU;
                        let wobble = (a * 6.0 + layer as f32 * 0.9).sin() * radius * 0.18;
                        center + vec2(a.cos(), a.sin()) * (radius + wobble)
                    })
                    .collect();
                let stroke = if layer == 0 {
                    Stroke::new(1.5, color)
                } else {
                    Stroke::new(1.0, with_alpha(color, 110))
                };
                painter.add(egui::Shape::line(points, stroke));
            }
        }
        VisualPreset::Scope => {
            // Osciloscopio: onda en una pantalla.
            painter.rect_stroke(
                rect,
                3.0,
                Stroke::new(1.0, with_alpha(color, 90)),
                StrokeKind::Inside,
            );
            let points: Vec<egui::Pos2> = (0..24)
                .map(|i| {
                    let t = i as f32 / 23.0;
                    let y = rect.center().y
                        + (t * std::f32::consts::TAU * 2.0).sin() * rect.height() * 0.28;
                    pos2(rect.left() + 2.0 + t * (rect.width() - 4.0), y)
                })
                .collect();
            painter.add(egui::Shape::line(points, Stroke::new(1.4, color)));
        }
        VisualPreset::Niagara => {
            // Estelas verticales en espejo con escalones.
            let c = rect.center().x;
            for (off, alpha) in [(0.18_f32, 120u8), (0.42, 255)] {
                for sign in [-1.0_f32, 1.0] {
                    let x0 = c + sign * rect.width() * off;
                    let x1 = x0 + sign * 2.5;
                    let mid = rect.top() + rect.height() * 0.45;
                    let points = vec![
                        pos2(x0, rect.top()),
                        pos2(x0, mid),
                        pos2(x1, mid),
                        pos2(x1, rect.bottom()),
                    ];
                    painter
                        .add(egui::Shape::line(points, Stroke::new(1.3, with_alpha(color, alpha))));
                }
            }
        }
        VisualPreset::Windmill => {
            // Aspa diagonal con bordes de onda sobre una nube.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            painter.circle_filled(c, r, with_alpha(color, 50));
            let d = vec2(0.8, -0.6);
            let n = vec2(0.6, 0.8) * (r * 0.22);
            for sign in [-1.0_f32, 1.0] {
                let points: Vec<egui::Pos2> = (0..=10)
                    .map(|i| {
                        let t = i as f32 / 10.0 * 2.0 - 1.0;
                        let wobble = if i % 2 == 0 { 0.0 } else { 1.2 };
                        c + d * (t * r) + n * sign + vec2(0.0, wobble)
                    })
                    .collect();
                painter.add(egui::Shape::line(points, Stroke::new(1.4, color)));
            }
        }
        VisualPreset::XMarks => {
            // X de ondas con estelas líquidas alrededor.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            for k in 1..4 {
                let rr = r * (0.3 + 0.22 * k as f32);
                painter.circle_stroke(
                    c,
                    rr,
                    Stroke::new(1.0, with_alpha(color, 90 - 20 * k as u8)),
                );
            }
            for d in [vec2(0.7, 0.7), vec2(0.7, -0.7)] {
                let n = vec2(-d.y, d.x);
                let points: Vec<egui::Pos2> = (0..=12)
                    .map(|i| {
                        let t = i as f32 / 12.0 * 2.0 - 1.0;
                        let wobble = (i as f32 * 1.9).sin() * r * 0.08;
                        c + d * (t * r) + n * wobble
                    })
                    .collect();
                painter.add(egui::Shape::line(points, Stroke::new(1.4, color)));
            }
        }
        VisualPreset::Particles => {
            // Rejilla de puntos que se hunde con el golpe (Dot Grid).
            let c = rect.center();
            let cols = 6;
            let rows = 5;
            let cw = rect.width() / (cols - 1) as f32;
            let ch = rect.height() / (rows - 1) as f32;
            for j in 0..rows {
                for i in 0..cols {
                    let dx = (i as f32 + 0.5) / cols as f32 - 0.5;
                    let dip = (dx * dx * 4.0).min(1.0) * ch * 0.9;
                    let x = c.x + (i as f32 - (cols - 1) as f32 * 0.5) * cw;
                    let y = c.y + (j as f32 - (rows - 1) as f32 * 0.5) * ch + dip;
                    let big = dx.abs() < 0.26;
                    painter.circle_filled(pos2(x, y), if big { 1.7 } else { 1.0 }, color);
                }
            }
        }
        VisualPreset::Ambience => {
            // Tres nubes suaves que se superponen.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.28;
            for (dx, dy, alpha) in [(-0.35, 0.2, 90), (0.35, 0.15, 120), (0.0, -0.3, 170)] {
                painter.circle_filled(
                    c + vec2(dx * r * 1.6, dy * r * 1.6),
                    r,
                    with_alpha(color, alpha),
                );
            }
        }
        VisualPreset::Corona => {
            // Sol: núcleo lleno con rayos cortos alrededor.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            painter.circle_filled(c, r * 0.28, with_alpha(color, 220));
            for i in 0..12 {
                let a = i as f32 * std::f32::consts::TAU / 12.0;
                let d = vec2(a.cos(), a.sin());
                let long = i % 2 == 0;
                painter.line_segment(
                    [c + d * (r * 0.42), c + d * (r * if long { 0.85 } else { 0.68 })],
                    Stroke::new(if long { 1.5 } else { 1.0 }, with_alpha(color, 200)),
                );
            }
        }
        VisualPreset::SphereBubble | VisualPreset::SpherePulse => {
            // Esfera: círculo con dos meridianos elípticos; en «pulso», el
            // núcleo lleno marca la montaña con meseta.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.45;
            painter.circle_stroke(c, r, Stroke::new(1.4, color));
            for squish in [0.35_f32, 0.75] {
                let points: Vec<egui::Pos2> = (0..=24)
                    .map(|i| {
                        let a = i as f32 / 24.0 * std::f32::consts::TAU;
                        pos2(c.x + a.cos() * r * squish, c.y + a.sin() * r)
                    })
                    .collect();
                painter.add(egui::Shape::line(points, Stroke::new(1.0, with_alpha(color, 140))));
            }
            painter.line_segment(
                [c + vec2(-r, 0.0), c + vec2(r, 0.0)],
                Stroke::new(1.0, with_alpha(color, 140)),
            );
            if variant == 1 {
                painter.circle_filled(c, r * 0.24, color);
            }
        }
        VisualPreset::Gravity => {
            // Esfera con púas: cada golpe nace un pico que jala al resto.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.4;
            painter.circle_stroke(c, r, Stroke::new(1.4, with_alpha(color, 190)));
            for (a, len, w) in [(1.2_f32, 1.35_f32, 1.6_f32), (2.6, 1.1, 1.2), (4.5, 1.45, 1.6)] {
                let d = vec2(a.cos(), a.sin());
                painter
                    .line_segment([c + d * (r * 0.95), c + d * (r * len)], Stroke::new(w, color));
                painter.circle_filled(c + d * (r * len), 1.6, color);
            }
        }
        VisualPreset::PlenCircles | VisualPreset::PlenLines | VisualPreset::PlenBars => {
            match variant {
                // Líneas: dos ondas de pie espejadas.
                1 => {
                    let c = rect.center();
                    for (xf, ph) in [(0.32_f32, 0.0_f32), (0.68, 2.0)] {
                        let ox = rect.left() + rect.width() * xf;
                        let points: Vec<egui::Pos2> = (0..=20)
                            .map(|i| {
                                let t = i as f32 / 20.0;
                                let y = rect.top() + rect.height() * (0.5 + (t - 0.5) * 0.8);
                                let wobble = (t * 7.0 + ph + c.x).sin() * 2.0;
                                pos2(ox + wobble, y)
                            })
                            .collect();
                        painter.add(egui::Shape::line(points, Stroke::new(1.3, color)));
                    }
                }
                // Barras: tres barras verticales, la central más alta.
                2 => {
                    let c = rect.center();
                    for (xf, hf) in [(0.28_f32, 0.4_f32), (0.5, 0.7), (0.72, 0.4)] {
                        let w = rect.width() * 0.1;
                        let h = rect.height() * hf;
                        let x = rect.left() + rect.width() * xf - w * 0.5;
                        painter.rect_filled(
                            Rect::from_min_size(pos2(x, c.y - h * 0.5), vec2(w, h)),
                            2.0,
                            color,
                        );
                    }
                }
                // Círculos: dos círculos de onda ahumados, como el original.
                _ => {
                    let c = rect.center();
                    for (xf, ph) in [(0.3_f32, 0.0_f32), (0.7, 3.0)] {
                        let ox = rect.left() + rect.width() * xf;
                        let r = rect.width().min(rect.height()) * 0.28;
                        let points: Vec<egui::Pos2> = (0..=28)
                            .map(|i| {
                                let a = i as f32 / 28.0 * std::f32::consts::TAU;
                                let wobble = (a * 3.0 + ph * 6.0 + c.x).sin() * 2.5;
                                pos2(ox + a.cos() * (r + wobble), c.y + a.sin() * (r + wobble))
                            })
                            .collect();
                        painter.add(egui::Shape::line(points, Stroke::new(1.3, color)));
                    }
                }
            }
        }
        VisualPreset::Rossler => {
            // Espiral plana que sube y cae.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.45;
            let points: Vec<egui::Pos2> = (0..=30)
                .map(|i| {
                    let t = i as f32 / 30.0;
                    let a = t * std::f32::consts::TAU * 1.6;
                    pos2(
                        c.x + a.cos() * r * (0.2 + 0.8 * t),
                        c.y + a.sin() * r * 0.45 * (0.2 + 0.8 * t) - t * t * r * 0.3,
                    )
                })
                .collect();
            painter.add(egui::Shape::line(points, Stroke::new(1.3, color)));
        }
        VisualPreset::Aizawa => {
            // Toro: dos elipses cruzadas.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.45;
            for tilt in [0.45_f32, -0.45] {
                let points: Vec<egui::Pos2> = (0..=24)
                    .map(|i| {
                        let a = i as f32 / 24.0 * std::f32::consts::TAU;
                        let (x, y) = (a.cos() * r, a.sin() * r * 0.4);
                        pos2(
                            c.x + x * tilt.cos() - y * tilt.sin(),
                            c.y + x * tilt.sin() + y * tilt.cos(),
                        )
                    })
                    .collect();
                painter.add(egui::Shape::line(points, Stroke::new(1.3, color)));
            }
        }
        VisualPreset::Thomas => {
            // Senos entrelazados.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.45;
            let points: Vec<egui::Pos2> = (0..=30)
                .map(|i| {
                    let a = i as f32 / 30.0 * std::f32::consts::TAU;
                    pos2(c.x + (2.0 * a).sin() * r, c.y + (3.0 * a).sin() * r * 0.8)
                })
                .collect();
            painter.add(egui::Shape::line(points, Stroke::new(1.3, color)));
        }
        VisualPreset::Lorenz => {
            // Las dos alas del atractor de Lorenz.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.42;
            for sign in [-1.0_f32, 1.0] {
                let points: Vec<egui::Pos2> = (0..=20)
                    .map(|i| {
                        let t = i as f32 / 20.0;
                        let a = t * std::f32::consts::PI;
                        pos2(
                            c.x + sign * (1.0 - a.cos()) * r * 0.55 - sign * r * 0.1,
                            c.y + r * 0.55 - a.sin() * r * 0.8 + t * r * 0.5,
                        )
                    })
                    .collect();
                painter.add(egui::Shape::line(points, Stroke::new(1.3, color)));
            }
        }
        VisualPreset::Tunnel => {
            // Cuadros que se alejan hacia el fondo.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            for (k, alpha) in [(0.95_f32, 255u8), (0.6, 190), (0.34, 130), (0.15, 90)] {
                let at = c + vec2(r * 0.18, -r * 0.12) * (1.0 - k);
                painter.circle_stroke(at, r * k, Stroke::new(1.2, with_alpha(color, alpha)));
            }
        }
        VisualPreset::Terrain => {
            // Sol sobre un piso en perspectiva.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            painter.circle_filled(c - vec2(0.0, r * 0.35), r * 0.42, with_alpha(color, 150));
            for (y, alpha) in [(0.12_f32, 160u8), (0.42, 210), (0.9, 255)] {
                painter.line_segment(
                    [c + vec2(-r, r * y), c + vec2(r, r * y)],
                    Stroke::new(1.1, with_alpha(color, alpha)),
                );
            }
            for x in [-0.9_f32, -0.3, 0.3, 0.9] {
                painter.line_segment(
                    [c + vec2(r * x * 0.3, r * 0.12), c + vec2(r * x, r * 0.9)],
                    Stroke::new(1.0, with_alpha(color, 200)),
                );
            }
        }
        VisualPreset::Fireworks => {
            // Estallido: chispas sueltas alrededor y la cola del cohete.
            let c = rect.center() - vec2(0.0, rect.height() * 0.1);
            let r = rect.width().min(rect.height()) * 0.4;
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let d = vec2(a.cos(), a.sin());
                painter.line_segment(
                    [c + d * (r * 0.4), c + d * (r * 0.72)],
                    Stroke::new(1.2, with_alpha(color, 200)),
                );
                painter.circle_filled(c + d * r, 1.1, color);
            }
            painter.line_segment(
                [c + vec2(0.0, r * 1.1), pos2(c.x, rect.bottom())],
                Stroke::new(1.0, with_alpha(color, 110)),
            );
        }
        VisualPreset::Galaxy => {
            // Dos brazos aplastados y el núcleo.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.52;
            for arm in 0..2 {
                let points: Vec<egui::Pos2> = (0..=20)
                    .map(|i| {
                        let t = i as f32 / 20.0;
                        let a = arm as f32 * std::f32::consts::PI + t * 4.0;
                        let d = r * (0.15 + 0.85 * t);
                        c + vec2(a.cos() * d, a.sin() * d * 0.5)
                    })
                    .collect();
                painter.add(egui::Shape::line(points, Stroke::new(1.3, color)));
            }
            painter.circle_filled(c, r * 0.2, color);
        }
        VisualPreset::Cymatics => {
            // Placa con sus líneas quietas.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.46;
            painter.rect_stroke(
                Rect::from_center_size(c, vec2(r, r) * 2.0),
                2.0,
                Stroke::new(1.0, with_alpha(color, 110)),
                StrokeKind::Inside,
            );
            painter.circle_stroke(c, r * 0.42, Stroke::new(1.3, color));
            for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                painter.line_segment(
                    [c + vec2(x, y) * (r * 0.32), c + vec2(x, y) * (r * 0.9)],
                    Stroke::new(1.3, color),
                );
            }
        }
        VisualPreset::Metaballs => {
            // Dos gotas unidas y una suelta.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            let (a, b) = (c + vec2(-r * 0.38, r * 0.2), c + vec2(r * 0.32, r * 0.42));
            painter.circle_filled(a, r * 0.46, color);
            painter.circle_filled(b, r * 0.34, color);
            painter.line_segment([a, b], Stroke::new(r * 0.45, color));
            painter.circle_filled(c + vec2(r * 0.42, -r * 0.5), r * 0.24, with_alpha(color, 170));
        }
        VisualPreset::Aurora => {
            // Rayos verticales colgados de una curva.
            for i in 0..9 {
                let t = i as f32 / 8.0;
                let x = rect.left() + t * rect.width();
                let foot = rect.bottom() - rect.height() * (0.22 + 0.14 * (t * 6.0).sin());
                let top = foot - rect.height() * (0.42 + 0.2 * (t * 9.0 + 1.0).sin());
                painter.line_segment(
                    [pos2(x, top), pos2(x, foot)],
                    Stroke::new(1.4, with_alpha(color, if i % 2 == 0 { 230 } else { 130 })),
                );
            }
        }
        VisualPreset::Fractal => {
            // Triángulo de Sierpinski de un nivel.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            let tri = |at: egui::Pos2, r: f32| {
                vec![
                    at + vec2(0.0, -r),
                    at + vec2(r * 0.87, r * 0.5),
                    at + vec2(-r * 0.87, r * 0.5),
                ]
            };
            for corner in tri(c, r * 0.5) {
                painter.add(egui::Shape::convex_polygon(
                    tri(corner, r * 0.46),
                    with_alpha(color, 210),
                    Stroke::NONE,
                ));
            }
        }
        VisualPreset::Ink => {
            // Gota con un remolino dentro.
            let c = rect.center() + vec2(0.0, rect.height() * 0.1);
            let r = rect.width().min(rect.height()) * 0.36;
            let mut drop = vec![c + vec2(0.0, -r * 1.65)];
            drop.extend((0..=20).map(|i| {
                let a = -0.6 + i as f32 / 20.0 * (std::f32::consts::PI + 1.2);
                c + vec2(a.cos(), a.sin()) * r
            }));
            painter.add(egui::Shape::closed_line(drop, Stroke::new(1.3, color)));
            let swirl: Vec<egui::Pos2> = (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    let a = t * 6.5;
                    c + vec2(a.cos(), a.sin()) * (r * 0.62 * t)
                })
                .collect();
            painter.add(egui::Shape::line(swirl, Stroke::new(1.1, with_alpha(color, 180))));
        }
        VisualPreset::Silk => {
            // Hilos que ondulan casi en paralelo.
            for k in 0..4 {
                let k = k as f32;
                let line: Vec<egui::Pos2> = (0..=20)
                    .map(|i| {
                        let t = i as f32 / 20.0;
                        let wave = (t * 5.5 + k * 0.55).sin() * (0.10 + 0.05 * k);
                        egui::pos2(
                            rect.left() + t * rect.width(),
                            rect.top() + rect.height() * (0.26 + 0.16 * k + wave),
                        )
                    })
                    .collect();
                let stroke = Stroke::new(1.2, with_alpha(color, 255 - 45 * k as u8));
                painter.add(egui::Shape::line(line, stroke));
            }
        }
        VisualPreset::Shapes => {
            // Cubo de puntos.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            let (a, b) = (vec2(-0.18, 0.16) * r, vec2(0.18, -0.16) * r);
            for (shift, alpha) in [(b, 120), (a, 255)] {
                for (x, y) in [
                    (-1.0_f32, -1.0_f32),
                    (0.0, -1.0),
                    (1.0, -1.0),
                    (1.0, 0.0),
                    (1.0, 1.0),
                    (0.0, 1.0),
                    (-1.0, 1.0),
                    (-1.0, 0.0),
                ] {
                    let at = c + shift + vec2(x, y) * (r * 0.62);
                    painter.circle_filled(at, r * 0.11, with_alpha(color, alpha));
                }
            }
        }
        VisualPreset::MeshBubble => {
            // Icosaedro de alambre visto de frente.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.48;
            let ring = |r: f32, turn: f32, n: usize, k: usize| {
                let a = (k % n) as f32 / n as f32 * std::f32::consts::TAU + turn;
                c + vec2(a.sin(), -a.cos()) * r
            };
            for k in 0..6 {
                let (a, b) = (ring(r, 0.0, 6, k), ring(r, 0.0, 6, k + 1));
                painter.line_segment([a, b], Stroke::new(1.4, color));
            }
            let thin = Stroke::new(1.0, with_alpha(color, 160));
            for k in 0..3 {
                let inner = ring(r * 0.55, 0.0, 3, k);
                painter.line_segment([inner, ring(r * 0.55, 0.0, 3, k + 1)], thin);
                for j in [2 * k + 5, 2 * k, 2 * k + 1] {
                    painter.line_segment([inner, ring(r, 0.0, 6, j)], thin);
                }
            }
        }
        VisualPreset::MeshPulse => {
            // Paneles que se separan de un corazón.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            painter.circle_filled(c, r * 0.24, color);
            for k in 0..6 {
                let a = k as f32 / 6.0 * std::f32::consts::TAU;
                let (d, n) = (vec2(a.sin(), -a.cos()), vec2(a.cos(), a.sin()));
                let far = if k % 2 == 0 { 0.52 } else { 0.42 };
                let corners = vec![
                    c + (d * far - n * 0.02) * r,
                    c + (d * (far + 0.42) - n * 0.26) * r,
                    c + (d * (far + 0.42) + n * 0.26) * r,
                ];
                let stroke =
                    Stroke::new(1.1, with_alpha(color, if k % 2 == 0 { 255 } else { 150 }));
                painter.add(egui::Shape::closed_line(corners, stroke));
            }
        }
        VisualPreset::MeshSheet => {
            // Red jalada hacia un punto.
            let at = |u: f32, v: f32| {
                let d = vec2(u, v) - vec2(0.12, 0.05);
                let p = vec2(u, v) - d * (0.62 * (-d.length_sq() * 9.0).exp());
                rect.center() + p * rect.size()
            };
            for k in 0..5 {
                let side = k as f32 / 4.0 - 0.5;
                let along = |i: i32| i as f32 / 12.0 - 0.5;
                let stroke =
                    Stroke::new(1.0, with_alpha(color, if k % 2 == 0 { 230 } else { 140 }));
                let across = (0..=12).map(|i| at(along(i), side)).collect();
                let down = (0..=12).map(|i| at(side, along(i))).collect();
                painter.add(egui::Shape::line(across, stroke));
                painter.add(egui::Shape::line(down, stroke));
            }
        }
        VisualPreset::MeshShapes => {
            // Un cubo que se vuelve esfera.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            painter.circle_stroke(c, r * 0.95, Stroke::new(1.0, with_alpha(color, 120)));
            let hex: Vec<egui::Pos2> = (0..6)
                .map(|k| {
                    let a = k as f32 / 6.0 * std::f32::consts::TAU;
                    c + vec2(a.sin(), -a.cos()) * (r * 0.68)
                })
                .collect();
            for k in [1, 3, 5] {
                painter.line_segment([c, hex[k]], Stroke::new(1.2, color));
            }
            painter.add(egui::Shape::closed_line(hex, Stroke::new(1.4, color)));
        }
        VisualPreset::Flock => {
            // Tres pájaros en vuelo.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            for (x, y, s) in [(-0.35, 0.25, 0.55), (0.42, -0.05, 0.42), (-0.10, -0.55, 0.32)] {
                let at = c + vec2(x, y) * r;
                let wings = vec![
                    at + vec2(-s, -s * 0.45) * r,
                    at + vec2(-s * 0.45, -s * 0.5) * r,
                    at,
                    at + vec2(s * 0.45, -s * 0.5) * r,
                    at + vec2(s, -s * 0.45) * r,
                ];
                painter.add(egui::Shape::line(wings, Stroke::new(1.3, color)));
            }
        }
        VisualPreset::Spectrum => {
            // Barras con su pico encima.
            let w = rect.width() / 6.0;
            for (i, high) in [0.45_f32, 0.80, 0.60, 0.95, 0.50, 0.30].into_iter().enumerate() {
                let x = rect.left() + (i as f32 + 0.5) * w;
                let top = rect.bottom() - rect.height() * high * 0.85;
                painter.line_segment(
                    [pos2(x, rect.bottom()), pos2(x, top)],
                    Stroke::new(w * 0.58, with_alpha(color, 200)),
                );
                painter.line_segment(
                    [pos2(x - w * 0.29, top - 2.0), pos2(x + w * 0.29, top - 2.0)],
                    Stroke::new(1.0, color),
                );
            }
        }
        VisualPreset::Leds => {
            // Columnas de segmentos; los de arriba, apagados.
            let (w, h) = (rect.width() / 4.0, rect.height() / 6.0);
            for (i, lit) in [3, 5, 4, 2].into_iter().enumerate() {
                for row in 0..6 {
                    let at = pos2(
                        rect.left() + (i as f32 + 0.5) * w,
                        rect.bottom() - (row as f32 + 0.5) * h,
                    );
                    let color = if row < lit { color } else { with_alpha(color, 50) };
                    let led = Rect::from_center_size(at, vec2(w * 0.72, h * 0.6));
                    painter.rect_filled(led, 0.5, color);
                }
            }
        }
        VisualPreset::Flames => {
            // Llama con otra adentro.
            let c = rect.center();
            let (w, h) = (rect.width() * 0.36, rect.height() * 0.5);
            for (size, alpha) in [(1.0_f32, 235), (0.5, 150)] {
                let foot = c.y + h;
                let line: Vec<egui::Pos2> = (0..=28)
                    .map(|i| {
                        let u = i as f32 / 28.0;
                        // Sube por la izquierda y baja por la derecha.
                        let t = 1.0 - (2.0 * u - 1.0).abs();
                        let side = if u < 0.5 { -1.0 } else { 1.0 };
                        let body = (1.0 - t).powf(0.7) * (0.35 + 1.05 * (t * 2.6).sin().max(0.0));
                        let lean = 0.22 * t * (t * 5.0).sin();
                        pos2(c.x + (side * body + lean) * w * size, foot - 2.0 * h * t * size)
                    })
                    .collect();
                painter.add(egui::Shape::closed_line(
                    line,
                    Stroke::new(1.3, with_alpha(color, alpha)),
                ));
            }
        }
        VisualPreset::Honeycomb => {
            // Tres celdas juntas, la de arriba encendida.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.27;
            let side = r * 3.0_f32.sqrt() * 0.5;
            for (i, at) in
                [vec2(0.0, -r), vec2(-side, r * 0.5), vec2(side, r * 0.5)].into_iter().enumerate()
            {
                let cell: Vec<egui::Pos2> = (0..6)
                    .map(|k| {
                        let a = (k as f32 + 0.5) * std::f32::consts::TAU / 6.0;
                        c + at + vec2(a.cos(), a.sin()) * r * 0.88
                    })
                    .collect();
                let fill = with_alpha(color, if i == 0 { 150 } else { 30 });
                painter.add(egui::Shape::convex_polygon(cell, fill, Stroke::new(1.2, color)));
            }
        }
        VisualPreset::PlenSpiral => {
            // Dos brazos enrollados.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            for (arm, alpha) in [(0.0_f32, 235), (std::f32::consts::PI, 130)] {
                let line: Vec<egui::Pos2> = (0..=48)
                    .map(|i| {
                        let u = i as f32 / 48.0;
                        let (sin, cos) = (arm + u * std::f32::consts::TAU * 1.4).sin_cos();
                        c + vec2(cos, sin) * r * u.powf(0.85)
                    })
                    .collect();
                painter.add(egui::Shape::line(line, Stroke::new(1.3, with_alpha(color, alpha))));
            }
        }
        VisualPreset::PlenFlower => {
            // Dos coronas de cinco pétalos.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.52;
            for (size, shift, alpha) in [(1.0_f32, 0.0_f32, 235), (0.52, 0.5, 140)] {
                let line: Vec<egui::Pos2> = (0..80)
                    .map(|i| {
                        let u = i as f32 / 80.0;
                        let petal = 0.5 + 0.5 * ((u * 5.0 + shift) * std::f32::consts::TAU).cos();
                        let (sin, cos) = ((u - 0.25) * std::f32::consts::TAU).sin_cos();
                        c + vec2(cos, sin) * r * size * (0.35 + 0.65 * petal.powf(0.7))
                    })
                    .collect();
                painter.add(egui::Shape::closed_line(
                    line,
                    Stroke::new(1.2, with_alpha(color, alpha)),
                ));
            }
        }
        VisualPreset::PlenFountain => {
            // Chorros en arco a los dos lados.
            let foot = pos2(rect.center().x, rect.bottom());
            for (reach, high, alpha) in [(0.24_f32, 0.98_f32, 235), (0.48, 0.66, 150)] {
                for side in [-1.0, 1.0] {
                    let line: Vec<egui::Pos2> = (0..=16)
                        .map(|i| {
                            let u = i as f32 / 16.0;
                            let up = rect.height() * high * 4.0 * u * (1.0 - u);
                            foot + vec2(side * reach * rect.width() * u, -up)
                        })
                        .collect();
                    painter
                        .add(egui::Shape::line(line, Stroke::new(1.3, with_alpha(color, alpha))));
                }
            }
        }
        VisualPreset::Spirograph => {
            // Flor de siete pétalos de un solo trazo.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            let line: Vec<egui::Pos2> = (0..=140)
                .map(|i| {
                    let a = i as f32 / 140.0 * std::f32::consts::TAU * 3.0;
                    let (s, t) = (a.sin_cos(), (a * 4.0 / 3.0).sin_cos());
                    c + vec2(s.1 * 0.56 + t.1 * 0.44, s.0 * 0.56 - t.0 * 0.44) * r
                })
                .collect();
            painter.add(egui::Shape::line(line, Stroke::new(1.0, color)));
        }
        VisualPreset::Bolts => {
            // Relámpago con una rama.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            let at = |x: f32, y: f32| c + vec2(x, y) * r;
            let main = vec![
                at(0.25, -1.0),
                at(-0.18, -0.35),
                at(0.14, -0.15),
                at(-0.22, 0.42),
                at(0.0, 0.50),
                at(-0.28, 1.0),
            ];
            painter.add(egui::Shape::line(main, Stroke::new(1.8, color)));
            painter.add(egui::Shape::line(
                vec![at(0.14, -0.15), at(0.48, 0.18), at(0.44, 0.42), at(0.72, 0.68)],
                Stroke::new(1.0, with_alpha(color, 160)),
            ));
        }
        VisualPreset::Pipes => {
            // Un tubo con dos codos y sus uniones.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            let at = |x: f32, y: f32| c + vec2(x, y) * r;
            let path = [
                at(-0.95, 0.55),
                at(-0.25, 0.55),
                at(-0.25, -0.50),
                at(0.50, -0.50),
                at(0.50, 0.95),
            ];
            for pair in path.windows(2) {
                painter.line_segment(
                    [pair[0], pair[1]],
                    Stroke::new(r * 0.30, with_alpha(color, 170)),
                );
            }
            for joint in &path[1..4] {
                painter.circle_filled(*joint, r * 0.25, color);
            }
        }
        VisualPreset::StayTrue => {
            // La cuña del logo.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            for side in [-1.0_f32, 1.0] {
                let wing = vec![
                    c + vec2(0.0, -0.31) * r,
                    c + vec2(side * 0.92, -0.67) * r,
                    c + vec2(side * 0.92, 0.67) * r,
                    c + vec2(0.0, 0.31) * r,
                ];
                let alpha = if side < 0.0 { 255 } else { 170 };
                painter.add(egui::Shape::convex_polygon(
                    wing,
                    with_alpha(color, alpha),
                    Stroke::NONE,
                ));
            }
        }
        VisualPreset::Image => {
            // Marco con un paisaje hecho de puntos.
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.5;
            let frame = Rect::from_center_size(c, vec2(1.9, 1.5) * r);
            painter.rect_stroke(
                frame,
                2.0,
                Stroke::new(1.0, with_alpha(color, 130)),
                StrokeKind::Inside,
            );
            painter.circle_filled(c + vec2(0.45, -0.32) * r, r * 0.15, color);
            for i in 0..7 {
                let x = i as f32 / 3.0 - 1.0;
                let high = 2 + (2.0 - (x + 0.35).abs() * 3.0).max(0.0) as i32;
                for j in 0..high {
                    let at = c + vec2(x * 0.74, 0.55 - j as f32 * 0.24) * r;
                    painter.circle_filled(at, r * 0.075, with_alpha(color, 220));
                }
            }
        }
        VisualPreset::Alchemy => {
            // Espiral de dos brazos: el remolino del feedback.
            let center = rect.center();
            let radius = rect.width().min(rect.height()) * 0.5;
            for arm in 0..2 {
                let phase = arm as f32 * std::f32::consts::PI;
                let points: Vec<egui::Pos2> = (0..32)
                    .map(|i| {
                        let t = i as f32 / 31.0;
                        let a = phase + t * std::f32::consts::TAU * 1.1;
                        center + vec2(a.cos(), a.sin()) * (radius * (0.12 + 0.88 * t))
                    })
                    .collect();
                let stroke = if arm == 0 {
                    Stroke::new(1.5, color)
                } else {
                    Stroke::new(1.0, with_alpha(color, 120))
                };
                painter.add(egui::Shape::line(points, stroke));
            }
            painter.circle_filled(center, 1.8, color);
        }
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    // Interpolación en espacio no premultiplicado para mantener el tono.
    let [ar, ag, ab, aa] = a.to_srgba_unmultiplied();
    let [br, bg, bb, ba] = b.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(mix(ar, br), mix(ag, bg), mix(ab, bb), mix(aa, ba))
}
