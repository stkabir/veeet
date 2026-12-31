//! Mac y Linux: basta con lo que ofrece egui.

use std::ffi::OsStr;

use eframe::egui::{self, ViewportCommand, WindowLevel};

/// La ventana de la app. Aquí las órdenes van por egui y no hace falta más.
#[derive(Clone, Copy, Debug)]
pub struct Window;

pub fn window_from_raw(_handle: raw_window_handle::RawWindowHandle) -> Option<Window> {
    Some(Window)
}

/// Esc presionado en la ventana: a egui solo le llegan las teclas con el foco.
pub fn escape_pressed(_window: Window, ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_down(egui::Key::Escape))
}

/// La barra del sistema no se ve: la app dibuja la suya.
pub fn set_dark_title_bar(_window: Window, _dark: bool) {}

pub fn focus_window(_window: Window, ctx: &egui::Context) {
    ctx.send_viewport_cmd(ViewportCommand::Focus);
}

pub fn set_topmost(_window: Window, ctx: &egui::Context, topmost: bool) {
    let level = if topmost { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
}

/// Identificador de la ventana, para el panel de depuración.
pub fn window_id(_window: Window) -> isize {
    0
}

/// Abre una carpeta o una página con el programa que use el sistema.
pub fn open(target: impl AsRef<OsStr>) -> std::io::Result<()> {
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let mut child = std::process::Command::new(opener).arg(target).spawn()?;
    // Se espera aparte: sin eso quedaría un proceso zombi hasta cerrar Veeet.
    std::thread::spawn(move || child.wait());
    Ok(())
}
