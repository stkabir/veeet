//! Veeet: visualizador de audio reactivo para Windows, Mac y Linux.
//!
//! Los módulos viven aquí (lib) y el binario (`main.rs`) solo arma la ventana.
//! Así otros proyectos pueden consumir este crate como dependencia: por
//! ejemplo Rust'n'Roll usa `veeet::viz` para alimentar el analizador y pintar
//! los presets sobre wgpu.

// Núcleo: lo que pinta escenas. Sin nada propio de un sistema.
pub mod audio;
pub mod picture;
pub mod preset;
pub mod render;
pub mod visual;

// Editor: la app de Veeet (ventana, captura de audio, menú, actualizaciones).
#[cfg(feature = "editor")]
pub mod app;
#[cfg(feature = "editor")]
pub mod config;
#[cfg(feature = "editor")]
pub mod hotkeys;
#[cfg(feature = "editor")]
pub mod platform;
#[cfg(feature = "editor")]
pub mod shuffle;
#[cfg(feature = "editor")]
pub mod ui;
#[cfg(feature = "editor")]
pub mod update;

/// Superficie pública de la biblioteca de visualizaciones, lista para que una
/// app externa la consuma: análisis (FFT de 2048 y beats), render (presets
/// wgpu con bloom) y presets (solo lectura con [`preset::list`]).
pub mod viz {
    pub use crate::audio::{AnalysisFrame, AnalysisSettings, Analyzer};
    pub use crate::preset;
    pub use crate::render;
    pub use crate::render::wave::{SceneInput, WaveCallback, WaveRenderer};
    pub use crate::visual::{SceneGroup, VisualCfg, VisualPreset};
    /// La versión de egui-wgpu con la que se compila el render: quien lo
    /// use debe compartirla.
    pub use eframe::egui_wgpu;
}
