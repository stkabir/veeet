//! Menú rápido: lo que más se cambia, sin abrir el panel. Sale con clic
//! derecho sobre la escena o con el botón ⋯ de la barra de título.

use eframe::egui::{Popup, Ui};

use super::MenuAction;
use super::menu::{self, Lead};
use super::widgets::Glyph;
use crate::audio::AudioApp;
use crate::audio::sessions::display_exe;
use crate::config::{CaptureMode, Config, WindowMode};
use crate::preset::{Origin, PresetStore};

const WIDTH: f32 = 250.0;

/// Tiempos por escena que se ofrecen; el panel permite cualquier otro.
const INTERVALS: [f32; 6] = [15.0, 30.0, 45.0, 60.0, 120.0, 300.0];

fn interval_label(secs: f32) -> String {
    if secs >= 60.0 && secs % 60.0 == 0.0 {
        format!("{:.0} min", secs / 60.0)
    } else {
        format!("{secs:.0} s")
    }
}

fn mode_label(mode: WindowMode) -> &'static str {
    match mode {
        WindowMode::Windowed => "Ventana",
        WindowMode::Fullscreen => "Pantalla completa",
        WindowMode::Docked => "Acoplada",
        WindowMode::Overlay => "Flotante",
    }
}

/// Muestra el menú en `popup`. Muta `config` en sitio y devuelve los efectos
/// que debe ejecutar la app, igual que el panel.
pub fn show(
    popup: Popup<'_>,
    config: &mut Config,
    presets: &PresetStore,
    apps: &[AudioApp],
) -> Vec<MenuAction> {
    let mut actions = Vec::new();
    menu::show(popup, WIDTH, |ui| {
        let active = presets.active();
        let shuffling = config.shuffle.enabled;
        menu::group(
            ui,
            Lead::Engine(config.visual.preset),
            "Escena",
            &active.preset.name,
            false,
            |ui| scenes(ui, presets, &mut actions),
        );
        let every = interval_label(config.shuffle.interval_secs);
        let value = if shuffling { format!("Cada {every}") } else { "No".to_string() };
        menu::group(ui, Lead::Glyph(Glyph::Dice), "Aleatorio", &value, shuffling, |ui| {
            shuffle(ui, config, &mut actions);
        });
        let source = match config.audio.mode {
            CaptureMode::Auto => "Automático".to_string(),
            CaptureMode::Device => "Todo el sistema".to_string(),
            CaptureMode::App => display_exe(&config.audio.process),
        };
        menu::group(ui, Lead::Glyph(Glyph::Wave), "Audio", &source, false, |ui| {
            audio(ui, config, apps);
        });
        let mode = mode_label(config.mode);
        menu::group(ui, Lead::Glyph(Glyph::Maximize), "Ventana", mode, false, |ui| {
            window(ui, config, &mut actions);
        });
        menu::line(ui);
        ui.add_enabled_ui(active.params_editable() && active.has_draft(), |ui| {
            if menu::action(ui, Lead::Glyph(Glyph::Save), "Guardar escena", "Ctrl+S") {
                actions.push(MenuAction::SaveScene);
                ui.close();
            }
        });
        let (label, target) = if config.mode == WindowMode::Fullscreen {
            ("Salir de pantalla completa", WindowMode::Windowed)
        } else {
            ("Pantalla completa", WindowMode::Fullscreen)
        };
        if menu::action(ui, Lead::Glyph(Glyph::Fullscreen), label, "F11") {
            actions.push(MenuAction::SetMode(target));
            ui.close();
        }
        menu::line(ui);
        if menu::action(ui, Lead::Glyph(Glyph::Sliders), "Todos los ajustes…", "") {
            actions.push(MenuAction::Open);
            ui.close();
        }
    });
    actions
}

/// Todas las escenas por procedencia. El menú sigue abierto al elegir, para
/// probar varias seguidas.
fn scenes(ui: &mut Ui, presets: &PresetStore, actions: &mut Vec<MenuAction>) {
    let active = presets.active_id();
    for (origin, title) in
        [(Origin::User, "Tuyas"), (Origin::Market, "Importadas"), (Origin::Builtin, "De fábrica")]
    {
        let mut entries = presets.entries().iter().filter(|e| e.origin == origin).peekable();
        if entries.peek().is_none() {
            continue;
        }
        menu::heading(ui, title);
        for entry in entries {
            let id = &entry.preset.id;
            let lead = Lead::Engine(entry.preset.engine());
            if menu::choice(ui, lead, &entry.preset.name, id == active) {
                actions.push(MenuAction::SelectPreset(id.clone()));
            }
        }
    }
}

fn shuffle(ui: &mut Ui, config: &mut Config, actions: &mut Vec<MenuAction>) {
    let s = &mut config.shuffle;
    if menu::toggle(ui, Lead::None, "Cambiar de escena solo", &mut s.enabled) && s.enabled {
        // Arranca ya con otra escena.
        actions.push(MenuAction::ShuffleNext);
    }
    menu::toggle(ui, Lead::None, "Cambiar en el golpe", &mut s.wait_for_beat);
    menu::heading(ui, "Cada");
    for secs in INTERVALS {
        if menu::choice(ui, Lead::None, &interval_label(secs), s.interval_secs == secs) {
            s.interval_secs = secs;
        }
    }
    menu::line(ui);
    if menu::action(ui, Lead::None, "Siguiente ahora", "") {
        actions.push(MenuAction::ShuffleNext);
    }
}

fn audio(ui: &mut Ui, config: &mut Config, apps: &[AudioApp]) {
    let a = &mut config.audio;
    for (mode, label) in
        [(CaptureMode::Auto, "Automático"), (CaptureMode::Device, "Todo el sistema")]
    {
        if menu::choice(ui, Lead::None, label, a.mode == mode) {
            a.mode = mode;
        }
    }
    menu::heading(ui, "Solo una app");
    let fixed = a.mode == CaptureMode::App;
    // La app fijada se ve aunque ahora no suene.
    if fixed && !apps.iter().any(|app| app.exe.eq_ignore_ascii_case(&a.process)) {
        menu::choice(ui, Lead::None, &display_exe(&a.process), true);
    } else if apps.is_empty() {
        menu::note(ui, "No suena nada");
    }
    for app in apps {
        let selected = fixed && a.process.eq_ignore_ascii_case(&app.exe);
        if menu::choice(ui, Lead::None, &app.display_name(), selected) {
            a.mode = CaptureMode::App;
            a.process = app.exe.clone();
        }
    }
}

fn window(ui: &mut Ui, config: &mut Config, actions: &mut Vec<MenuAction>) {
    for (mode, label) in [
        (WindowMode::Windowed, "Ventana"),
        (WindowMode::Docked, "Acoplar a Spotify"),
        (WindowMode::Overlay, "Flotante sobre Spotify"),
    ] {
        let selected = config.mode == mode;
        if menu::choice(ui, Lead::None, label, selected) && !selected {
            actions.push(MenuAction::SetMode(mode));
            ui.close();
        }
    }
    menu::line(ui);
    if menu::toggle(ui, Lead::None, "Siempre visible", &mut config.window.always_on_top) {
        actions.push(MenuAction::TopmostChanged);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::shuffle_range;

    #[test]
    fn los_tiempos_del_menu_caben_en_el_panel() {
        assert!(INTERVALS.iter().all(|secs| shuffle_range::INTERVAL.contains(secs)));
    }

    #[test]
    fn los_tiempos_se_leen_en_minutos_exactos() {
        assert_eq!(interval_label(45.0), "45 s");
        assert_eq!(interval_label(60.0), "1 min");
        assert_eq!(interval_label(90.0), "90 s");
        assert_eq!(interval_label(300.0), "5 min");
    }
}
