use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::visual::clampf;
pub use crate::visual::{
    AUDIO_KEYS, COLOR_KEYS, COMMON_KEYS, ColorMode, GRID_KEYS, LIGHT_KEYS, VisualCfg, VisualPreset,
    range,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    #[default]
    Windowed,
    Fullscreen,
    Docked,
    Overlay,
}

impl WindowMode {
    pub fn next(self) -> Self {
        match self {
            Self::Windowed => Self::Fullscreen,
            Self::Fullscreen => Self::Windowed,
            Self::Docked | Self::Overlay => Self::Windowed,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Windowed => "ventana",
            Self::Fullscreen => "pantalla completa",
            Self::Docked => "acoplado (avanzado)",
            Self::Overlay => "flotante (avanzado)",
        }
    }

    pub fn is_advanced(self) -> bool {
        matches!(self, Self::Docked | Self::Overlay)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockSide {
    #[default]
    Auto,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureMode {
    /// Sigue a la app que esté sonando (Spotify, navegador…).
    #[default]
    Auto,
    /// Solo la app indicada en `AudioCfg::process`, elegida a mano.
    App,
    /// Todo lo que suena en la salida por defecto.
    Device,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowCfg {
    /// Ancho de la ventana acoplada (modo avanzado), en puntos lógicos.
    pub dock_width: f32,
    /// Separación entre Spotify y el visualizador, en puntos lógicos.
    pub dock_gap: f32,
    pub dock_side: DockSide,
    /// Mantener la ventana normal siempre encima.
    pub always_on_top: bool,
    pub overlay_click_through: bool,
    pub hide_when_spotify_minimized: bool,
    /// Opacidad del overlay (0 = invisible, 1 = opaco).
    pub overlay_opacity: f32,
    /// Proceso cuya ventana se usa como referencia para acoplar el visualizador.
    pub target_process: String,
    /// En ventana normal, seguir a Spotify con la barra de título.
    pub follow_spotify: bool,
    /// Geometría recordada de la ventana normal, en puntos lógicos.
    pub windowed_width: f32,
    pub windowed_height: f32,
    pub windowed_x: Option<f32>,
    pub windowed_y: Option<f32>,
    /// Ocultar la interfaz y el cursor en pantalla completa tras inactividad.
    pub ui_auto_hide: bool,
}

impl Default for WindowCfg {
    fn default() -> Self {
        Self {
            dock_width: 420.0,
            dock_gap: 0.0,
            dock_side: DockSide::Auto,
            always_on_top: false,
            overlay_click_through: true,
            hide_when_spotify_minimized: true,
            overlay_opacity: 0.55,
            target_process: "Spotify.exe".to_string(),
            follow_spotify: false,
            windowed_width: 1100.0,
            windowed_height: 650.0,
            windowed_x: None,
            windowed_y: None,
            ui_auto_hide: true,
        }
    }
}

/// Modo aleatorio: va cambiando de preset solo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShuffleCfg {
    pub enabled: bool,
    /// Segundos en cada escena.
    pub interval_secs: f32,
    /// Al cumplirse el tiempo, esperar al próximo golpe (máximo 4 s).
    pub wait_for_beat: bool,
    /// Duración del fundido a negro (salida + entrada).
    pub fade_secs: f32,
    /// Incluir todos los presets, también los que se creen después.
    pub all: bool,
    /// Ids incluidos cuando `all` es falso.
    pub presets: Vec<String>,
}

impl Default for ShuffleCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_secs: 45.0,
            wait_for_beat: true,
            fade_secs: 0.5,
            all: true,
            presets: Vec::new(),
        }
    }
}

pub mod shuffle_range {
    use std::ops::RangeInclusive;
    pub const INTERVAL: RangeInclusive<f32> = 5.0..=600.0;
    pub const FADE: RangeInclusive<f32> = 0.0..=3.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioCfg {
    /// Ejecutable a capturar en modo `App`; en modo `Auto` es la app
    /// preferida cuando varias suenan a la vez.
    pub process: String,
    pub mode: CaptureMode,
}

impl Default for AudioCfg {
    fn default() -> Self {
        Self { process: "Spotify.exe".to_string(), mode: CaptureMode::Auto }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyCfg {
    pub toggle_visible: String,
    pub cycle_mode: String,
    pub toggle_click_through: String,
    pub toggle_debug: String,
    pub toggle_menu: String,
    pub quit: String,
}

impl Default for HotkeyCfg {
    fn default() -> Self {
        Self {
            toggle_visible: "ctrl+alt+v".to_string(),
            cycle_mode: "ctrl+alt+shift+m".to_string(),
            toggle_click_through: "ctrl+alt+t".to_string(),
            toggle_debug: "ctrl+alt+d".to_string(),
            toggle_menu: "ctrl+alt+p".to_string(),
            quit: "ctrl+alt+q".to_string(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub mode: WindowMode,
    pub window: WindowCfg,
    /// Id del preset activo (ver `crate::preset`).
    pub active_preset: String,
    /// Copia de trabajo de los ajustes del preset activo. No va a
    /// config.toml: cada preset se guarda en su propio archivo.
    #[serde(skip)]
    pub visual: VisualCfg,
    pub audio: AudioCfg,
    pub hotkeys: HotkeyCfg,
    /// Modo aleatorio (global, no por preset).
    pub shuffle: ShuffleCfg,
    pub update: UpdateCfg,
    /// Ya se mostró el aviso de bienvenida (cómo abrir los ajustes).
    pub intro_shown: bool,
}

/// Actualizaciones automáticas (ver `crate::update`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateCfg {
    /// Buscar una versión nueva al abrir la app.
    pub check_on_start: bool,
}

impl Default for UpdateCfg {
    fn default() -> Self {
        Self { check_on_start: true }
    }
}

/// Variable de entorno `VEEET_<name>`.
pub fn env_var(name: &str) -> Option<String> {
    std::env::var(format!("VEEET_{name}")).ok()
}

impl Config {
    pub fn path() -> PathBuf {
        crate::preset::data_dir().join("config.toml")
    }

    pub fn load() -> Self {
        let path = Self::path();
        let mut cfg = match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<Self>(&text) {
                Ok(cfg) => {
                    log::info!("Configuración cargada de {}", path.display());
                    cfg
                }
                Err(err) => {
                    // Se aparta el archivo dañado: el próximo guardado no
                    // debe pisar lo que el usuario quiera rescatar.
                    let bad = path.with_extension("toml.bad");
                    log::warn!("Configuración inválida ({err}); se movió a {}", bad.display());
                    let _ = std::fs::rename(&path, &bad);
                    Self::default()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(err) => {
                log::warn!("No se pudo leer {}: {err}", path.display());
                Self::default()
            }
        };
        cfg.sanitize();
        cfg
    }

    /// Lleva a rangos válidos lo que no pasa por [`VisualCfg::clamp`].
    pub fn sanitize(&mut self) {
        let d = WindowCfg::default();
        let w = &mut self.window;
        clampf(&mut w.dock_width, range::DOCK_WIDTH, d.dock_width);
        clampf(&mut w.dock_gap, range::DOCK_GAP, d.dock_gap);
        clampf(&mut w.overlay_opacity, range::OVERLAY_OPACITY, d.overlay_opacity);
        clampf(&mut w.windowed_width, 320.0..=16384.0, d.windowed_width);
        clampf(&mut w.windowed_height, 200.0..=16384.0, d.windowed_height);
        for pos in [&mut w.windowed_x, &mut w.windowed_y] {
            if pos.is_some_and(|v| !v.is_finite() || v.abs() > 65536.0) {
                *pos = None;
            }
        }
        let d = ShuffleCfg::default();
        let s = &mut self.shuffle;
        clampf(&mut s.interval_secs, shuffle_range::INTERVAL, d.interval_secs);
        clampf(&mut s.fade_secs, shuffle_range::FADE, d.fade_secs);
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creando {}", dir.display()))?;
        }
        crate::preset::write_atomic(&path, &toml::to_string_pretty(self)?)
    }
}
