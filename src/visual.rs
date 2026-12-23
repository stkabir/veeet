//! Ajustes visuales de una escena ([`VisualCfg`]) y sus motores
//! ([`VisualPreset`]). Es lo que comparten el editor (Veeet) y quien solo
//! pinta escenas (Rust'n'Roll).

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualPreset {
    /// Los presets retirados cargan como la onda, así una config vieja no
    /// pierde el resto de los ajustes.
    #[default]
    #[serde(
        alias = "bars",
        alias = "radial",
        alias = "ocean_mist",
        alias = "battery",
        alias = "musical_colors",
        alias = "infinity",
        alias = "infinito",
        alias = "spiral"
    )]
    WavyForm3,
    /// La onda de Vizz envuelta en un círculo centrado.
    WaveRing,
    /// Recreación original inspirada en Alchemy de Windows Media Player.
    Alchemy,
    /// Recreación original inspirada en Ambience de Windows Media Player.
    /// Huracán se retiró: sus presets cargan como Ambiente.
    #[serde(alias = "hurricane")]
    Ambience,
    /// Recreación original inspirada en Scope (Bars and Waves) de WMP.
    Scope,
    /// Recreación original inspirada en Ambience · Niagara de WMP: marcas en
    /// espejo nacen abajo y suben dejando estelas con escalones.
    #[serde(alias = "lightning")]
    Niagara,
    /// Recreación original inspirada en Ambience · Windmill de WMP: una franja
    /// gira como aspa y barre una nube luminosa.
    Windmill,
    /// Una X de ondas a pantalla completa que gira y deja una estela
    /// líquida que llena la pantalla (inspirada en "X Marks the Spot" de WMP).
    #[serde(rename = "xmarks")]
    XMarks,
    /// Partículas que siguen un campo de flujo y estallan en el beat.
    Particles,
    /// Rayos desde el centro que laten con las bandas del espectro; en cada
    /// golpe un fogonazo empuja la estela hacia afuera.
    Corona,
    /// Rayos desde el centro que giran con los graves (estilo Spikes/Bass
    /// Spin de WMP).
    Spikes,
    /// Esfera lat/long que se deforma con el espectro: la mezcla pareja de
    /// siempre. Las escenas guardadas como `sphere` cargan como esta.
    #[serde(alias = "sphere")]
    SphereBubble,
    /// Esfera en modo pulso: cada zona sube como montaña con meseta.
    SpherePulse,
    /// Esfera de picos: en cada golpe nace un pico al azar que estira y jala
    /// al resto de la superficie, como una jalea halada.
    Gravity,
    /// Recreación del Plenoptic de WMP: círculos/líneas de onda con humo
    /// (mecánica medida del port MIT wmp-legacy-visualizers).
    /// Círculos ahumados. Las escenas guardadas como `plenoptic` cargan
    /// como esta.
    #[serde(alias = "plenoptic")]
    PlenCircles,
    /// Líneas de onda en espejo.
    PlenLines,
    /// Barras de espectro espejadas.
    PlenBars,
    /// Atractor de Lorenz (la mariposa) dibujándose en vivo con estela.
    /// Las escenas guardadas como `attractor` cargan como Lorenz.
    #[serde(alias = "attractor")]
    Lorenz,
    /// Atractor de Rössler: espiral plana que sube y cae en cascada.
    Rossler,
    /// Atractor de Aizawa: un toro que se deshace hacia su centro.
    Aizawa,
    /// Atractor de Thomas: senos entrelazados, giro lento y sinuoso.
    Thomas,
}

impl VisualPreset {
    /// Todos los motores, en el orden de la galería (el mismo de [`ENGINES`]).
    pub fn all() -> [Self; 21] {
        [
            Self::WavyForm3,
            Self::WaveRing,
            Self::Alchemy,
            Self::Ambience,
            Self::Scope,
            Self::Niagara,
            Self::Windmill,
            Self::XMarks,
            Self::Particles,
            Self::Corona,
            Self::Spikes,
            Self::SphereBubble,
            Self::SpherePulse,
            Self::Gravity,
            Self::PlenCircles,
            Self::PlenLines,
            Self::PlenBars,
            Self::Lorenz,
            Self::Rossler,
            Self::Aizawa,
            Self::Thomas,
        ]
    }

    /// Todo lo que distingue a este motor.
    pub fn info(self) -> &'static EngineInfo {
        &ENGINES[self as usize]
    }

    /// Clave estable del motor (nombre de archivo e id de los presets base).
    pub fn key(self) -> &'static str {
        self.info().key
    }

    /// Nombre visible del motor y de su preset de fábrica.
    pub fn name(self) -> &'static str {
        self.info().name
    }

    /// Motor por clave o alias (variable `VEEET_PRESET`).
    pub fn from_alias(name: &str) -> Option<Self> {
        let name = name.trim().to_lowercase();
        Self::all().into_iter().find(|engine| {
            let info = engine.info();
            info.key == name || info.aliases.contains(&name.as_str())
        })
    }

    /// Ajustes propios del motor, además de [`COMMON_KEYS`]. Lo demás no se
    /// usa y no se guarda en el archivo del preset.
    pub fn keys(self) -> &'static [&'static str] {
        self.info().keys
    }

    /// El ajuste `key` lo usa este motor.
    pub fn uses(self, key: &str) -> bool {
        COMMON_KEYS.contains(&key) || self.keys().contains(&key)
    }
}

/// Lo que distingue a cada motor, en un solo lugar.
pub struct EngineInfo {
    pub key: &'static str,
    pub name: &'static str,
    /// Otros nombres que acepta `VEEET_PRESET`.
    pub aliases: &'static [&'static str],
    /// Acento de la interfaz.
    pub accent: [u8; 3],
    /// Valores de fábrica: TOML con los ajustes que usa el motor. Se editan
    /// con `cargo run --example factory`, no a mano.
    pub factory: &'static str,
    /// Ajustes propios (además de [`COMMON_KEYS`]).
    pub keys: &'static [&'static str],
    /// Dibuja sobre la estela de feedback de GPU.
    pub feedback: bool,
}

/// En el orden de [`VisualPreset`] (lo verifica un test).
pub const ENGINES: [EngineInfo; 21] = [
    EngineInfo {
        key: "wavy_form3",
        name: "Onda",
        aliases: &["wave", "onda", "wavy"],
        accent: [96, 226, 255],
        factory: include_str!("factory/wavy_form3.toml"),
        keys: &[
            "sensitivity",
            "freq_influence",
            "glow",
            "line_width",
            "line_count",
            "line_variation",
            "variation_speed",
            "camera_z",
            "wave_width",
        ],
        feedback: false,
    },
    EngineInfo {
        key: "wave_ring",
        name: "Anillo",
        aliases: &["ring", "anillo"],
        accent: [255, 178, 92],
        factory: include_str!("factory/wave_ring.toml"),
        keys: &[
            "sensitivity",
            "freq_influence",
            "fx_glow",
            "line_width",
            "ring_radius",
            "ring_rotation",
            "ring_bands",
            "ring_trail",
            "ring_inner",
            "ring_amplitude",
            "ring_flow",
            "ring_steps",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "alchemy",
        name: "Alquimia",
        aliases: &["alquimia"],
        accent: [110, 235, 170],
        factory: include_str!("factory/alchemy.toml"),
        keys: &[
            "alchemy_trail",
            "alchemy_speed",
            "alchemy_complexity",
            "alchemy_kaleido",
            "alchemy_glow",
            "alchemy_size",
            "alchemy_particles",
            "alchemy_star",
            "alchemy_mode_time",
            "alchemy_motion",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "ambience",
        name: "Ambiente",
        aliases: &["ambiente", "hurricane", "huracan"],
        accent: [178, 140, 255],
        factory: include_str!("factory/ambience.toml"),
        keys: &[
            "ambience_speed",
            "ambience_scale",
            "ambience_glow",
            "ambience_brightness",
            "ambience_morph",
            "ambience_density",
            "ambience_warp",
        ],
        feedback: false,
    },
    EngineInfo {
        key: "scope",
        name: "Trazo",
        aliases: &["trazo"],
        accent: [150, 255, 100],
        factory: include_str!("factory/scope.toml"),
        keys: &[
            "sensitivity",
            "freq_influence",
            "fx_glow",
            "fx_trail",
            "line_width",
            "scope_height",
            "scope_expand",
            "scope_blur",
            "scope_mirror",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "niagara",
        name: "Niagara",
        aliases: &["lightning", "rayos"],
        accent: [90, 225, 225],
        factory: include_str!("factory/niagara.toml"),
        keys: &[
            "sensitivity",
            "freq_influence",
            "fx_glow",
            "fx_trail",
            "niagara_speed",
            "niagara_emit",
            "niagara_squeeze",
            "niagara_steps",
            "niagara_line",
            "niagara_continuous",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "windmill",
        name: "Molino",
        aliases: &["molino"],
        accent: [255, 140, 110],
        factory: include_str!("factory/windmill.toml"),
        keys: &[
            "sensitivity",
            "freq_influence",
            "fx_glow",
            "fx_trail",
            "windmill_speed",
            "windmill_width",
            "windmill_join",
            "windmill_edge_gap",
            "windmill_edge_lines",
            "windmill_blur",
            "windmill_amplitude",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "xmarks",
        name: "X Marca",
        aliases: &["x", "xmarca", "x_marks"],
        accent: [255, 214, 80],
        factory: include_str!("factory/xmarks.toml"),
        keys: &[
            "sensitivity",
            "freq_influence",
            "fx_glow",
            "fx_trail",
            "line_width",
            "xmarks_spin",
            "xmarks_amplitude",
            "xmarks_zoom",
            "xmarks_sparkles",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "particles",
        name: "Partículas",
        aliases: &["particulas", "partículas"],
        accent: [255, 120, 200],
        factory: include_str!("factory/particles.toml"),
        keys: &[
            "fx_glow",
            "fx_trail",
            "particles_grid",
            "particles_tension",
            "particles_shock",
            "particles_size",
            "particles_links",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "corona",
        name: "Corona",
        aliases: &["sol", "sun"],
        accent: [255, 170, 60],
        factory: include_str!("factory/corona.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "corona_rays",
            "corona_speed",
            "corona_amplitude",
            "corona_flare",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "spikes",
        name: "Espigas",
        aliases: &["espinas", "espigas"],
        accent: [164, 235, 12],
        factory: include_str!("factory/spikes.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "line_width",
            "spike_rays",
            "spike_speed",
            "spike_amplitude",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "sphere_bubble",
        name: "Esfera burbuja",
        aliases: &["esfera", "burbuja"],
        accent: [110, 160, 255],
        factory: include_str!("factory/sphere_bubble.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "sphere_rings",
            "sphere_speed",
            "sphere_bulge",
            "sphere_density",
            "sphere_shuffle",
            "particles_size",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "sphere_pulse",
        name: "Esfera pulso",
        aliases: &["pulso"],
        accent: [110, 160, 255],
        factory: include_str!("factory/sphere_pulse.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "sphere_rings",
            "sphere_speed",
            "sphere_bulge",
            "sphere_density",
            "sphere_tip",
            "sphere_shuffle",
            "particles_size",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "gravity",
        name: "Gravedad",
        aliases: &["gravedad"],
        accent: [200, 120, 255],
        factory: include_str!("factory/gravity.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "sphere_density",
            "sphere_speed",
            "sphere_bulge",
            "sphere_tip",
            "particles_size",
            "pull_peaks",
            "pull_slide",
            "pull_radius",
            "pull_texture",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "plen_circles",
        name: "Plenóptico círculos",
        aliases: &["plenoptico", "plenóptico"],
        accent: [120, 190, 255],
        factory: include_str!("factory/plen_circles.toml"),
        keys: &["sensitivity", "freq_influence", "fx_glow", "fx_trail", "line_width"],
        feedback: true,
    },
    EngineInfo {
        key: "plen_lines",
        name: "Plenóptico líneas",
        aliases: &["lineas"],
        accent: [255, 170, 90],
        factory: include_str!("factory/plen_lines.toml"),
        keys: &["sensitivity", "freq_influence", "fx_glow", "fx_trail", "line_width"],
        feedback: true,
    },
    EngineInfo {
        key: "plen_bars",
        name: "Plenóptico barras",
        aliases: &["barras"],
        accent: [255, 215, 90],
        factory: include_str!("factory/plen_bars.toml"),
        keys: &["sensitivity", "freq_influence", "fx_glow", "fx_trail"],
        feedback: true,
    },
    EngineInfo {
        key: "lorenz",
        name: "Lorenz",
        aliases: &["atractor", "attractor", "mariposa"],
        accent: [80, 230, 200],
        factory: include_str!("factory/lorenz.toml"),
        keys: &[
            "fx_glow",
            "fx_trail",
            "line_width",
            "attractor_trails",
            "attractor_speed",
            "lorenz_rho",
            "attractor_scale",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "rossler",
        name: "Rössler",
        aliases: &["rossler"],
        accent: [255, 150, 90],
        factory: include_str!("factory/rossler.toml"),
        keys: &[
            "fx_glow",
            "fx_trail",
            "line_width",
            "attractor_trails",
            "attractor_speed",
            "rossler_c",
            "attractor_scale",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "aizawa",
        name: "Aizawa",
        aliases: &["toro"],
        accent: [190, 140, 255],
        factory: include_str!("factory/aizawa.toml"),
        keys: &[
            "fx_glow",
            "fx_trail",
            "line_width",
            "attractor_trails",
            "attractor_speed",
            "aizawa_d",
            "attractor_scale",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "thomas",
        name: "Thomas",
        aliases: &["thomas"],
        accent: [120, 220, 120],
        factory: include_str!("factory/thomas.toml"),
        keys: &[
            "fx_glow",
            "fx_trail",
            "line_width",
            "attractor_trails",
            "attractor_speed",
            "thomas_b",
            "attractor_scale",
        ],
        feedback: true,
    },
];

/// Rangos válidos de cada ajuste. Los usan [`VisualCfg::clamp`] y los
/// sliders del menú, así nunca discrepan.
pub mod range {
    use std::ops::RangeInclusive;

    type F = RangeInclusive<f32>;
    type U = RangeInclusive<u32>;

    // Comunes
    pub const SENSITIVITY: F = 0.0..=20.0;
    pub const UNIT: F = 0.0..=1.0;
    pub const GLOW: F = 0.0..=6.0;
    pub const EXPOSURE: F = 0.1..=3.0;
    pub const LINE_WIDTH: F = 0.2..=10.0;
    pub const TIME_SCALE: F = 0.0..=4.0;
    pub const SATURATION: F = 0.0..=2.0;
    pub const CONTRAST: F = 0.25..=2.0;
    pub const SCENE_SCALE: F = 0.25..=3.0;
    // Ventana
    pub const DOCK_WIDTH: F = 160.0..=4000.0;
    pub const DOCK_GAP: F = 0.0..=400.0;
    pub const OVERLAY_OPACITY: F = 0.15..=1.0;
    pub const OFFSET: F = -0.5..=0.5;
    pub const COLOR_CYCLE: F = 0.0..=4.0;
    pub const TRAIL: F = 0.5..=0.995;
    pub const GRID_ROWS: U = 1..=12;

    // Onda
    pub const LINE_COUNT: U = 1..=32;
    pub const VARIATION: F = 0.0..=10.0;
    pub const VARIATION_SPEED: F = 0.0..=5.0;
    pub const CAMERA_Z: F = 0.3..=10.0;
    pub const WAVE_WIDTH: F = 0.2..=4.0;

    // Anillo
    pub const RING_RADIUS: F = 0.05..=1.5;
    pub const RING_ROTATION: F = -1.0..=1.0;
    pub const RING_BANDS: U = 1..=16;
    pub const RING_INNER: F = 0.0..=0.95;
    pub const RING_AMPLITUDE: F = 0.0..=0.3;
    pub const RING_FLOW: F = 0.0..=3.0;
    pub const RING_STEPS: U = 24..=1024;

    // Alquimia
    pub const ALCHEMY_SPEED: F = 0.0..=4.0;
    pub const ALCHEMY_COMPLEXITY: U = 1..=12;
    pub const ALCHEMY_SIZE: F = 0.2..=3.0;
    pub const ALCHEMY_PARTICLES: U = 0..=60;
    pub const ALCHEMY_MODE_TIME: F = 3.0..=120.0;
    pub const ALCHEMY_MOTION: F = 0.0..=3.0;

    // Ambiente
    pub const AMBIENCE_SPEED: F = 0.0..=4.0;
    pub const AMBIENCE_SCALE: F = 0.2..=6.0;
    pub const AMBIENCE_BRIGHTNESS: F = 0.0..=3.0;
    pub const AMBIENCE_MORPH: F = 0.0..=3.0;
    pub const AMBIENCE_DENSITY: F = 0.0..=2.0;
    pub const AMBIENCE_WARP: F = 0.0..=3.0;

    // Scope
    pub const SCOPE_HEIGHT: F = 0.0..=1.0;
    pub const SCOPE_EXPAND: F = 0.97..=1.04;
    pub const SCOPE_BLUR: F = 0.0..=3.0;

    // Niagara
    pub const NIAGARA_SPEED: F = 0.0..=5.0;
    pub const NIAGARA_EMIT: F = 0.02..=0.5;
    pub const NIAGARA_SQUEEZE: F = 0.8..=0.995;
    pub const NIAGARA_STEPS: U = 2..=48;
    pub const NIAGARA_LINE: F = 0.5..=20.0;

    // Molino
    pub const WINDMILL_SPEED: F = -5.0..=5.0;
    pub const WINDMILL_WIDTH: F = 0.0..=0.5;
    pub const WINDMILL_JOIN: F = 0.0..=1.0;
    pub const WINDMILL_EDGE_GAP: F = 0.0..=0.1;
    pub const WINDMILL_EDGE_LINES: U = 1..=4;
    pub const WINDMILL_BLUR: F = 0.0..=5.0;
    pub const WINDMILL_AMPLITUDE: F = 0.0..=0.3;

    // X Marca
    pub const XMARKS_SPIN: F = -3.0..=3.0;
    pub const XMARKS_ZOOM: F = 0.0..=0.05;
    pub const XMARKS_AMPLITUDE: F = 0.0..=0.5;
    pub const XMARKS_SPARKLES: F = 0.0..=2.0;

    // Partículas (malla)
    pub const PARTICLES_GRID: U = 24..=128;
    pub const PARTICLES_TENSION: F = 0.0..=1.0;
    pub const PARTICLES_SHOCK: F = 0.0..=3.0;
    pub const PARTICLES_SIZE: F = 0.3..=4.0;
    pub const PARTICLES_LINKS: F = 0.0..=1.0;

    // Corona
    pub const CORONA_RAYS: U = 8..=128;
    pub const CORONA_SPEED: F = -2.0..=2.0;
    pub const CORONA_AMPLITUDE: F = 0.0..=0.5;
    pub const CORONA_FLARE: F = 0.0..=3.0;

    // Espigas
    pub const SPIKE_RAYS: U = 8..=128;
    pub const SPIKE_SPEED: F = -2.0..=2.0;
    pub const SPIKE_AMPLITUDE: F = 0.0..=0.6;

    // Esfera
    pub const SPHERE_RINGS: U = 6..=20;
    pub const SPHERE_SPEED: F = -2.0..=2.0;
    pub const SPHERE_BULGE: F = 0.0..=2.0;
    pub const SPHERE_DENSITY: F = 0.3..=2.5;
    /// Ancho de la meseta del bulto en el modo pulso (radios de zona).
    pub const SPHERE_TIP: F = 0.1..=1.2;

    // Gravedad
    /// Picos vivos a la vez: cada golpe nace uno y se apilan.
    pub const PULL_PEAKS: U = 1..=6;
    /// Cuánto se desliza la superficie hacia el pico (el jalón tangencial).
    pub const PULL_SLIDE: F = 0.0..=1.5;
    /// Radio de la esfera como fracción del lado menor de la ventana.
    pub const PULL_RADIUS: F = 0.15..=0.6;
    /// Textura de la esfera de Gravedad: 0 red de enlaces, 1 líquida.
    pub const PULL_TEXTURE: U = 0..=1;

    // Plenóptico

    // Atractor
    pub const ATTRACTOR_SPEED: F = 0.0..=4.0;
    pub const LORENZ_RHO: F = 20.0..=60.0;
    pub const ROSSLER_C: F = 3.0..=8.0;
    pub const AIZAWA_D: F = 2.5..=4.5;
    pub const THOMAS_B: F = 0.08..=0.30;
    pub const ATTRACTOR_SCALE: F = 0.3..=3.0;
    pub const ATTRACTOR_TRAILS: U = 1..=3;
}

/// De dónde salen los colores de un preset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorMode {
    /// La paleta propia del motor.
    #[default]
    Original,
    /// Degradado cíclico entre `color_a`, `color_b` y `color_c`.
    Custom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisualCfg {
    /// Motor del preset.
    pub preset: VisualPreset,
    /// Sensibilidad de Vizz: multiplica la amplitud visual y el eje Y.
    pub sensitivity: f32,
    /// Cuánto influye el espectro en la forma y el color (0..1).
    pub freq_influence: f32,
    /// Fuerza del bloom de la onda (UnrealBloom strength).
    pub glow: f32,
    /// Exposición final antes del recorte a blanco.
    pub exposure: f32,
    /// Motion smoothing de Vizz (0..1).
    pub smoothing: f32,
    /// Grosor de la línea en puntos lógicos (Vizz usa 1 px).
    pub line_width: f32,
    /// Cantidad de líneas de Vizz. En 2D quedan superpuestas.
    pub line_count: u32,
    /// Variación orgánica por línea (0 en Vizz #3).
    pub line_variation: f32,
    /// Velocidad de la variación orgánica.
    pub variation_speed: f32,
    /// Distancia de cámara del preset de Vizz. Menor = más zoom.
    pub camera_z: f32,
    /// Ancho de la onda en unidades de escena (Vizz: 1.5).
    pub wave_width: f32,

    /// Activar el post-proceso Grid Tile.
    pub grid_tile: bool,
    /// Filas autoradas de Grid Tile (Vizz adapta según la altura).
    pub grid_tile_rows: u32,
    /// Solapamiento entre celdas de Grid Tile.
    pub grid_tile_overlap: f32,
    /// Opacidad de las copias de Grid Tile.
    pub grid_tile_opacity: f32,

    /// Radio exterior del anillo como fracción de la mitad del lado menor.
    pub ring_radius: f32,
    /// Rotación del anillo (vueltas por segundo; negativo gira al revés).
    pub ring_rotation: f32,
    /// Cantidad de anillos, uno por rango de frecuencia (graves al centro).
    pub ring_bands: u32,
    /// Persistencia de la estela líquida del anillo.
    pub ring_trail: f32,
    /// Radio del anillo interior como fracción del exterior.
    pub ring_inner: f32,
    /// Amplitud de la onda sobre cada anillo (fracción del lado menor).
    pub ring_amplitude: f32,
    /// Fuerza del flujo líquido de la estela (zoom, remolino, ondas).
    pub ring_flow: f32,
    /// Puntos por anillo: más = curva más suave.
    pub ring_steps: u32,

    /// Persistencia de la imagen anterior en el feedback de Alquimia.
    pub alchemy_trail: f32,
    /// Velocidad del movimiento y del ciclo de modos de Alquimia.
    pub alchemy_speed: f32,
    /// Cantidad de curvas que dibuja Alquimia.
    pub alchemy_complexity: u32,
    /// Permite el modo caleidoscopio en el ciclo de Alquimia.
    pub alchemy_kaleido: bool,
    /// Fuerza del bloom propia de Alquimia (el feedback ya acumula luz).
    pub alchemy_glow: f32,
    /// Tamaño de las curvas.
    pub alchemy_size: f32,
    /// Partículas en órbita.
    pub alchemy_particles: u32,
    /// Estrella de rayos en cada golpe.
    pub alchemy_star: bool,
    /// Segundos promedio en cada modo del ciclo.
    pub alchemy_mode_time: f32,
    /// Fuerza del zoom y la rotación del feedback.
    pub alchemy_motion: f32,

    /// Velocidad del flujo de las nubes de Ambiente.
    pub ambience_speed: f32,
    /// Escala de las nubes: mayor = formas más pequeñas.
    pub ambience_scale: f32,
    /// Fuerza del bloom propia de Ambiente.
    pub ambience_glow: f32,
    /// Brillo de las nubes.
    pub ambience_brightness: f32,
    /// Cuánto cambia de forma el gas en cada golpe.
    pub ambience_morph: f32,
    /// Cuánto gas llena la pantalla: menos deja más huecos oscuros.
    pub ambience_density: f32,
    /// Turbulencia: cuánto se retuerce el gas.
    pub ambience_warp: f32,

    /// Persistencia de la estela de Scope, Niagara, Windmill, X Marca,
    /// Partículas y Corona.
    pub fx_trail: f32,
    /// Bloom de Anillo, Scope, Niagara, Windmill, X Marca, Partículas y
    /// Corona.
    pub fx_glow: f32,

    /// Alto de la onda de Scope (fracción del alto).
    pub scope_height: f32,
    /// Cuánto se abren las copias anteriores por cuadro (1 = nada).
    pub scope_expand: f32,
    /// Desenfoque de la estela de Scope.
    pub scope_blur: f32,
    /// Dibuja también la onda reflejada (arriba y abajo en espejo).
    pub scope_mirror: bool,

    /// Velocidad con la que sube Niagara.
    pub niagara_speed: f32,
    /// Distancia de las líneas nuevas al centro (fracción del ancho).
    pub niagara_emit: f32,
    /// Contracción hacia el centro por cuadro (menor = más rápido).
    pub niagara_squeeze: f32,
    /// Escalones de cada línea.
    pub niagara_steps: u32,
    /// Grosor de las líneas.
    pub niagara_line: f32,
    /// Emitir según el volumen en vez de solo en los golpes.
    pub niagara_continuous: bool,

    /// Velocidad de giro del aspa de Windmill (negativo gira al revés).
    pub windmill_speed: f32,
    /// Media anchura de la franja (fracción del alto): junta o separa las
    /// aspas que giran. En 0 quedan pegadas y no hay franja negra.
    pub windmill_width: f32,
    /// 0 = las ondas de los bordes van en espejo (se abren entre sí);
    /// 1 = siguen la misma onda y viajan juntas.
    pub windmill_join: f32,
    /// Separación entre las líneas de cada borde.
    pub windmill_edge_gap: f32,
    /// Líneas por borde.
    pub windmill_edge_lines: u32,
    /// Difusión de la nube.
    pub windmill_blur: f32,
    /// Amplitud de la onda en los bordes.
    pub windmill_amplitude: f32,

    /// Giro de la X (escala el 0.01 rad/cuadro del original; negativo, al revés).
    pub xmarks_spin: f32,
    /// Amplitud de la onda de los brazos (fracción del alto; el original usa ¼).
    pub xmarks_amplitude: f32,
    /// Zoom del líquido por cuadro: el empujón del warp del original
    /// (w*0.01 px en la mitad de la diagonal).
    pub xmarks_zoom: f32,
    /// Densidad de sparkles en cada golpe (0 los apaga; 1 = el original).
    pub xmarks_sparkles: f32,

    /// Grosor de las aristas de la malla.
    pub particles_size: f32,
    /// Puntos de la malla en el lado corto de la pantalla.
    pub particles_grid: u32,
    /// Tensión: qué tan fuerte regresa cada nodo a su reposo.
    pub particles_tension: f32,
    /// Fuerza de la onda de choque que recorre la malla en cada golpe.
    pub particles_shock: f32,
    /// Líneas entre nodos vecinos (0 = solo puntos).
    pub particles_links: f32,

    /// Rayos de la corona.
    pub corona_rays: u32,
    /// Giro de la corona (negativo gira al revés).
    pub corona_speed: f32,
    /// Qué tanto se estiran los rayos con el espectro.
    pub corona_amplitude: f32,
    /// Fogonazo: empujón de luz y estela en cada golpe (0 lo apaga).
    pub corona_flare: f32,

    /// Rayos de las espigas.
    pub spike_rays: u32,
    /// Giro de las espigas (negativo gira al revés); los graves las aceleran.
    pub spike_speed: f32,
    /// Qué tanto se estiran con el espectro.
    pub spike_amplitude: f32,

    /// Zonas (celdas Voronoi) de la esfera; cada una representa una banda
    /// y sus vecinos se mezclan con peso suave.
    pub sphere_rings: u32,
    /// Velocidad del giro de la esfera (negativo, al revés).
    pub sphere_speed: f32,
    /// Cuánto se hincha con los graves.
    pub sphere_bulge: f32,
    /// Densidad de puntos de la esfera (multiplicador sobre la malla base).
    pub sphere_density: f32,
    /// Ancho de la meseta del bulto en el modo pulso (radios de zona).
    pub sphere_tip: f32,
    /// Contador del botón "barajear": cada cambio rearma zonas y bandas.
    pub sphere_shuffle: u32,

    /// Picos vivos a la vez en Gravedad: cada golpe nace uno y se apilan.
    pub pull_peaks: u32,
    /// Cuánto se desliza la superficie hacia el pico (el jalón tangencial).
    pub pull_slide: f32,
    /// Radio de la esfera de Gravedad como fracción del lado menor.
    pub pull_radius: f32,
    /// Textura de la esfera de Gravedad: 0 red de enlaces, 1 membrana líquida.
    pub pull_texture: u32,

    /// Velocidad del atractor (pasos por frame).
    pub attractor_speed: f32,
    /// Caos de cada sistema: el parámetro crítico (rho de Lorenz, c de
    /// Rössler, d de Aizawa, b de Thomas). Los graves lo empujan.
    pub lorenz_rho: f32,
    pub rossler_c: f32,
    pub aizawa_d: f32,
    pub thomas_b: f32,
    /// Tamaño del atractor en pantalla.
    pub attractor_scale: f32,
    /// Trayectorias que se tejen en el atractor.
    pub attractor_trails: u32,

    // --- Reactividad ---
    /// Suavizado temporal del espectro (smoothingTimeConstant de Web Audio).
    pub spectrum_smoothing: f32,
    /// 0 = insensible, 1 = muy sensible.
    pub beat_sensitivity: f32,

    // --- Tiempo ---
    /// Multiplicador del reloj de la escena: 0 congela, 2 va al doble.
    pub time_scale: f32,

    // --- Bloom ---
    /// Umbral de luminancia a partir del cual brilla (UnrealBloom threshold).
    pub bloom_threshold: f32,
    /// Radio del bloom (UnrealBloom radius).
    pub bloom_radius: f32,

    // --- Colores del motor ---
    pub color_mode: ColorMode,
    pub color_a: [u8; 3],
    pub color_b: [u8; 3],
    pub color_c: [u8; 3],
    /// Velocidad con la que el color recorre la paleta.
    pub color_cycle: f32,

    // --- Encuadre (post-proceso) ---
    /// Tamaño de la escena: 2 = el doble, 0.5 = la mitad.
    pub scene_scale: f32,
    /// Desplazamiento horizontal (fracción del ancho).
    pub offset_x: f32,
    /// Desplazamiento vertical (fracción del alto).
    pub offset_y: f32,

    // --- Color (post-proceso) ---
    /// Rotación del tono, en vueltas (0..1).
    pub hue_shift: f32,
    /// Saturación: 0 = gris, 1 = original, 2 = el doble.
    pub saturation: f32,
    /// Contraste alrededor del gris medio.
    pub contrast: f32,
    /// Color que tiñe la imagen.
    pub tint: [u8; 3],
    /// Cuánto tiñe `tint` (0 = nada, 1 = todo).
    pub tint_amount: f32,
    /// Color del fondo donde no hay luz.
    pub background: [u8; 3],
    /// Oscurecimiento de los bordes.
    pub vignette: f32,
    /// Espejo horizontal: la mitad izquierda se refleja a la derecha.
    pub mirror_x: bool,
    /// Espejo vertical: la mitad de arriba se refleja abajo.
    pub mirror_y: bool,
}

impl Default for VisualCfg {
    fn default() -> Self {
        Self {
            preset: VisualPreset::WavyForm3,
            sensitivity: 1.5,
            freq_influence: 1.0,
            glow: 2.0,
            exposure: 1.0,
            smoothing: 0.95,
            line_width: 1.0,
            line_count: 2,
            line_variation: 0.0,
            variation_speed: 0.15,
            camera_z: 1.564_709,
            wave_width: 1.5,
            grid_tile: true,
            grid_tile_rows: 3,
            grid_tile_overlap: 0.34,
            grid_tile_opacity: 0.10,
            ring_radius: 0.32,
            ring_rotation: 0.02,
            ring_bands: 5,
            ring_trail: 0.88,
            ring_inner: 0.28,
            ring_amplitude: 0.05,
            ring_flow: 1.0,
            ring_steps: 256,
            alchemy_trail: 0.95,
            alchemy_speed: 1.0,
            alchemy_complexity: 3,
            alchemy_kaleido: true,
            alchemy_glow: 0.6,
            alchemy_size: 1.0,
            alchemy_particles: 9,
            alchemy_star: true,
            alchemy_mode_time: 12.0,
            alchemy_motion: 1.0,
            ambience_speed: 0.6,
            ambience_scale: 1.4,
            ambience_glow: 0.8,
            ambience_brightness: 1.0,
            ambience_morph: 1.0,
            ambience_density: 1.0,
            ambience_warp: 1.0,
            fx_trail: 0.93,
            fx_glow: 0.9,
            scope_height: 0.32,
            scope_expand: 1.006,
            scope_blur: 0.8,
            scope_mirror: false,
            niagara_speed: 1.0,
            niagara_emit: 0.406,
            niagara_squeeze: 0.93,
            niagara_steps: 9,
            niagara_line: 5.0,
            niagara_continuous: false,
            windmill_speed: 1.0,
            windmill_width: 0.095,
            windmill_join: 0.0,
            windmill_edge_gap: 0.012,
            windmill_edge_lines: 2,
            windmill_blur: 2.2,
            windmill_amplitude: 0.05,
            xmarks_spin: 1.0,
            xmarks_amplitude: 0.25,
            xmarks_zoom: 0.01,
            xmarks_sparkles: 1.0,
            particles_size: 1.0,
            particles_grid: 80,
            particles_tension: 0.5,
            particles_shock: 1.0,
            particles_links: 0.0,
            corona_rays: 48,
            corona_speed: 0.1,
            corona_amplitude: 0.2,
            corona_flare: 1.0,
            spike_rays: 64,
            spike_speed: 0.3,
            spike_amplitude: 0.3,
            sphere_rings: 12,
            sphere_speed: 0.3,
            sphere_bulge: 0.5,
            sphere_density: 1.2,
            sphere_tip: 0.4,
            sphere_shuffle: 0,
            pull_peaks: 3,
            pull_slide: 0.6,
            pull_radius: 0.3,
            pull_texture: 0,
            attractor_speed: 1.0,
            lorenz_rho: 28.0,
            rossler_c: 4.14,
            aizawa_d: 3.5,
            thomas_b: 0.208,
            attractor_scale: 1.0,
            attractor_trails: 1,
            spectrum_smoothing: 0.8,
            beat_sensitivity: 0.5,
            time_scale: 1.0,
            bloom_threshold: 0.2,
            bloom_radius: 0.3,
            color_mode: ColorMode::Original,
            color_a: [5, 158, 245],
            color_b: [107, 255, 77],
            color_c: [255, 66, 117],
            color_cycle: 1.0,
            scene_scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            hue_shift: 0.0,
            saturation: 1.0,
            contrast: 1.0,
            tint: [255, 255, 255],
            tint_amount: 0.0,
            background: [0, 0, 0],
            vignette: 0.0,
            mirror_x: false,
            mirror_y: false,
        }
    }
}

/// `clampf(&mut s.campo, range::RANGO, d.campo)` por cada campo.
macro_rules! clamp_f {
    ($s:ident, $d:ident, $($field:ident: $range:ident),* $(,)?) => {
        $(clampf(&mut $s.$field, range::$range, $d.$field);)*
    };
}

/// `clampu(&mut s.campo, range::RANGO)` por cada campo.
macro_rules! clamp_u {
    ($s:ident, $($field:ident: $range:ident),* $(,)?) => {
        $(clampu(&mut $s.$field, range::$range);)*
    };
}

/// `v` dentro de `range`; un NaN cae en `fallback`.
pub(crate) fn clampf(v: &mut f32, range: std::ops::RangeInclusive<f32>, fallback: f32) {
    *v = if v.is_finite() { v.clamp(*range.start(), *range.end()) } else { fallback };
}

fn clampu(v: &mut u32, range: std::ops::RangeInclusive<u32>) {
    *v = (*v).clamp(*range.start(), *range.end());
}

/// Ajustes que usan todos los motores (post-proceso, audio, colores).
pub const COMMON_KEYS: &[&str] = &[
    "preset",
    "exposure",
    "smoothing",
    "spectrum_smoothing",
    "beat_sensitivity",
    "time_scale",
    "bloom_threshold",
    "bloom_radius",
    "color_mode",
    "color_a",
    "color_b",
    "color_c",
    "color_cycle",
    "scene_scale",
    "offset_x",
    "offset_y",
    "hue_shift",
    "saturation",
    "contrast",
    "tint",
    "tint_amount",
    "background",
    "vignette",
    "mirror_x",
    "mirror_y",
    "grid_tile",
    "grid_tile_rows",
    "grid_tile_overlap",
    "grid_tile_opacity",
];

/// Pestaña Luz.
pub const LIGHT_KEYS: &[&str] = &[
    "exposure",
    "glow",
    "alchemy_glow",
    "ambience_glow",
    "fx_glow",
    "bloom_threshold",
    "bloom_radius",
    "contrast",
    "vignette",
];

/// Pestaña Color.
pub const COLOR_KEYS: &[&str] = &[
    "color_mode",
    "color_a",
    "color_b",
    "color_c",
    "color_cycle",
    "scene_scale",
    "offset_x",
    "offset_y",
    "hue_shift",
    "saturation",
    "tint",
    "tint_amount",
    "background",
    "mirror_x",
    "mirror_y",
    "time_scale",
];

/// Pestaña Mosaico.
pub const GRID_KEYS: &[&str] =
    &["grid_tile", "grid_tile_rows", "grid_tile_overlap", "grid_tile_opacity"];

/// Reacción al audio (pestaña Audio).
pub const AUDIO_KEYS: &[&str] =
    &["smoothing", "spectrum_smoothing", "beat_sensitivity", "freq_influence"];

impl VisualCfg {
    /// Valores de fábrica de un motor ([`EngineInfo::factory`]). Lo que el
    /// motor no usa queda como en [`VisualCfg::default`].
    pub fn defaults_for(engine: VisualPreset) -> Self {
        // El menú los pide en cada cuadro: se leen una sola vez.
        static FACTORY: LazyLock<Vec<VisualCfg>> = LazyLock::new(|| {
            let read = |engine: &EngineInfo| toml::from_str(engine.factory);
            ENGINES.iter().map(|e| read(e).expect("lo verifica un test")).collect()
        });
        FACTORY[engine as usize].clone()
    }

    /// Brillo (bloom) que muestra la pestaña Luz: cada familia de motores
    /// tiene el suyo porque el feedback y los campos de color acumulan luz.
    pub fn glow_mut(&mut self) -> &mut f32 {
        match self.preset {
            VisualPreset::WavyForm3 => &mut self.glow,
            VisualPreset::Alchemy => &mut self.alchemy_glow,
            VisualPreset::Ambience => &mut self.ambience_glow,
            _ => &mut self.fx_glow,
        }
    }

    /// Bloom efectivo del render. Los originales de Niagara y Windmill no
    /// tienen bloom: apenas un toque.
    pub fn bloom(&self) -> f32 {
        let glow = match self.preset {
            VisualPreset::WavyForm3 => self.glow,
            VisualPreset::Alchemy => self.alchemy_glow,
            VisualPreset::Ambience => self.ambience_glow,
            VisualPreset::Niagara | VisualPreset::Windmill => self.fx_glow * 0.25,
            _ => self.fx_glow,
        };
        glow.max(0.0)
    }

    /// Vuelve a fábrica solo los ajustes `keys` (por nombre de campo).
    pub fn reset_keys(&mut self, keys: &[&str]) {
        let defaults = Self::defaults_for(self.preset);
        self.copy_keys(&defaults, keys);
    }

    /// Copia de `from` solo los ajustes `keys` (por nombre de campo).
    pub fn copy_keys(&mut self, from: &Self, keys: &[&str]) {
        let (Ok(toml::Value::Table(mut current)), Ok(toml::Value::Table(fresh))) =
            (toml::Value::try_from(&*self), toml::Value::try_from(from))
        else {
            return;
        };
        for key in keys {
            if let Some(value) = fresh.get(*key) {
                current.insert((*key).to_string(), value.clone());
            }
        }
        if let Ok(updated) = toml::Value::Table(current).try_into::<Self>() {
            *self = updated;
        }
    }

    /// Los ajustes `keys` valen lo mismo en `self` y en `other`.
    pub fn same_keys(&self, other: &Self, keys: &[&str]) -> bool {
        let (Ok(toml::Value::Table(a)), Ok(toml::Value::Table(b))) =
            (toml::Value::try_from(self), toml::Value::try_from(other))
        else {
            return false;
        };
        keys.iter().all(|k| a.get(*k) == b.get(*k))
    }

    /// Lleva cada valor a su rango válido. Se aplica a todo lo que se lee de
    /// disco, así un archivo importado nunca rompe el render.
    pub fn clamp(&mut self) {
        let d = Self::default();
        clamp_f!(self, d,
            sensitivity: SENSITIVITY, freq_influence: UNIT, glow: GLOW, exposure: EXPOSURE,
            smoothing: UNIT, line_width: LINE_WIDTH, line_variation: VARIATION,
            variation_speed: VARIATION_SPEED, camera_z: CAMERA_Z, wave_width: WAVE_WIDTH,
            grid_tile_overlap: UNIT, grid_tile_opacity: UNIT, ring_radius: RING_RADIUS,
            ring_rotation: RING_ROTATION, ring_trail: TRAIL, ring_inner: RING_INNER,
            ring_amplitude: RING_AMPLITUDE, ring_flow: RING_FLOW, alchemy_trail: TRAIL,
            alchemy_speed: ALCHEMY_SPEED, alchemy_glow: GLOW, alchemy_size: ALCHEMY_SIZE,
            alchemy_mode_time: ALCHEMY_MODE_TIME, alchemy_motion: ALCHEMY_MOTION,
            ambience_speed: AMBIENCE_SPEED, ambience_scale: AMBIENCE_SCALE, ambience_glow: GLOW,
            ambience_brightness: AMBIENCE_BRIGHTNESS, ambience_morph: AMBIENCE_MORPH,
            fx_trail: TRAIL, fx_glow: GLOW, scope_height: SCOPE_HEIGHT, scope_expand: SCOPE_EXPAND,
            scope_blur: SCOPE_BLUR, niagara_speed: NIAGARA_SPEED, niagara_emit: NIAGARA_EMIT,
            niagara_squeeze: NIAGARA_SQUEEZE, niagara_line: NIAGARA_LINE,
            windmill_speed: WINDMILL_SPEED, windmill_width: WINDMILL_WIDTH,
            windmill_edge_gap: WINDMILL_EDGE_GAP, windmill_blur: WINDMILL_BLUR,
            windmill_amplitude: WINDMILL_AMPLITUDE, windmill_join: WINDMILL_JOIN,
            xmarks_spin: XMARKS_SPIN, xmarks_zoom: XMARKS_ZOOM, xmarks_amplitude: XMARKS_AMPLITUDE,
            xmarks_sparkles: XMARKS_SPARKLES, particles_tension: PARTICLES_TENSION,
            particles_shock: PARTICLES_SHOCK, particles_links: PARTICLES_LINKS,
            corona_speed: CORONA_SPEED, corona_amplitude: CORONA_AMPLITUDE,
            corona_flare: CORONA_FLARE, spike_speed: SPIKE_SPEED, spike_amplitude: SPIKE_AMPLITUDE,
            sphere_speed: SPHERE_SPEED, sphere_bulge: SPHERE_BULGE, sphere_density: SPHERE_DENSITY,
            sphere_tip: SPHERE_TIP, pull_slide: PULL_SLIDE, pull_radius: PULL_RADIUS,
            attractor_speed: ATTRACTOR_SPEED, lorenz_rho: LORENZ_RHO, rossler_c: ROSSLER_C, aizawa_d: AIZAWA_D, thomas_b: THOMAS_B,
            attractor_scale: ATTRACTOR_SCALE, particles_size: PARTICLES_SIZE,
            ambience_density: AMBIENCE_DENSITY, ambience_warp: AMBIENCE_WARP,
            spectrum_smoothing: UNIT, beat_sensitivity: UNIT, time_scale: TIME_SCALE,
            bloom_threshold: UNIT, bloom_radius: UNIT, color_cycle: COLOR_CYCLE,
            scene_scale: SCENE_SCALE, offset_x: OFFSET, offset_y: OFFSET, saturation: SATURATION,
            contrast: CONTRAST, tint_amount: UNIT, vignette: UNIT,
        );
        clamp_u!(self,
            line_count: LINE_COUNT, grid_tile_rows: GRID_ROWS, ring_bands: RING_BANDS,
            ring_steps: RING_STEPS, alchemy_complexity: ALCHEMY_COMPLEXITY,
            alchemy_particles: ALCHEMY_PARTICLES, niagara_steps: NIAGARA_STEPS,
            windmill_edge_lines: WINDMILL_EDGE_LINES, particles_grid: PARTICLES_GRID,
            corona_rays: CORONA_RAYS, spike_rays: SPIKE_RAYS, sphere_rings: SPHERE_RINGS,
            pull_peaks: PULL_PEAKS, pull_texture: PULL_TEXTURE,
            attractor_trails: ATTRACTOR_TRAILS,
        );
        // El tono da la vuelta en vez de topar.
        self.hue_shift =
            if self.hue_shift.is_finite() { self.hue_shift.rem_euclid(1.0) } else { 0.0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engines_follow_enum_order() {
        for (i, engine) in VisualPreset::all().into_iter().enumerate() {
            assert_eq!(engine as usize, i);
            let value = toml::Value::try_from(engine).unwrap();
            assert_eq!(value.as_str(), Some(engine.key()), "{engine:?}");
            assert_eq!(VisualPreset::from_alias(engine.key()), Some(engine));
        }
    }

    #[test]
    fn factory_values_are_valid() {
        for engine in VisualPreset::all() {
            let key = engine.key();
            let table: toml::Table = toml::from_str(engine.info().factory).unwrap();
            for field in table.keys() {
                assert!(engine.uses(field), "{key} no usa `{field}`");
            }
            for field in COMMON_KEYS.iter().chain(engine.keys()) {
                assert!(table.contains_key(*field), "a {key} le falta `{field}`");
            }
            let factory = VisualCfg::defaults_for(engine);
            assert_eq!(factory.preset, engine);
            let mut clamped = factory.clone();
            clamped.clamp();
            assert_eq!(clamped, factory, "{key} tiene valores fuera de rango");
        }
    }
}
