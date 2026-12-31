//! Menú rápido: lo que más se cambia, sin abrir el panel. Sale con clic
//! derecho sobre la escena o con el botón ⋯ de la barra de título.

use eframe::egui::{Popup, Ui};

use super::MenuAction;
use super::menu::{self, Lead};
use super::widgets::Glyph;
use crate::audio::AudioApp;
use crate::audio::sessions::display_exe;
use crate::config::{CaptureMode, Config, WindowMode};
use crate::preset::{Entry, Origin, PresetStore};
use crate::visual::{SceneGroup, VisualPreset};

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
            // Sigue abierto al elegir, para probar varias seguidas.
            |ui| {
                if let Some(id) = scenes(ui, presets, shuffling) {
                    config.shuffle.enabled = false;
                    actions.push(MenuAction::SelectPreset(id));
                }
            },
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

/// Todas las escenas en submenús: los tipos de fábrica y, aparte, las propias
/// y las importadas. Devuelve la que se eligió.
pub(super) fn scenes(ui: &mut Ui, presets: &PresetStore, shuffling: bool) -> Option<String> {
    let mut picked = None;
    // En aleatorio no hay una escena elegida: cambia sola.
    let active = (!shuffling).then(|| presets.active_id());
    let mut group = |ui: &mut Ui, title: &str, members: Vec<&Entry>| {
        let Some(first) = members.first() else { return };
        let is_active = |e: &&&Entry| active == Some(e.preset.id.as_str());
        let chosen = members.iter().find(is_active);
        let lead = Lead::Engine(chosen.unwrap_or(first).preset.engine());
        let value = chosen.map_or("", |e| e.preset.name.as_str());
        menu::group(ui, lead, title, value, chosen.is_some(), |ui| {
            for entry in &members {
                let (preset, edited) = (&entry.preset, entry.has_draft());
                let row = menu::scene(ui, preset.engine(), &preset.name, is_active(&entry), edited);
                let row = if edited { row.on_hover_text("Con cambios sin guardar") } else { row };
                if row.clicked() {
                    picked = Some(preset.id.clone());
                }
            }
        });
    };
    for kind in SceneGroup::all() {
        let of_kind = |e: &&Entry| e.origin == Origin::Builtin && e.preset.engine().group() == kind;
        group(ui, kind.name(), presets.entries().iter().filter(of_kind).collect());
    }
    let from = |origin| presets.entries().iter().filter(|e| e.origin == origin).collect::<Vec<_>>();
    let (mine, imported) = (from(Origin::User), from(Origin::Market));
    if !(mine.is_empty() && imported.is_empty()) {
        menu::line(ui);
        group(ui, "Tuyas", mine);
        group(ui, "Importadas", imported);
    }
    picked
}

/// Los motores por tipo, para empezar una escena nueva con uno.
pub(super) fn engines(ui: &mut Ui) -> Option<VisualPreset> {
    let mut picked = None;
    for kind in SceneGroup::all() {
        let lead = kind.engines().next().map_or(Lead::None, Lead::Engine);
        menu::group(ui, lead, kind.name(), "", false, |ui| {
            for engine in kind.engines() {
                if menu::scene(ui, engine, engine.name(), false, false).clicked() {
                    picked = Some(engine);
                }
            }
        });
    }
    picked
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
    use eframe::egui::{
        Context, Event, FontDefinitions, FontFamily, Modifiers, PointerButton, Pos2, RawInput,
        Rect, Shape, UiBuilder, epaint::ClippedShape, pos2, vec2,
    };

    use super::super::widgets::ghost_button;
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

    /// Dónde quedó el texto `label` en lo último que se dibujó.
    fn find(shapes: &[ClippedShape], label: &str) -> Option<Pos2> {
        fn within(shape: &Shape, label: &str) -> Option<Pos2> {
            match shape {
                Shape::Text(text) if text.galley.text() == label => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                Shape::Vec(shapes) => shapes.iter().find_map(|shape| within(shape, label)),
                _ => None,
            }
        }
        shapes.iter().rev().find_map(|clipped| within(&clipped.shape, label))
    }

    /// El botón abre los tipos, el tipo abre sus motores y el motor se elige.
    #[test]
    fn un_motor_se_elige_desde_su_tipo() {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        let family = fonts.families[&FontFamily::Proportional].clone();
        fonts.families.insert(FontFamily::Name("outfit".into()), family);
        ctx.set_fonts(fonts);

        let mut time = 0.0;
        let mut picked = None;
        let mut frame = |events: Vec<Event>| {
            time += 0.1;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1375.0, 813.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                // Abajo a la derecha, como en el panel: el menú abre hacia arriba.
                let place = Rect::from_min_size(pos2(1000.0, 598.0), vec2(340.0, 34.0));
                ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
                    let button = ghost_button(ui, "Elegir motor");
                    menu::show(Popup::menu(&button), 220.0, |ui| {
                        picked = picked.or(engines(ui));
                    });
                });
            });
            output.textures_delta.clear();
            (output.shapes, picked)
        };
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };

        frame(vec![]);
        let kind = SceneGroup::Sky;
        let engine = kind.engines().next().unwrap();
        for label in ["Elegir motor", kind.name(), engine.name()] {
            let (shapes, _) = frame(vec![]);
            let at = find(&shapes, label).unwrap_or_else(|| panic!("no se ve «{label}»"));
            frame(vec![Event::PointerMoved(at)]);
            frame(vec![press(at, true)]);
            frame(vec![press(at, false)]);
            frame(vec![]);
        }
        assert_eq!(frame(vec![]).1, Some(engine));
    }
}
