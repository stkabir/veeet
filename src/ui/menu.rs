//! El menú de toda la app: el rápido, el de escenas, «Restablecer» y el de
//! cada preset. Las opciones llevan su glifo al frente y los grupos dicen a la
//! derecha lo que tienen elegido, para leerlo sin abrirlos.

use eframe::egui::containers::menu::{MenuConfig, SubMenu, SubMenuButton};
use eframe::egui::{
    self, Align, Color32, CursorIcon, Popup, PopupCloseBehavior, Rect, Response, Role, ScrollArea,
    Sense, Shape, Stroke, Ui, WidgetInfo, pos2, vec2,
};

use super::theme::{
    BRAND_BLUE, BRAND_CYAN, BRAND_VIOLET, INK, INK_MUTED, INK_SOFT, ON_ACCENT, SLATE, apply_style,
    body, display, hairline, mono,
};
use super::widgets::{Glyph, draw_preset_icon, paint_glyph};
use crate::config::VisualPreset;

/// Aire entre el borde del menú y sus opciones. El redondeo de las opciones es
/// el del menú menos este margen, para que las curvas sean paralelas.
const MARGIN: i8 = 6;
const RADIUS: u8 = 12;
const ITEM_RADIUS: f32 = 6.0;
const ITEM_HEIGHT: f32 = 32.0;
/// Sangría del texto de las opciones.
const INDENT: f32 = 10.0;
const SUBMENU_WIDTH: f32 = 200.0;

/// Lo que va antes del texto de una opción.
#[derive(Clone, Copy)]
pub enum Lead {
    None,
    Glyph(Glyph),
    /// Icono del motor de una escena.
    Engine(VisualPreset),
}

/// Colores y medidas de los menús, también en los submenús (se pintan aparte
/// y no heredan el estilo de quien los abre).
fn style(ui: &mut Ui) {
    apply_style(ui, BRAND_CYAN);
    ui.spacing_mut().item_spacing = vec2(6.0, 2.0);
}

/// Alto que cabe en la ventana: un menú más largo se desplaza.
fn max_height(ui: &Ui) -> f32 {
    (ui.ctx().content_rect().height() - 2.0 * f32::from(MARGIN) - 16.0).max(80.0)
}

fn frame() -> egui::Frame {
    egui::Frame::new()
        .fill(SLATE)
        .stroke(Stroke::new(1.0, hairline(26)))
        .corner_radius(RADIUS)
        .inner_margin(MARGIN)
        .shadow(egui::Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(120),
        })
}

/// Muestra un menú de `width` de ancho. Sigue abierto al elegir: cada opción
/// decide si lo cierra (`ui.close()`).
pub fn show(popup: Popup<'_>, width: f32, add: impl FnOnce(&mut Ui)) {
    popup.close_behavior(PopupCloseBehavior::CloseOnClickOutside).gap(4.0).frame(frame()).show(
        |ui| {
            style(ui);
            ui.set_width(width);
            ScrollArea::vertical().max_height(max_height(ui)).show(ui, add);
        },
    );
}

/// Fondo de la opción y lo que lleva al frente. Devuelve dónde va el texto.
fn row(ui: &Ui, rect: Rect, lit: bool, lead: Lead, color: Color32) -> Rect {
    if lit {
        ui.painter().rect_filled(rect, ITEM_RADIUS, hairline(20));
    }
    let mut text = rect.shrink2(vec2(INDENT, 0.0));
    let spot = pos2(text.left() + 8.0, text.center().y);
    match lead {
        Lead::None => return text,
        Lead::Glyph(glyph) => paint_glyph(ui.painter(), spot, glyph, color),
        Lead::Engine(engine) => {
            let icon = Rect::from_center_size(spot, vec2(15.0, 15.0));
            draw_preset_icon(ui.painter(), icon, engine, color);
        }
    }
    text.min.x += 26.0;
    text
}

/// Texto de una línea dentro de `rect`, recortado si no cabe.
fn text_in(ui: &Ui, rect: Rect, text: &str, font: egui::FontId, color: Color32, align: Align) {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(font, color),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width().max(0.0));
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let x = match align {
        Align::Max => rect.right() - galley.size().x,
        _ => rect.left(),
    };
    ui.painter().galley(pos2(x, rect.center().y - galley.size().y * 0.5), galley, color);
}

/// Reserva el sitio de una opción. El segundo valor dice si va resaltada.
fn slot(ui: &mut Ui, height: f32) -> (Rect, Response, bool) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let lit = ui.is_enabled() && (response.hovered() || response.has_focus());
    if response.hovered() && ui.is_enabled() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    (rect, response, lit)
}

/// Las deshabilitadas ya las atenúa egui.
fn ink(lit: bool) -> Color32 {
    if lit { INK } else { INK_SOFT }
}

/// Opción que hace algo. `value` se lee a la derecha: su atajo, por ejemplo.
pub fn action(ui: &mut Ui, lead: Lead, label: &str, value: &str) -> bool {
    let (rect, response, lit) = slot(ui, ITEM_HEIGHT);
    let color = ink(lit);
    let mut text = row(ui, rect, lit, lead, color);
    if !value.is_empty() {
        let galley = ui.painter().layout_no_wrap(value.to_owned(), mono(9.5), INK_MUTED);
        let place = text.with_min_x(text.right() - galley.size().x);
        text_in(ui, place, value, mono(9.5), INK_MUTED, Align::Max);
        text.max.x = place.left() - 8.0;
    }
    text_in(ui, text, label, body(12.5), color, Align::Min);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    response.clicked()
}

/// Una de varias. La elegida va en el color de lo activo y con palomita.
pub fn choice(ui: &mut Ui, lead: Lead, label: &str, selected: bool) -> bool {
    pick(ui, lead, label, selected, false).clicked()
}

/// Una escena: icono del motor y nombre. `edited` le pone el punto de los
/// cambios sin guardar.
pub fn scene(
    ui: &mut Ui,
    engine: VisualPreset,
    name: &str,
    selected: bool,
    edited: bool,
) -> Response {
    pick(ui, Lead::Engine(engine), name, selected, edited)
}

fn pick(ui: &mut Ui, lead: Lead, label: &str, selected: bool, edited: bool) -> Response {
    let (rect, response, lit) = slot(ui, ITEM_HEIGHT);
    let color = if selected { BRAND_CYAN } else { ink(lit) };
    let mut text = row(ui, rect, lit, lead, color);
    if selected {
        let c = text.right_center() - vec2(6.0, 0.0);
        let check = vec![c + vec2(-5.0, 0.0), c + vec2(-1.5, 3.5), c + vec2(5.0, -4.0)];
        ui.painter().add(Shape::line(check, Stroke::new(1.6, color)));
        text.max.x -= 20.0;
    }
    if edited {
        ui.painter().circle_filled(text.right_center() - vec2(4.0, 0.0), 3.0, BRAND_VIOLET);
        text.max.x -= 14.0;
    }
    text_in(ui, text, label, body(12.5), color, Align::Min);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, selected, label));
    response
}

/// Opción que se prende y se apaga: el interruptor no se confunde con elegir
/// una de varias. Devuelve si cambió.
pub fn toggle(ui: &mut Ui, lead: Lead, label: &str, on: &mut bool) -> bool {
    let (rect, response, lit) = slot(ui, ITEM_HEIGHT);
    let clicked = response.clicked();
    if clicked {
        *on = !*on;
    }
    let color = ink(lit);
    let mut text = row(ui, rect, lit, lead, color);
    let t = ui.ctx().animate_bool_with_time(response.id, *on, 0.12);
    let track = Rect::from_center_size(text.right_center() - vec2(14.0, 0.0), vec2(28.0, 16.0));
    ui.painter().rect_filled(track, 8.0, if *on { BRAND_CYAN } else { hairline(36) });
    let knob = pos2(egui::lerp(track.left() + 8.0..=track.right() - 8.0, t), track.center().y);
    ui.painter().circle_filled(knob, 6.0, if *on { ON_ACCENT } else { INK_MUTED });
    text.max.x = track.left() - 8.0;
    text_in(ui, text, label, body(12.5), color, Align::Min);
    let (enabled, state) = (ui.is_enabled(), *on);
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, state, label));
    clicked
}

/// Opción con una línea de detalle debajo.
pub fn detailed(ui: &mut Ui, title: &str, sub: &str) -> Response {
    let (rect, response, lit) = slot(ui, 42.0);
    let color = ink(lit);
    let text = row(ui, rect, lit, Lead::None, color);
    let (top, bottom) = text.shrink2(vec2(0.0, 4.0)).split_top_bottom_at_fraction(0.55);
    text_in(ui, top, title, body(12.5), color, Align::Min);
    text_in(ui, bottom, sub, mono(9.0), INK_MUTED, Align::Min);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, title));
    response
}

/// Submenú: a la derecha, lo elegido dentro. `active` lo marca como encendido.
pub fn group(
    ui: &mut Ui,
    lead: Lead,
    label: &str,
    value: &str,
    active: bool,
    add: impl FnOnce(&mut Ui),
) {
    let (rect, response, lit) = slot(ui, ITEM_HEIGHT);
    let menu_style = |s: &mut egui::Style| {
        s.visuals.window_fill = SLATE;
        s.visuals.window_stroke = Stroke::new(1.0, hairline(26));
        s.visuals.menu_corner_radius = RADIUS.into();
        s.spacing.menu_margin = MARGIN.into();
    };
    let config = MenuConfig::new()
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .style(egui::style::StyleModifier::new(menu_style));
    let open = SubMenu::new()
        .config(config)
        .show(ui, &response, |ui| {
            style(ui);
            ui.set_width(SUBMENU_WIDTH);
            ScrollArea::vertical().max_height(max_height(ui).min(430.0)).show(ui, add);
        })
        .is_some();
    let lit = lit || open;
    let color = ink(lit);
    let mut text = row(ui, rect, lit, lead, color);
    let arrow = Rect::from_center_size(text.right_center() - vec2(5.0, 0.0), vec2(12.0, 12.0));
    ui.painter().add(SubMenuButton::arrow_shape(arrow, INK_MUTED));
    text.max.x = arrow.left() - 6.0;
    // El valor cede espacio al nombre, que es lo que se busca.
    let name_w = ui.painter().layout_no_wrap(label.to_owned(), body(12.5), color).size().x;
    let place = text.with_min_x((text.left() + name_w + 12.0).min(text.right()));
    let value_ink = if active { BRAND_CYAN } else { INK_MUTED };
    text_in(ui, place, value, body(11.5), value_ink, Align::Max);
    text.max.x = place.left();
    text_in(ui, text, label, body(12.5), color, Align::Min);
    let enabled = ui.is_enabled();
    let spoken = if value.is_empty() { label.to_owned() } else { format!("{label}: {value}") };
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &spoken));
}

pub fn line(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    let line = rect.shrink2(vec2(INDENT, 0.0));
    ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, hairline(20)));
}

/// Título de una parte del menú.
pub fn heading(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let place = rect.shrink2(vec2(INDENT, 0.0)).translate(vec2(0.0, 3.0));
    text_in(ui, place, &text.to_uppercase(), display(10.0), BRAND_BLUE, Align::Min);
}

/// Texto informativo, alineado con las opciones.
pub fn note(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    text_in(ui, rect.shrink2(vec2(INDENT, 0.0)), text, body(11.5), INK_MUTED, Align::Min);
}
