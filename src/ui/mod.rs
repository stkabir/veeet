//! Interfaz del visualizador: un panel angosto y translúcido pegado al borde
//! derecho, de arriba abajo. Arriba la escena con su estado (original,
//! guardada o editada), deshacer/rehacer y cerrar; luego los ajustes rápidos;
//! debajo todas las secciones como chips (cualquier ajuste a un clic) y la
//! sección elegida. Nada tapa el centro.
//!
//! La UI solo muta la configuración y devuelve [`MenuAction`]s; los efectos
//! sobre la ventana (guardar, cerrar, cambiar de modo) los ejecuta `app.rs`.

mod describe;
pub mod dock;
pub mod history;
mod menu;
pub mod quick;
mod scene;
mod theme;
pub mod thumbs;
pub mod titlebar;
mod widgets;

use std::borrow::Cow;

use crate::config::{VisualPreset, WindowMode};

/// Un texto con atajos de la ventana (`Ctrl+Z`), como se leen en este sistema.
/// Los globales (`Ctrl+Alt+P`) son iguales en todos: no pasan por aquí.
fn key_text(text: &str) -> Cow<'_, str> {
    if cfg!(target_os = "macos") { text.replace("Ctrl+", "Cmd+").into() } else { text.into() }
}

/// Pestañas del cajón de ajustes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuTab {
    /// Ajustes propios del motor del preset activo.
    #[default]
    Preset,
    Light,
    /// Color, espejo y tiempo del preset activo.
    Color,
    Grid,
    /// Reacción al audio del preset activo (ganancia, golpes…).
    Reaction,
    /// Presets propios: crear, duplicar, renombrar, exportar.
    Library,
    /// Galería local de presets importados.
    Market,
    /// Modo aleatorio: qué escenas y cada cuánto.
    Shuffle,
    Window,
    Audio,
}

/// Los dos grupos del cajón: lo que guarda cada escena y lo de la app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabGroup {
    Scene,
    General,
}

impl MenuTab {
    /// Ajustes que guarda cada escena (preset).
    pub const SCENE: [Self; 5] =
        [Self::Preset, Self::Light, Self::Color, Self::Grid, Self::Reaction];
    /// Ajustes de la app, iguales para todas las escenas.
    pub const GENERAL: [Self; 5] =
        [Self::Shuffle, Self::Library, Self::Market, Self::Window, Self::Audio];

    pub fn group(self) -> TabGroup {
        if Self::SCENE.contains(&self) { TabGroup::Scene } else { TabGroup::General }
    }

    pub fn tabs(group: TabGroup) -> &'static [Self] {
        match group {
            TabGroup::Scene => &Self::SCENE,
            TabGroup::General => &Self::GENERAL,
        }
    }

    pub fn label(self, preset: VisualPreset) -> &'static str {
        match self {
            Self::Preset => preset.name(),
            Self::Light => "Luz",
            Self::Color => "Color",
            Self::Grid => "Mosaico",
            Self::Reaction => "Reacción",
            Self::Library => "Mis presets",
            Self::Market => "Galería",
            Self::Shuffle => "Aleatorio",
            Self::Window => "Ventana",
            Self::Audio => "Fuente de audio",
        }
    }

    /// Título de la sección en el panel.
    pub fn title(self, preset: VisualPreset) -> String {
        match self {
            Self::Preset => format!("Ajustes de {}", preset.name()),
            other => other.label(preset).to_string(),
        }
    }

    /// Qué hay en la sección, para el hover de la navegación.
    pub fn hint(self) -> &'static str {
        match self {
            Self::Preset => "Lo propio de esta escena: forma, movimiento, detalle",
            Self::Light => "Resplandor, exposición, contraste y viñeta",
            Self::Color => "Colores, tono, encuadre, espejo y velocidad",
            Self::Grid => "Repetir la escena en mosaico",
            Self::Reaction => "Cómo responde la escena al audio y a los golpes",
            Self::Library => "Crear, duplicar, renombrar y exportar presets",
            Self::Market => "Presets importados de otras personas",
            Self::Shuffle => "Cambiar de escena solo, cada cuánto y entre cuáles",
            Self::Window => "Siempre visible, controles y actualizaciones",
            Self::Audio => "De qué app o del sistema se escucha el audio",
        }
    }

    /// Pestañas con ajustes que "Restablecer" sabe devolver a fábrica.
    pub fn resettable(self) -> bool {
        !matches!(self, Self::Library | Self::Market)
    }
}

/// A dónde vuelve «Restablecer» una sección de la escena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetTo {
    /// La versión guardada de la escena.
    Saved,
    /// Los valores de fábrica del motor.
    Factory,
}

/// Efectos que la UI pide a la aplicación.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuAction {
    /// Abrir el panel con todos los ajustes.
    Open,
    /// Cerrar el dock (y guardar la config).
    Close,
    /// Restablecer solo los ajustes de la pestaña indicada.
    Reset(MenuTab, ResetTo),
    /// Guardar la escena activa: su borrador pasa a ser lo guardado.
    SaveScene,
    /// Crear una escena propia con los ajustes en uso; la activa vuelve a
    /// lo guardado.
    SaveSceneAsNew,
    /// Tirar los cambios sin guardar de la escena activa.
    DiscardScene,
    /// Toda la escena a fábrica (queda como cambio sin guardar).
    RestoreFactory,
    /// Deshacer el último cambio.
    Undo,
    /// Rehacer lo último deshecho.
    Redo,
    SetMode(WindowMode),
    /// Cambió "siempre visible": hay que reaplicar el z-order.
    TopmostChanged,
    /// Activar el preset con este id.
    SelectPreset(String),
    /// Crear un preset propio con los valores de fábrica de un motor.
    NewPreset(VisualPreset),
    DuplicatePreset(String),
    DeletePreset(String),
    /// Guardar el preset en un archivo para compartirlo.
    ExportPreset(String),
    /// Elegir la foto o el logo de la escena Imagen.
    PickImage,
    /// Elegir archivos de preset e instalarlos en la galería.
    ImportPresets,
    /// Abrir la carpeta de la galería en el Explorador.
    OpenMarketFolder,
    /// Releer la carpeta de la galería.
    RescanMarket,
    /// Modo aleatorio: pasar ya a la siguiente escena.
    ShuffleNext,
    /// Abrir el sitio de Stay True en el navegador.
    OpenWebsite,
    /// Buscar una versión nueva ahora.
    CheckUpdate,
    /// Descargar e instalar la versión disponible.
    ApplyUpdate,
}
