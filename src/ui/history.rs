//! Deshacer y restablecer por pestaña.
//!
//! Solo se versiona lo que el menú puede cambiar: ajustes visuales, de audio
//! y los interruptores de ventana. La geometría de la ventana (que la app
//! actualiza sola) queda fuera, así deshacer nunca mueve la ventana.

use std::collections::VecDeque;

use crate::config::{
    AUDIO_KEYS, AudioCfg, COLOR_KEYS, Config, GRID_KEYS, LIGHT_KEYS, ShuffleCfg, UpdateCfg,
    VisualCfg, WindowCfg,
};

use super::{MenuTab, ResetTo};
use crate::visual::VisualPreset;

/// Cambios que se recuerdan.
const MAX_UNDO: usize = 50;

/// Estado del menú que se puede deshacer.
#[derive(Clone, PartialEq)]
pub struct Snapshot {
    /// Preset activo: deshacer también vuelve a él.
    active_preset: String,
    visual: VisualCfg,
    audio: AudioCfg,
    shuffle: ShuffleCfg,
    follow_spotify: bool,
    always_on_top: bool,
    ui_auto_hide: bool,
    overlay_opacity: f32,
    overlay_click_through: bool,
    check_updates: bool,
}

impl Snapshot {
    pub fn of(config: &Config) -> Self {
        let w = &config.window;
        Self {
            active_preset: config.active_preset.clone(),
            visual: config.visual.clone(),
            audio: config.audio.clone(),
            shuffle: config.shuffle.clone(),
            follow_spotify: w.follow_spotify,
            always_on_top: w.always_on_top,
            ui_auto_hide: w.ui_auto_hide,
            overlay_opacity: w.overlay_opacity,
            overlay_click_through: w.overlay_click_through,
            check_updates: config.update.check_on_start,
        }
    }

    /// `config` está en este estado (compara sin clonar).
    fn matches(&self, config: &Config) -> bool {
        let w = &config.window;
        self.active_preset == config.active_preset
            && self.visual == config.visual
            && self.audio == config.audio
            && self.shuffle == config.shuffle
            && self.follow_spotify == w.follow_spotify
            && self.always_on_top == w.always_on_top
            && self.ui_auto_hide == w.ui_auto_hide
            && self.overlay_opacity == w.overlay_opacity
            && self.overlay_click_through == w.overlay_click_through
            && self.check_updates == config.update.check_on_start
    }

    fn restore(self, config: &mut Config) {
        config.active_preset = self.active_preset;
        config.visual = self.visual;
        config.audio = self.audio;
        config.shuffle = self.shuffle;
        let w = &mut config.window;
        w.follow_spotify = self.follow_spotify;
        w.always_on_top = self.always_on_top;
        w.ui_auto_hide = self.ui_auto_hide;
        w.overlay_opacity = self.overlay_opacity;
        w.overlay_click_through = self.overlay_click_through;
        config.update.check_on_start = self.check_updates;
    }
}

/// Pilas de deshacer y rehacer. Un "cambio" es un gesto completo:
/// arrastrar un slider de principio a fin cuenta como uno solo.
#[derive(Default)]
pub struct History {
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
    /// Estado antes del gesto en curso (mientras el puntero sigue apretado).
    pending: Option<Snapshot>,
}

impl History {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.pending.is_some()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Llamar una vez por frame con el estado previo a la UI y el actual.
    /// `gesture_active` = el puntero sigue apretado.
    pub fn observe(&mut self, before: Snapshot, after: &Config, gesture_active: bool) {
        if self.pending.is_none() && !before.matches(after) {
            self.pending = Some(before);
        }
        if !gesture_active && let Some(snapshot) = self.pending.take() {
            self.push(snapshot);
        }
    }

    /// Guarda un estado explícitamente (antes de restablecer o cambiar de
    /// escena). Un cambio nuevo invalida lo que había para rehacer.
    pub fn push(&mut self, snapshot: Snapshot) {
        self.redo.clear();
        if self.undo.back() != Some(&snapshot) {
            self.undo.push_back(snapshot);
            if self.undo.len() > MAX_UNDO {
                self.undo.pop_front();
            }
        }
    }

    /// Vuelve al estado anterior al último cambio.
    pub fn undo(&mut self, config: &mut Config) -> bool {
        let Some(snapshot) = self.pending.take().or_else(|| self.undo.pop_back()) else {
            return false;
        };
        self.redo.push(Snapshot::of(config));
        snapshot.restore(config);
        true
    }

    /// Rehace lo último que se deshizo.
    pub fn redo(&mut self, config: &mut Config) -> bool {
        let Some(snapshot) = self.redo.pop() else {
            return false;
        };
        self.undo.push_back(Snapshot::of(config));
        snapshot.restore(config);
        true
    }
}

/// Ajustes de la escena que muestra la pestaña `tab`; `None` en las
/// pestañas de la app.
pub fn scene_keys(tab: MenuTab, engine: VisualPreset) -> Option<Vec<&'static str>> {
    Some(match tab {
        // Exactamente lo que muestra la pestaña: ni la variante (se elige en
        // la rejilla) ni el barajado de zonas.
        MenuTab::Preset => super::scene::scene(engine)
            .rows()
            .filter(|row| !matches!(row.kind, super::scene::Kind::Bump(_)))
            .map(|row| row.key)
            .collect(),
        MenuTab::Light => LIGHT_KEYS.to_vec(),
        MenuTab::Color => COLOR_KEYS.to_vec(),
        MenuTab::Grid => GRID_KEYS.to_vec(),
        MenuTab::Reaction => AUDIO_KEYS.to_vec(),
        _ => return None,
    })
}

/// Restablece solo los ajustes que muestra la pestaña `tab`. Los de la
/// escena vuelven a `to` (lo guardado o fábrica); los de la app, a fábrica.
pub fn reset_tab(config: &mut Config, tab: MenuTab, saved: &VisualCfg, to: ResetTo) {
    let v = &mut config.visual;
    if let Some(keys) = scene_keys(tab, v.preset) {
        match to {
            ResetTo::Saved => v.copy_keys(saved, &keys),
            ResetTo::Factory => v.reset_keys(&keys),
        }
        return;
    }
    match tab {
        MenuTab::Shuffle => {
            // Conserva si está encendido: restablecer no lo apaga.
            let enabled = config.shuffle.enabled;
            config.shuffle = ShuffleCfg { enabled, ..ShuffleCfg::default() };
        }
        MenuTab::Window => {
            let dw = WindowCfg::default();
            let w = &mut config.window;
            w.follow_spotify = dw.follow_spotify;
            w.always_on_top = dw.always_on_top;
            w.ui_auto_hide = dw.ui_auto_hide;
            w.overlay_opacity = dw.overlay_opacity;
            w.overlay_click_through = dw.overlay_click_through;
            config.update.check_on_start = UpdateCfg::default().check_on_start;
        }
        MenuTab::Audio => {
            let da = AudioCfg::default();
            let a = &mut config.audio;
            a.mode = da.mode;
            a.process = da.process;
        }
        _ => {}
    }
}
