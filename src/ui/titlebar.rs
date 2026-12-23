//! Barra de título propia del modo ventana (sin la de Windows), bordes para
//! redimensionar y el logo.
//!
//! La barra flota sobre el visualizador y se esconde sola cuando el mouse no
//! se mueve; arrastrarla mueve la ventana y el doble clic la maximiza.

use std::sync::OnceLock;

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Id, Rect, Response, Sense, Stroke, TextureHandle,
    TextureOptions, Ui, ViewportCommand, pos2, vec2,
};
use egui::viewport::ResizeDirection;

use super::theme::{INK, INK_MUTED, INK_SOFT, display, hairline, mono, with_alpha};
use super::widgets::{Glyph, paint_glyph};
use crate::update::CURRENT_VERSION;

/// Alto de la barra de título.
pub const TITLE_H: f32 = 36.0;
/// Grosor de la franja de los bordes que redimensiona.
const EDGE: f32 = 6.0;
const BUTTON_W: f32 = 44.0;
/// Sitio de Stay True, autor de Veeet.
pub const CREDIT_URL: &str = "https://staytruemx.com";
pub const CREDIT: &str = "Hecho por Stay True";

const LOGO_PNG: &[u8] = include_bytes!("../../assets/logo/logo-mark-256.png");

/// Logo de Veeet como textura (se carga una vez).
pub fn logo(ctx: &egui::Context) -> Option<TextureHandle> {
    static LOGO: OnceLock<Option<TextureHandle>> = OnceLock::new();
    LOGO.get_or_init(|| {
        let icon = eframe::icon_data::from_png_bytes(LOGO_PNG)
            .inspect_err(|err| log::warn!("No se pudo cargar el logo: {err}"))
            .ok()?;
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        );
        Some(ctx.load_texture("veeet-logo", image, TextureOptions::LINEAR))
    })
    .clone()
}

/// Dibuja el logo en `rect` con la opacidad `alpha` (0..1).
pub fn paint_logo(ui: &Ui, rect: Rect, alpha: f32) {
    if let Some(texture) = logo(ui.ctx()) {
        ui.painter().image(
            texture.id(),
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::from_white_alpha((alpha.clamp(0.0, 1.0) * 255.0) as u8),
        );
    }
}

/// Lo que la barra deja a la app (lo demás lo resuelve con la ventana).
pub struct TitleOutput {
    /// Se pidió pantalla completa.
    pub fullscreen: bool,
    /// Botón ⋯, de donde sale el menú rápido.
    pub more: Response,
}

/// Barra de título sobre `content`, con opacidad `t` (0 = oculta).
/// `subtitle` es la escena activa.
pub fn draw(ui: &mut Ui, content: Rect, t: f32, subtitle: &str) -> Option<TitleOutput> {
    if t <= 0.01 {
        return None;
    }
    let ctx = ui.ctx().clone();
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let bar = Rect::from_min_size(content.min, vec2(content.width(), TITLE_H));
    let painter = ui.painter();

    // Velo oscuro que se desvanece hacia abajo: legible sin una franja dura.
    let fade = |a: f32| Color32::from_black_alpha((a * t) as u8);
    let mut mesh = egui::Mesh::default();
    let below = Rect::from_min_size(bar.min, vec2(bar.width(), TITLE_H + 18.0));
    mesh.colored_vertex(below.left_top(), fade(190.0));
    mesh.colored_vertex(below.right_top(), fade(190.0));
    mesh.colored_vertex(below.right_bottom(), fade(0.0));
    mesh.colored_vertex(below.left_bottom(), fade(0.0));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));

    // Logo, nombre y escena.
    let logo_rect =
        Rect::from_center_size(pos2(bar.left() + 22.0, bar.center().y), vec2(22.0, 22.0));
    paint_logo(ui, logo_rect, t);
    let alpha = |c: Color32| with_alpha(c, (t * 255.0) as u8);
    let name = painter.text(
        pos2(logo_rect.right() + 8.0, bar.center().y),
        Align2::LEFT_CENTER,
        "Veeet",
        display(14.0),
        alpha(INK),
    );
    let buttons_w = 5.0 * BUTTON_W;
    let sub_left = name.right() + 10.0;
    let sub_max = (bar.right() - buttons_w - 12.0 - sub_left).max(0.0);
    if sub_max > 30.0 {
        let mut job = egui::text::LayoutJob::single_section(
            subtitle.to_owned(),
            egui::TextFormat::simple(mono(10.0), alpha(INK_MUTED)),
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(sub_max);
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter().galley(
            pos2(sub_left, bar.center().y - galley.size().y * 0.5),
            galley,
            alpha(INK_MUTED),
        );
    }

    // Zona de arrastre: toda la barra menos los botones.
    let drag_rect = Rect::from_min_max(bar.min, pos2(bar.right() - buttons_w, bar.bottom()));
    let drag = ui.interact(drag_rect, Id::unique("veeet-titlebar-drag"), Sense::click_and_drag());
    if drag.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    } else if drag.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let logo_hover =
        ui.interact(logo_rect.expand(4.0), Id::unique("veeet-titlebar-logo"), Sense::hover());
    logo_hover.on_hover_text(format!("Veeet {CURRENT_VERSION} · {CREDIT}"));

    // Botones de la ventana, de derecha a izquierda.
    let mut x = bar.right() - BUTTON_W;
    let mut button = |glyph: Glyph, hint: &str, danger: bool| -> Response {
        let rect = Rect::from_min_size(pos2(x, bar.top()), vec2(BUTTON_W, TITLE_H));
        x -= BUTTON_W;
        caption_button(ui, rect, glyph, hint, danger, t)
    };
    if button(Glyph::Close, "Cerrar", true).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
    let (glyph, hint) =
        if maximized { (Glyph::Restore, "Restaurar") } else { (Glyph::Maximize, "Maximizar") };
    if button(glyph, hint, false).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
    if button(Glyph::Minimize, "Minimizar", false).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }
    let fullscreen = button(Glyph::Fullscreen, "Pantalla completa (F11)", false).clicked();
    let more = button(Glyph::More, "Menú rápido (o clic derecho en la escena)", false);
    Some(TitleOutput { fullscreen, more })
}

/// Botón de la barra de título: sin borde, con fondo al pasar el mouse
/// (rojo el de cerrar, como en Windows).
fn caption_button(ui: &Ui, rect: Rect, glyph: Glyph, hint: &str, danger: bool, t: f32) -> Response {
    let response = ui.interact(rect, Id::unique(("veeet-caption", hint)), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    if hovered {
        let fill = if danger { Color32::from_rgb(196, 43, 28) } else { hairline(26) };
        painter.rect_filled(rect, 0.0, fill);
    }
    let color = if hovered { INK } else { INK_SOFT };
    paint_glyph(painter, rect.center(), glyph, with_alpha(color, (t * 255.0) as u8));
    response.on_hover_text(hint)
}

/// Franjas de los bordes y esquinas que redimensionan la ventana sin marco.
pub fn resize_edges(ui: &Ui, content: Rect) {
    let ctx = ui.ctx();
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let (l, r, t, b) = (content.left(), content.right(), content.top(), content.bottom());
    let corner = EDGE * 2.0;
    let zones = [
        (Rect::from_min_max(pos2(l, t), pos2(l + corner, t + corner)), ResizeDirection::NorthWest),
        (Rect::from_min_max(pos2(r - corner, t), pos2(r, t + corner)), ResizeDirection::NorthEast),
        (Rect::from_min_max(pos2(l, b - corner), pos2(l + corner, b)), ResizeDirection::SouthWest),
        (Rect::from_min_max(pos2(r - corner, b - corner), pos2(r, b)), ResizeDirection::SouthEast),
        (Rect::from_min_max(pos2(l, t), pos2(r, t + EDGE)), ResizeDirection::North),
        (Rect::from_min_max(pos2(l, b - EDGE), pos2(r, b)), ResizeDirection::South),
        (Rect::from_min_max(pos2(l, t), pos2(l + EDGE, b)), ResizeDirection::West),
        (Rect::from_min_max(pos2(r - EDGE, t), pos2(r, b)), ResizeDirection::East),
    ];
    for (rect, dir) in zones {
        let response = ui.interact(rect, Id::unique(("veeet-resize", dir as u8)), Sense::drag());
        if response.hovered() || response.dragged() {
            ctx.set_cursor_icon(match dir {
                ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
                ResizeDirection::East | ResizeDirection::West => CursorIcon::ResizeHorizontal,
                ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
                ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
            });
        }
        if response.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}

/// Crédito clicable: versión y «Stay True».
pub fn credit_link(ui: &mut Ui) -> Response {
    let text = format!("v{CURRENT_VERSION} · Stay True");
    let galley = ui.painter().layout_no_wrap(text, mono(9.5), INK_MUTED);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x, 18.0), Sense::click());
    let hovered = response.hovered();
    let color = if hovered { INK } else { INK_MUTED };
    let pos = pos2(rect.left(), rect.center().y - galley.size().y * 0.5);
    let width = galley.size().x;
    ui.painter().galley_with_override_text_color(pos, galley, color);
    if hovered {
        ui.painter().hline(
            pos.x..=pos.x + width,
            rect.bottom() - 2.0,
            Stroke::new(1.0, with_alpha(color, 140)),
        );
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response.on_hover_text(format!("{CREDIT} · {CREDIT_URL}"))
}
