//! Ajustes visuales de una escena ([`VisualCfg`]) y sus motores
//! ([`VisualPreset`]). Es lo que comparten el editor (Veeet) y quien solo
//! pinta escenas (Rust'n'Roll).

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::picture::ImageData;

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
    /// Rayos desde el centro que laten con las bandas del espectro. Dos formas
    /// (`corona_shape`): sol, con fogonazo en cada golpe, y espigas, que giran
    /// con los graves (estilo Spikes/Bass Spin de WMP). Las escenas guardadas
    /// como `spikes` cargan como esta.
    #[serde(alias = "spikes")]
    Corona,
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
    /// Vuelo por un túnel de anillos que ondulan con el espectro.
    Tunnel,
    /// Valle de alambre con montañas de espectro y un sol a rayas.
    Terrain,
    /// Cohetes que estallan en cada golpe.
    Fireworks,
    /// Galaxia espiral: graves en el núcleo, agudos en la orilla.
    Galaxy,
    /// Arena que dibuja figuras de Chladni según la nota que domina.
    Cymatics,
    /// Gotas líquidas que se funden y separan, una por banda.
    Metaballs,
    /// Cortinas de aurora boreal sobre un cielo con estrellas.
    Aurora,
    /// Conjunto de Julia que se transforma sin parar.
    Fractal,
    /// Tinta que fluye arrastrada por remolinos; cada golpe suelta una gota.
    Ink,
    /// Hilos de luz que siguen corrientes dobladas por las notas.
    Silk,
    /// Nube de puntos que arma una figura en 3D distinta en cada golpe.
    Shapes,
    /// Bandada que vuela junta; el golpe la espanta.
    Flock,
    /// Las bandas como barras, puntos, línea o relleno, en recta o en círculo.
    Spectrum,
    /// Curva de engranes o péndulos que se dibuja en vivo; el golpe la cambia.
    Spirograph,
    /// Relámpagos ramificados en cada golpe.
    Bolts,
    /// Laberinto de tubos en 3D, como el protector de pantalla de Windows.
    Pipes,
    /// El logo de Stay True late y manda ondas con la silueta de su cuña.
    #[serde(rename = "staytrue")]
    StayTrue,
    /// Una foto o un logo hechos de puntos de luz.
    Image,
    /// Una llama por banda; el golpe suelta chispas.
    Flames,
    /// Ecualizador de segmentos verde, ámbar y rojo.
    Leds,
    /// Panal de columnas hexagonales en 3D; el golpe manda una ola.
    Honeycomb,
    /// Plenóptico: la onda enrollada en espiral, con humo que entra al centro.
    PlenSpiral,
    /// Plenóptico: la onda en pétalos que abren con los graves.
    PlenFlower,
    /// Plenóptico: chorros de onda que suben y caen a los lados.
    PlenFountain,
    /// Malla: esfera de gelatina; el golpe manda una ola por sus líneas.
    MeshBubble,
    /// Malla: coraza de paneles que el golpe avienta alrededor de un corazón.
    MeshPulse,
    /// Malla: red tensa que se estira en 3D con golpes y notas.
    MeshSheet,
    /// Malla: una superficie que cambia de figura en el golpe.
    MeshShapes,
}

impl VisualPreset {
    /// Todos los motores, en el orden de la galería: grupo por grupo
    /// ([`SceneGroup`]). No es el orden del enum.
    pub fn all() -> [Self; 48] {
        [
            Self::WavyForm3,
            Self::WaveRing,
            Self::Scope,
            Self::Spirograph,
            Self::Spectrum,
            Self::Leds,
            Self::Flames,
            Self::Honeycomb,
            Self::PlenBars,
            Self::Alchemy,
            Self::Niagara,
            Self::Windmill,
            Self::XMarks,
            Self::Pipes,
            Self::Ambience,
            Self::Metaballs,
            Self::Ink,
            Self::Silk,
            Self::SphereBubble,
            Self::SpherePulse,
            Self::Gravity,
            Self::PlenCircles,
            Self::PlenLines,
            Self::PlenSpiral,
            Self::PlenFlower,
            Self::PlenFountain,
            Self::Lorenz,
            Self::Rossler,
            Self::Aizawa,
            Self::Thomas,
            Self::Particles,
            Self::Cymatics,
            Self::Shapes,
            Self::Flock,
            Self::Image,
            Self::MeshBubble,
            Self::MeshPulse,
            Self::MeshSheet,
            Self::MeshShapes,
            Self::Corona,
            Self::Fireworks,
            Self::Galaxy,
            Self::Aurora,
            Self::Bolts,
            Self::Tunnel,
            Self::Terrain,
            Self::Fractal,
            Self::StayTrue,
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

    /// Grupo del menú donde va.
    pub fn group(self) -> SceneGroup {
        self.info().group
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

/// Grupos de las escenas en los menús de Veeet y de Rust'n'Roll. El grupo sale
/// del motor y no se guarda en el archivo: una escena exportada cae en el mismo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneGroup {
    Waves,
    Bars,
    Classics,
    Liquids,
    Spheres,
    Plenoptic,
    Attractors,
    Particles,
    Meshes,
    Sky,
    Journeys,
}

impl SceneGroup {
    /// Todos, en el orden de los menús.
    pub fn all() -> [Self; 11] {
        [
            Self::Waves,
            Self::Bars,
            Self::Classics,
            Self::Liquids,
            Self::Spheres,
            Self::Plenoptic,
            Self::Attractors,
            Self::Particles,
            Self::Meshes,
            Self::Sky,
            Self::Journeys,
        ]
    }

    /// Nombre visible.
    pub fn name(self) -> &'static str {
        match self {
            Self::Waves => "Ondas",
            Self::Bars => "Barras",
            Self::Classics => "Clásicos",
            Self::Liquids => "Líquidos",
            Self::Spheres => "Esferas",
            Self::Plenoptic => "Plenóptico",
            Self::Attractors => "Atractores",
            Self::Particles => "Partículas",
            Self::Meshes => "Mallas",
            Self::Sky => "Cielo",
            Self::Journeys => "Viajes",
        }
    }

    /// Sus motores, en el orden de la galería.
    pub fn engines(self) -> impl Iterator<Item = VisualPreset> {
        VisualPreset::all().into_iter().filter(move |engine| engine.group() == self)
    }
}

/// Lo que distingue a cada motor, en un solo lugar.
pub struct EngineInfo {
    pub key: &'static str,
    pub name: &'static str,
    /// Grupo del menú donde va.
    pub group: SceneGroup,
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
pub const ENGINES: [EngineInfo; 48] = [
    EngineInfo {
        key: "wavy_form3",
        name: "Cuerda",
        group: SceneGroup::Waves,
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
        group: SceneGroup::Waves,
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
        group: SceneGroup::Classics,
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
        group: SceneGroup::Liquids,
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
            "ambience_ink",
        ],
        feedback: false,
    },
    EngineInfo {
        key: "scope",
        name: "Trazo",
        group: SceneGroup::Waves,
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
        group: SceneGroup::Classics,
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
        group: SceneGroup::Classics,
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
            "windmill_ink",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "xmarks",
        name: "X Marca",
        group: SceneGroup::Classics,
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
        name: "Membrana",
        group: SceneGroup::Particles,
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
            "particles_tilt",
            "sensitivity",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "corona",
        name: "Corona",
        group: SceneGroup::Sky,
        aliases: &["sol", "sun", "spikes", "espinas", "espigas"],
        accent: [255, 170, 60],
        factory: include_str!("factory/corona.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "line_width",
            "corona_shape",
            "corona_rays",
            "corona_speed",
            "corona_amplitude",
            "corona_flare",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "sphere_bubble",
        name: "Burbuja",
        group: SceneGroup::Spheres,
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
        name: "Pulso",
        group: SceneGroup::Spheres,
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
        group: SceneGroup::Spheres,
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
        name: "Círculos",
        group: SceneGroup::Plenoptic,
        aliases: &["plenoptico", "plenóptico"],
        accent: [120, 190, 255],
        factory: include_str!("factory/plen_circles.toml"),
        keys: &["sensitivity", "freq_influence", "fx_glow", "fx_trail", "line_width"],
        feedback: true,
    },
    EngineInfo {
        key: "plen_lines",
        name: "Líneas",
        group: SceneGroup::Plenoptic,
        aliases: &["lineas"],
        accent: [255, 170, 90],
        factory: include_str!("factory/plen_lines.toml"),
        keys: &["sensitivity", "freq_influence", "fx_glow", "fx_trail", "line_width"],
        feedback: true,
    },
    EngineInfo {
        key: "plen_bars",
        name: "Plenóptico",
        group: SceneGroup::Bars,
        aliases: &["barras"],
        accent: [255, 215, 90],
        factory: include_str!("factory/plen_bars.toml"),
        keys: &["sensitivity", "freq_influence", "fx_glow", "fx_trail"],
        feedback: true,
    },
    EngineInfo {
        key: "lorenz",
        name: "Lorenz",
        group: SceneGroup::Attractors,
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
        group: SceneGroup::Attractors,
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
        group: SceneGroup::Attractors,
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
        group: SceneGroup::Attractors,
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
    EngineInfo {
        key: "tunnel",
        name: "Túnel",
        group: SceneGroup::Journeys,
        aliases: &["tunel", "túnel"],
        accent: [80, 200, 255],
        factory: include_str!("factory/tunnel.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "line_width",
            "tunnel_speed",
            "tunnel_sides",
            "tunnel_curve",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "terrain",
        name: "Terreno",
        group: SceneGroup::Journeys,
        aliases: &["terreno"],
        accent: [255, 90, 200],
        factory: include_str!("factory/terrain.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "line_width",
            "terrain_speed",
            "terrain_height",
            "terrain_sun",
        ],
        feedback: false,
    },
    EngineInfo {
        key: "fireworks",
        name: "Fuegos artificiales",
        group: SceneGroup::Sky,
        aliases: &["fuegos"],
        accent: [255, 160, 80],
        factory: include_str!("factory/fireworks.toml"),
        keys: &[
            "fx_glow",
            "fx_trail",
            "particles_size",
            "fireworks_sparks",
            "fireworks_size",
            "fireworks_gravity",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "galaxy",
        name: "Galaxia",
        group: SceneGroup::Sky,
        aliases: &["galaxia"],
        accent: [150, 170, 255],
        factory: include_str!("factory/galaxy.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "particles_size",
            "galaxy_stars",
            "galaxy_arms",
            "galaxy_twist",
            "galaxy_speed",
            "galaxy_tilt",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "cymatics",
        name: "Cimática",
        group: SceneGroup::Particles,
        aliases: &["cimatica", "cimática", "chladni"],
        accent: [240, 200, 110],
        factory: include_str!("factory/cymatics.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "particles_size",
            "cymatics_mode",
            "cymatics_grains",
            "cymatics_detail",
            "cymatics_shake",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "metaballs",
        name: "Metaballs",
        group: SceneGroup::Liquids,
        aliases: &["gotas"],
        accent: [255, 110, 150],
        factory: include_str!("factory/metaballs.toml"),
        keys: &["sensitivity", "fx_glow", "metaballs_count", "metaballs_size", "metaballs_speed"],
        feedback: false,
    },
    EngineInfo {
        key: "aurora",
        name: "Aurora",
        group: SceneGroup::Sky,
        aliases: &["boreal"],
        accent: [90, 240, 160],
        factory: include_str!("factory/aurora.toml"),
        keys: &["sensitivity", "fx_glow", "aurora_speed", "aurora_height", "aurora_curtains"],
        feedback: false,
    },
    EngineInfo {
        key: "fractal",
        name: "Fractal",
        group: SceneGroup::Journeys,
        aliases: &["julia"],
        accent: [190, 110, 255],
        factory: include_str!("factory/fractal.toml"),
        keys: &["sensitivity", "fx_glow", "fractal_speed", "fractal_zoom", "fractal_detail"],
        feedback: false,
    },
    EngineInfo {
        key: "ink",
        name: "Tinta",
        group: SceneGroup::Liquids,
        aliases: &["tinta"],
        accent: [70, 180, 230],
        factory: include_str!("factory/ink.toml"),
        keys: &["sensitivity", "fx_glow", "fx_trail", "ink_flow", "ink_swirl", "ink_jets"],
        feedback: true,
    },
    EngineInfo {
        key: "silk",
        name: "Seda",
        group: SceneGroup::Liquids,
        aliases: &["seda"],
        accent: [255, 130, 190],
        factory: include_str!("factory/silk.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "particles_size",
            "silk_threads",
            "silk_speed",
            "silk_curl",
            "silk_burst",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "shapes",
        name: "Formas",
        group: SceneGroup::Particles,
        aliases: &["formas"],
        accent: [120, 220, 255],
        factory: include_str!("factory/shapes.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "particles_size",
            "shapes_points",
            "shapes_spin",
            "shapes_hold",
            "shapes_scatter",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "flock",
        name: "Parvada",
        group: SceneGroup::Particles,
        aliases: &["parvada", "bandada"],
        accent: [130, 170, 255],
        factory: include_str!("factory/flock.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "particles_size",
            "flock_birds",
            "flock_speed",
            "flock_cohesion",
            "flock_scare",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "spectrum",
        name: "Espectro",
        group: SceneGroup::Bars,
        aliases: &["espectro"],
        accent: [120, 235, 150],
        factory: include_str!("factory/spectrum.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "line_width",
            "spectrum_shape",
            "spectrum_layout",
            "spectrum_bars",
            "spectrum_height",
            "spectrum_gap",
            "spectrum_mirror",
            "spectrum_peaks",
            "spectrum_spin",
        ],
        feedback: false,
    },
    EngineInfo {
        key: "spirograph",
        name: "Espirógrafo",
        group: SceneGroup::Waves,
        aliases: &["espirografo", "espirógrafo"],
        accent: [255, 150, 215],
        factory: include_str!("factory/spirograph.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "line_width",
            "spirograph_figure",
            "spirograph_ratio",
            "spirograph_petals",
            "spirograph_offset",
            "spirograph_speed",
            "spirograph_change",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "bolts",
        name: "Rayos",
        group: SceneGroup::Sky,
        aliases: &["rayos"],
        accent: [150, 150, 255],
        factory: include_str!("factory/bolts.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "line_width",
            "bolts_origin",
            "bolts_branches",
            "bolts_jag",
            "bolts_life",
            "bolts_sparks",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "pipes",
        name: "Tuberías",
        group: SceneGroup::Classics,
        aliases: &["tuberias", "tuberías"],
        accent: [90, 200, 120],
        factory: include_str!("factory/pipes.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "pipes_count",
            "pipes_speed",
            "pipes_size",
            "pipes_joints",
            "pipes_fill",
            "pipes_spin",
        ],
        feedback: false,
    },
    EngineInfo {
        key: "staytrue",
        name: "Stay True",
        group: SceneGroup::Journeys,
        aliases: &["stay_true", "stay true", "cuña"],
        accent: [16, 185, 129],
        factory: include_str!("factory/staytrue.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "line_width",
            "staytrue_style",
            "staytrue_size",
            "staytrue_flap",
            "staytrue_waves",
            "staytrue_speed",
        ],
        feedback: false,
    },
    EngineInfo {
        key: "image",
        name: "Imagen",
        group: SceneGroup::Particles,
        aliases: &["imagen", "foto", "logo"],
        accent: [255, 200, 110],
        factory: include_str!("factory/image.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "particles_size",
            "image",
            "image_points",
            "image_size",
            "image_scatter",
            "image_effect",
            "image_colors",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "flames",
        name: "Fuego",
        group: SceneGroup::Bars,
        aliases: &["fuego", "llamas"],
        accent: [255, 120, 40],
        factory: include_str!("factory/flames.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "fx_trail",
            "spectrum_bars",
            "spectrum_height",
            "flames_rise",
            "flames_sway",
            "flames_sparks",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "leds",
        name: "Ecualizador LED",
        group: SceneGroup::Bars,
        aliases: &["led", "ecualizador"],
        accent: [90, 240, 110],
        factory: include_str!("factory/leds.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "spectrum_bars",
            "spectrum_height",
            "spectrum_gap",
            "spectrum_peaks",
            "leds_rows",
        ],
        feedback: false,
    },
    EngineInfo {
        key: "honeycomb",
        name: "Panal",
        group: SceneGroup::Bars,
        aliases: &["panal"],
        accent: [255, 195, 70],
        factory: include_str!("factory/honeycomb.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "spectrum_height",
            "spectrum_gap",
            "honeycomb_rings",
            "honeycomb_tilt",
            "honeycomb_spin",
            "honeycomb_wave",
        ],
        feedback: false,
    },
    EngineInfo {
        key: "plen_spiral",
        name: "Espiral",
        group: SceneGroup::Plenoptic,
        aliases: &["espiral"],
        accent: [150, 150, 255],
        factory: include_str!("factory/plen_spiral.toml"),
        keys: &[
            "sensitivity",
            "freq_influence",
            "fx_glow",
            "fx_trail",
            "line_width",
            "plen_turns",
            "plen_spin",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "plen_flower",
        name: "Flor",
        group: SceneGroup::Plenoptic,
        aliases: &["flor"],
        accent: [255, 140, 200],
        factory: include_str!("factory/plen_flower.toml"),
        keys: &[
            "sensitivity",
            "freq_influence",
            "fx_glow",
            "fx_trail",
            "line_width",
            "plen_petals",
            "plen_spin",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "plen_fountain",
        name: "Fuente",
        group: SceneGroup::Plenoptic,
        aliases: &["fuente"],
        accent: [110, 215, 255],
        factory: include_str!("factory/plen_fountain.toml"),
        keys: &[
            "sensitivity",
            "freq_influence",
            "fx_glow",
            "fx_trail",
            "line_width",
            "plen_jets",
            "plen_height",
        ],
        feedback: true,
    },
    EngineInfo {
        key: "mesh_bubble",
        name: "Gelatina",
        group: SceneGroup::Meshes,
        aliases: &["gelatina"],
        accent: [120, 235, 215],
        factory: include_str!("factory/mesh_bubble.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "line_width",
            "mesh_style",
            "mesh_detail",
            "sphere_rings",
            "sphere_speed",
            "sphere_bulge",
            "sphere_shuffle",
        ],
        feedback: false,
    },
    EngineInfo {
        key: "mesh_pulse",
        name: "Coraza",
        group: SceneGroup::Meshes,
        aliases: &["coraza"],
        accent: [255, 130, 130],
        factory: include_str!("factory/mesh_pulse.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "line_width",
            "mesh_style",
            "mesh_detail",
            "sphere_rings",
            "sphere_speed",
            "sphere_bulge",
            "sphere_tip",
            "sphere_shuffle",
        ],
        feedback: false,
    },
    EngineInfo {
        key: "mesh_sheet",
        name: "Red",
        group: SceneGroup::Meshes,
        aliases: &["red"],
        accent: [120, 170, 255],
        factory: include_str!("factory/mesh_sheet.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "line_width",
            "mesh_style",
            "mesh_detail",
            "particles_tilt",
            "particles_tension",
            "particles_shock",
        ],
        feedback: false,
    },
    EngineInfo {
        key: "mesh_shapes",
        name: "Metamorfosis",
        group: SceneGroup::Meshes,
        aliases: &["metamorfosis"],
        accent: [235, 150, 255],
        factory: include_str!("factory/mesh_shapes.toml"),
        keys: &[
            "sensitivity",
            "fx_glow",
            "line_width",
            "mesh_style",
            "mesh_detail",
            "shapes_spin",
            "shapes_hold",
            "shapes_scatter",
        ],
        feedback: false,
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
    pub const AMBIENCE_INK: F = 0.0..=1.0;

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
    pub const WINDMILL_INK: F = 0.0..=1.0;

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
    pub const PARTICLES_TILT: F = 0.0..=1.0;

    // Corona
    /// Forma de los rayos: 0 sol, 1 espigas.
    pub const CORONA_SHAPE: U = 0..=1;
    pub const CORONA_RAYS: U = 8..=128;
    pub const CORONA_SPEED: F = -2.0..=2.0;
    pub const CORONA_AMPLITUDE: F = 0.0..=0.6;
    pub const CORONA_FLARE: F = 0.0..=3.0;

    // Esfera
    pub const SPHERE_RINGS: U = 6..=20;
    pub const SPHERE_SPEED: F = -2.0..=2.0;
    pub const SPHERE_BULGE: F = 0.0..=2.0;
    pub const SPHERE_DENSITY: F = 0.3..=2.5;
    /// Ancho de la punta de cada chorro o pico (radios de zona).
    pub const SPHERE_TIP: F = 0.1..=1.2;

    // Gravedad
    /// Picos vivos a la vez: cada golpe nace uno y se apilan.
    pub const PULL_PEAKS: U = 1..=6;
    /// Cuánto se desliza la superficie hacia el pico (el jalón tangencial).
    pub const PULL_SLIDE: F = 0.0..=1.5;
    /// Radio de la esfera como fracción del lado menor de la ventana.
    pub const PULL_RADIUS: F = 0.15..=0.6;
    /// Textura de la esfera de Gravedad: 0 partículas, 1 líquida.
    pub const PULL_TEXTURE: U = 0..=1;

    // Plenóptico
    pub const PLEN_TURNS: U = 1..=8;
    pub const PLEN_PETALS: U = 2..=16;
    pub const PLEN_SPIN: F = -3.0..=3.0;
    pub const PLEN_JETS: U = 1..=8;
    pub const PLEN_HEIGHT: F = 0.3..=1.5;

    // Atractor
    pub const ATTRACTOR_SPEED: F = 0.0..=4.0;
    pub const LORENZ_RHO: F = 20.0..=60.0;
    pub const ROSSLER_C: F = 3.0..=8.0;
    pub const AIZAWA_D: F = 2.5..=4.5;
    pub const THOMAS_B: F = 0.08..=0.30;
    pub const ATTRACTOR_SCALE: F = 0.3..=3.0;
    pub const ATTRACTOR_TRAILS: U = 1..=3;

    // Túnel
    pub const TUNNEL_SPEED: F = 0.0..=4.0;
    pub const TUNNEL_SIDES: U = 3..=96;
    pub const TUNNEL_CURVE: F = 0.0..=2.0;

    // Terreno
    pub const TERRAIN_SPEED: F = 0.0..=4.0;
    pub const TERRAIN_HEIGHT: F = 0.0..=3.0;

    // Fuegos artificiales
    pub const FIREWORKS_SPARKS: U = 40..=600;
    pub const FIREWORKS_SIZE: F = 0.2..=2.5;
    pub const FIREWORKS_GRAVITY: F = 0.0..=3.0;

    // Galaxia
    pub const GALAXY_STARS: U = 1000..=16000;
    pub const GALAXY_ARMS: U = 1..=6;
    pub const GALAXY_TWIST: F = 0.0..=6.0;
    pub const GALAXY_SPEED: F = -3.0..=3.0;
    pub const GALAXY_TILT: F = 0.05..=1.0;

    // Cimática
    pub const CYMATICS_MODE: U = 0..=2;
    pub const CYMATICS_GRAINS: U = 2000..=18000;
    pub const CYMATICS_DETAIL: F = 0.4..=3.0;
    pub const CYMATICS_SHAKE: F = 0.0..=3.0;

    // Metaballs
    pub const METABALLS_COUNT: U = 2..=12;
    pub const METABALLS_SIZE: F = 0.3..=2.5;
    pub const METABALLS_SPEED: F = 0.0..=4.0;

    // Aurora
    pub const AURORA_SPEED: F = 0.0..=4.0;
    pub const AURORA_HEIGHT: F = 0.3..=3.0;
    pub const AURORA_CURTAINS: U = 1..=5;

    // Fractal
    pub const FRACTAL_SPEED: F = 0.0..=4.0;
    pub const FRACTAL_ZOOM: F = 0.4..=6.0;
    pub const FRACTAL_DETAIL: U = 24..=200;

    // Tinta
    pub const INK_FLOW: F = 0.0..=3.0;
    pub const INK_SWIRL: F = 0.0..=3.0;
    pub const INK_JETS: U = 1..=8;
    // Seda, Formas y Parvada
    pub const SILK_THREADS: U = 2000..=18000;
    pub const SILK_SPEED: F = 0.1..=3.0;
    pub const SILK_CURL: F = 0.3..=3.0;
    pub const SILK_BURST: F = 0.0..=3.0;
    pub const SHAPES_POINTS: U = 2000..=18000;
    pub const SHAPES_SPIN: F = -3.0..=3.0;
    pub const SHAPES_HOLD: F = 1.0..=20.0;
    pub const SHAPES_SCATTER: F = 0.0..=3.0;
    pub const FLOCK_BIRDS: U = 200..=5000;
    pub const FLOCK_SPEED: F = 0.2..=3.0;
    pub const FLOCK_COHESION: F = 0.0..=2.0;
    pub const FLOCK_SCARE: F = 0.0..=3.0;

    // Espectro
    pub const SPECTRUM_SHAPE: U = 0..=3;
    pub const SPECTRUM_LAYOUT: U = 0..=2;
    pub const SPECTRUM_BARS: U = 8..=160;
    pub const SPECTRUM_HEIGHT: F = 0.2..=2.5;
    pub const SPECTRUM_GAP: F = 0.0..=0.9;
    pub const SPECTRUM_SPIN: F = -2.0..=2.0;

    // Fuego
    pub const FLAMES_RISE: F = 0.0..=3.0;
    pub const FLAMES_SWAY: F = 0.0..=3.0;
    pub const FLAMES_SPARKS: F = 0.0..=3.0;

    // Ecualizador LED
    pub const LEDS_ROWS: U = 8..=40;

    // Panal
    pub const HONEYCOMB_RINGS: U = 3..=9;
    pub const HONEYCOMB_TILT: F = 0.0..=1.0;
    pub const HONEYCOMB_SPIN: F = -3.0..=3.0;
    pub const HONEYCOMB_WAVE: F = 0.0..=3.0;

    // Espirógrafo
    pub const SPIROGRAPH_FIGURE: U = 0..=1;
    pub const SPIROGRAPH_RATIO: F = 0.2..=2.0;
    pub const SPIROGRAPH_PETALS: U = 3..=24;
    pub const SPIROGRAPH_OFFSET: F = 0.0..=3.0;
    pub const SPIROGRAPH_SPEED: F = 0.0..=4.0;

    // Rayos
    pub const BOLTS_ORIGIN: U = 0..=2;
    pub const BOLTS_BRANCHES: U = 0..=16;
    pub const BOLTS_JAG: F = 0.1..=2.5;
    pub const BOLTS_LIFE: F = 0.1..=2.0;
    pub const BOLTS_SPARKS: F = 0.0..=3.0;

    // Tuberías
    pub const PIPES_COUNT: U = 1..=8;
    pub const PIPES_SPEED: F = 0.2..=4.0;
    pub const PIPES_SIZE: F = 0.4..=1.6;
    pub const PIPES_JOINTS: U = 0..=2;
    pub const PIPES_FILL: F = 0.1..=1.0;
    pub const PIPES_SPIN: F = -3.0..=3.0;

    // Stay True
    pub const STAYTRUE_STYLE: U = 0..=4;
    pub const STAYTRUE_SIZE: F = 0.4..=2.5;
    pub const STAYTRUE_FLAP: F = 0.0..=2.0;
    pub const STAYTRUE_WAVES: F = 0.0..=2.0;
    pub const STAYTRUE_SPEED: F = 0.2..=3.0;

    // Mallas
    /// Acabado: 0 alambre, 1 sólida, 2 facetas.
    pub const MESH_STYLE: U = 0..=2;
    pub const MESH_DETAIL: U = 5..=20;

    // Imagen
    pub const IMAGE_POINTS: U = 1000..=18000;
    pub const IMAGE_SIZE: F = 0.3..=2.0;
    pub const IMAGE_SCATTER: F = 0.0..=3.0;
    pub const IMAGE_EFFECT: U = 0..=2;
    pub const IMAGE_COLORS: U = 0..=1;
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
    /// Cuánto fluye el gas como tinta; 0 lo deja sin efecto.
    pub ambience_ink: f32,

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
    /// Cuánto fluye la nube como tinta; 0 la deja sin efecto.
    pub windmill_ink: f32,

    /// Giro de la X (escala el 0.01 rad/cuadro del original; negativo, al revés).
    pub xmarks_spin: f32,
    /// Amplitud de la onda de los brazos (fracción del alto; el original usa ¼).
    pub xmarks_amplitude: f32,
    /// Zoom del líquido por cuadro: el empujón del warp del original
    /// (w*0.01 px en la mitad de la diagonal).
    pub xmarks_zoom: f32,
    /// Densidad de sparkles en cada golpe (0 los apaga; 1 = el original).
    pub xmarks_sparkles: f32,

    /// Tamaño de los puntos (Partículas y las demás escenas de puntos).
    pub particles_size: f32,
    /// Puntos de la malla en el lado corto de la pantalla.
    pub particles_grid: u32,
    /// Tensión: qué tan rápido se calma la malla.
    pub particles_tension: f32,
    /// Qué tan hondo hunde la malla cada golpe.
    pub particles_shock: f32,
    /// Líneas entre nodos vecinos (0 = solo puntos).
    pub particles_links: f32,
    /// Inclinación de la malla: 0 de frente, 1 casi acostada.
    pub particles_tilt: f32,

    /// Forma de los rayos: 0 sol (triángulos con núcleo), 1 espigas (líneas
    /// finas que giran con los graves).
    pub corona_shape: u32,
    /// Rayos de la corona.
    pub corona_rays: u32,
    /// Giro de la corona (negativo gira al revés).
    pub corona_speed: f32,
    /// Qué tanto se estiran los rayos con el espectro.
    pub corona_amplitude: f32,
    /// Fogonazo: empujón de luz y estela en cada golpe (0 lo apaga).
    pub corona_flare: f32,

    /// Zonas de la esfera; cada una se levanta con una banda.
    pub sphere_rings: u32,
    /// Velocidad del giro de la esfera (negativo, al revés).
    pub sphere_speed: f32,
    /// Cuánto se hincha con los graves.
    pub sphere_bulge: f32,
    /// Cuántas partículas forman la esfera.
    pub sphere_density: f32,
    /// Ancho de la punta de cada chorro o pico (radios de zona).
    pub sphere_tip: f32,
    /// Contador del botón "barajear": cada cambio rearma zonas y bandas.
    pub sphere_shuffle: u32,

    /// Picos vivos a la vez en Gravedad: cada golpe nace uno y se apilan.
    pub pull_peaks: u32,
    /// Cuánto se desliza la superficie hacia el pico (el jalón tangencial).
    pub pull_slide: f32,
    /// Radio de la esfera de Gravedad como fracción del lado menor.
    pub pull_radius: f32,
    /// Textura de la esfera de Gravedad: 0 partículas, 1 membrana líquida.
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

    /// Velocidad del vuelo; los graves la aceleran.
    pub tunnel_speed: f32,
    /// Lados de cada anillo del túnel.
    pub tunnel_sides: u32,
    /// Qué tanto serpentea el túnel (0 = recto).
    pub tunnel_curve: f32,

    /// Velocidad con la que avanza el terreno.
    pub terrain_speed: f32,
    /// Altura de las montañas.
    pub terrain_height: f32,
    /// Dibuja el sol del horizonte.
    pub terrain_sun: bool,

    /// Chispas de cada estallido.
    pub fireworks_sparks: u32,
    /// Tamaño de los estallidos.
    pub fireworks_size: f32,
    /// Peso de las chispas (0 = flotan).
    pub fireworks_gravity: f32,

    /// Estrellas de la galaxia.
    pub galaxy_stars: u32,
    /// Brazos de la espiral.
    pub galaxy_arms: u32,
    /// Qué tan enrollados van los brazos.
    pub galaxy_twist: f32,
    /// Giro de la galaxia (negativo, al revés).
    pub galaxy_speed: f32,
    /// Inclinación: 0 de canto, 1 de frente.
    pub galaxy_tilt: f32,

    /// Cómo cambia la figura: 0 = figuras fijas según la nota, 1 = al azar en
    /// cada golpe, 2 = cambio continuo.
    pub cymatics_mode: u32,
    /// Granos de arena.
    pub cymatics_grains: u32,
    /// Finura de las figuras.
    pub cymatics_detail: f32,
    /// Cuánto salta la arena donde vibra la placa.
    pub cymatics_shake: f32,

    /// Cantidad de gotas.
    pub metaballs_count: u32,
    /// Tamaño de las gotas.
    pub metaballs_size: f32,
    /// Velocidad con la que flotan.
    pub metaballs_speed: f32,

    /// Velocidad de las cortinas.
    pub aurora_speed: f32,
    /// Alto de las cortinas.
    pub aurora_height: f32,
    /// Cantidad de cortinas.
    pub aurora_curtains: u32,

    /// Velocidad con la que se transforma.
    pub fractal_speed: f32,
    /// Acercamiento.
    pub fractal_zoom: f32,
    /// Iteraciones por punto.
    pub fractal_detail: u32,

    /// Velocidad de la corriente.
    pub ink_flow: f32,
    /// Fuerza de los remolinos.
    pub ink_swirl: f32,
    /// Chorros de tinta.
    pub ink_jets: u32,

    /// Hilos de luz de Seda.
    pub silk_threads: u32,
    pub silk_speed: f32,
    /// Qué tan cerradas son las curvas de las corrientes.
    pub silk_curl: f32,
    /// Fuerza con la que revientan en cada golpe.
    pub silk_burst: f32,

    /// Puntos que arman la figura.
    pub shapes_points: u32,
    /// Giro de la figura; negativo al revés.
    pub shapes_spin: f32,
    /// Segundos que dura una figura como mínimo; cambia en el golpe siguiente.
    pub shapes_hold: f32,
    /// Qué tanto se dispersan los puntos al cambiar.
    pub shapes_scatter: f32,

    /// Pájaros de la parvada.
    pub flock_birds: u32,
    pub flock_speed: f32,
    /// Qué tan junta vuela; el volumen la junta más.
    pub flock_cohesion: f32,
    /// Fuerza del susto en cada golpe.
    pub flock_scare: f32,

    /// 0 barras, 1 puntos, 2 línea, 3 relleno.
    pub spectrum_shape: u32,
    /// 0 recta, 1 del centro hacia afuera, 2 círculo.
    pub spectrum_layout: u32,
    /// Cuántas bandas se dibujan.
    pub spectrum_bars: u32,
    /// Alto de una banda al máximo.
    pub spectrum_height: f32,
    /// Separación entre bandas.
    pub spectrum_gap: f32,
    /// Se dibuja también hacia el otro lado.
    pub spectrum_mirror: bool,
    /// Marca que se queda arriba y cae despacio.
    pub spectrum_peaks: bool,
    /// Giro del círculo; negativo al revés.
    pub spectrum_spin: f32,

    /// Qué tan rápido sube el fuego.
    pub flames_rise: f32,
    /// Cuánto se doblan las llamas.
    pub flames_sway: f32,
    /// Chispas que suelta cada golpe.
    pub flames_sparks: f32,

    /// Segmentos de cada columna del ecualizador.
    pub leds_rows: u32,

    /// Vueltas de columnas alrededor de la del centro.
    pub honeycomb_rings: u32,
    /// 0 casi de lado, 1 casi desde arriba.
    pub honeycomb_tilt: f32,
    /// Giro del panal; negativo al revés.
    pub honeycomb_spin: f32,
    /// Alto de la ola que manda cada golpe.
    pub honeycomb_wave: f32,

    /// Vueltas de la espiral del Plenóptico.
    pub plen_turns: u32,
    /// Pétalos de la flor del Plenóptico.
    pub plen_petals: u32,
    /// Giro de la espiral y de la flor; negativo al revés.
    pub plen_spin: f32,
    /// Chorros de la fuente por lado.
    pub plen_jets: u32,
    /// Qué tan alto sube la fuente.
    pub plen_height: f32,

    /// 0 engranes, 1 péndulos.
    pub spirograph_figure: u32,
    /// Qué tan lejos del centro del engrane va la pluma.
    pub spirograph_ratio: f32,
    /// Puntas de la figura.
    pub spirograph_petals: u32,
    /// Separación entre un trazo y el siguiente; 0 deja uno solo.
    pub spirograph_offset: f32,
    /// Velocidad de la punta que dibuja.
    pub spirograph_speed: f32,
    /// El golpe cambia la figura.
    pub spirograph_change: bool,

    /// 0 desde arriba, 1 desde el centro, 2 de lado a lado.
    pub bolts_origin: u32,
    /// Ramas de cada rayo.
    pub bolts_branches: u32,
    /// Qué tan quebrado va.
    pub bolts_jag: f32,
    /// Segundos que tarda en apagarse.
    pub bolts_life: f32,
    /// Chispas que sueltan los agudos.
    pub bolts_sparks: f32,

    /// Tubos que crecen a la vez.
    pub pipes_count: u32,
    /// Velocidad con la que crecen.
    pub pipes_speed: f32,
    /// Grosor de los tubos.
    pub pipes_size: f32,
    /// Uniones: 0 codos, 1 esferas, 2 mixtas.
    pub pipes_joints: u32,
    /// Qué tanto se llena antes de volver a empezar.
    pub pipes_fill: f32,
    /// Giro de la cámara; negativo al revés.
    pub pipes_spin: f32,

    /// Logo: 0 entero, 1 barras, 2 contorno, 3 ondas, 4 partículas.
    pub staytrue_style: u32,
    /// Tamaño del logo.
    pub staytrue_size: f32,
    /// Cuánto lo mueve cada golpe.
    pub staytrue_flap: f32,
    /// Fuerza de las ondas de colores.
    pub staytrue_waves: f32,
    /// Velocidad de las ondas.
    pub staytrue_speed: f32,

    /// Acabado de las mallas: 0 alambre (se ve a través), 1 sólida (tapa lo de
    /// atrás), 2 facetas con luz.
    pub mesh_style: u32,
    /// Qué tan fina es la malla.
    pub mesh_detail: u32,

    /// Foto o logo de la escena, dentro del mismo archivo.
    pub image: ImageData,
    /// Puntos que la forman.
    pub image_points: u32,
    /// Tamaño en pantalla.
    pub image_size: f32,
    /// Cuánto se mueven y se dispersan los puntos.
    pub image_scatter: f32,
    /// 0 onda, 1 explosión, 2 profundidad.
    pub image_effect: u32,
    /// 0 los de la imagen, 1 la paleta de la escena.
    pub image_colors: u32,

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
            ambience_ink: 0.0,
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
            windmill_ink: 0.0,
            xmarks_spin: 1.0,
            xmarks_amplitude: 0.25,
            xmarks_zoom: 0.01,
            xmarks_sparkles: 1.0,
            particles_size: 1.0,
            particles_grid: 80,
            particles_tension: 0.5,
            particles_shock: 1.0,
            particles_links: 0.0,
            particles_tilt: 0.45,
            corona_shape: 0,
            corona_rays: 48,
            corona_speed: 0.1,
            corona_amplitude: 0.2,
            corona_flare: 1.0,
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
            tunnel_speed: 1.0,
            tunnel_sides: 64,
            tunnel_curve: 1.0,
            terrain_speed: 1.0,
            terrain_height: 1.0,
            terrain_sun: true,
            fireworks_sparks: 260,
            fireworks_size: 1.0,
            fireworks_gravity: 1.0,
            galaxy_stars: 9000,
            galaxy_arms: 2,
            galaxy_twist: 3.2,
            galaxy_speed: 1.0,
            galaxy_tilt: 0.42,
            cymatics_mode: 1,
            cymatics_grains: 14_000,
            cymatics_detail: 1.0,
            cymatics_shake: 1.0,
            metaballs_count: 9,
            metaballs_size: 1.0,
            metaballs_speed: 1.0,
            aurora_speed: 1.0,
            aurora_height: 1.0,
            aurora_curtains: 3,
            fractal_speed: 1.0,
            fractal_zoom: 1.0,
            fractal_detail: 90,
            ink_flow: 1.0,
            ink_swirl: 1.0,
            ink_jets: 6,
            silk_threads: 14_000,
            silk_speed: 1.0,
            silk_curl: 1.0,
            silk_burst: 1.0,
            shapes_points: 14_000,
            shapes_spin: 1.0,
            shapes_hold: 3.0,
            shapes_scatter: 1.0,
            flock_birds: 2600,
            flock_speed: 1.0,
            flock_cohesion: 1.0,
            flock_scare: 1.0,
            spectrum_shape: 0,
            spectrum_layout: 0,
            spectrum_bars: 64,
            spectrum_height: 1.0,
            spectrum_gap: 0.3,
            spectrum_mirror: false,
            spectrum_peaks: true,
            spectrum_spin: 0.3,
            flames_rise: 1.0,
            flames_sway: 1.0,
            flames_sparks: 1.0,
            leds_rows: 20,
            honeycomb_rings: 6,
            honeycomb_tilt: 0.45,
            honeycomb_spin: 0.5,
            honeycomb_wave: 1.0,
            plen_turns: 3,
            plen_petals: 6,
            plen_spin: 1.0,
            plen_jets: 4,
            plen_height: 1.0,
            spirograph_figure: 0,
            spirograph_ratio: 1.1,
            spirograph_petals: 11,
            spirograph_offset: 1.0,
            spirograph_speed: 1.0,
            spirograph_change: true,
            bolts_origin: 0,
            bolts_branches: 7,
            bolts_jag: 1.0,
            bolts_life: 0.55,
            bolts_sparks: 1.0,
            pipes_count: 4,
            pipes_speed: 1.0,
            pipes_size: 1.0,
            pipes_joints: 2,
            pipes_fill: 0.65,
            pipes_spin: 1.0,
            staytrue_style: 0,
            staytrue_size: 1.0,
            staytrue_flap: 1.0,
            staytrue_waves: 1.0,
            staytrue_speed: 1.0,
            mesh_style: 1,
            mesh_detail: 12,
            image: ImageData::default(),
            image_points: 12_000,
            image_size: 1.0,
            image_scatter: 1.0,
            image_effect: 0,
            image_colors: 0,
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

    /// Esta escena como sale de fábrica, pero con su imagen: la foto es del
    /// usuario y no un ajuste, así que restablecer no la quita.
    pub fn factory(&self) -> Self {
        let mut factory = Self::defaults_for(self.preset);
        if self.preset == VisualPreset::Image {
            factory.image = self.image.clone();
        }
        factory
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
        let defaults = self.factory();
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

    /// Nombres de los ajustes que no valen lo mismo en `self` y en `other`.
    pub fn changed_keys(&self, other: &Self) -> Vec<String> {
        if self == other {
            return Vec::new();
        }
        let (Ok(toml::Value::Table(a)), Ok(toml::Value::Table(b))) =
            (toml::Value::try_from(self), toml::Value::try_from(other))
        else {
            return Vec::new();
        };
        let keys = a.keys().chain(b.keys().filter(|k| !a.contains_key(*k)));
        keys.filter(|k| a.get(*k) != b.get(*k)).cloned().collect()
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
            corona_flare: CORONA_FLARE,
            sphere_speed: SPHERE_SPEED, sphere_bulge: SPHERE_BULGE, sphere_density: SPHERE_DENSITY,
            sphere_tip: SPHERE_TIP, pull_slide: PULL_SLIDE, pull_radius: PULL_RADIUS,
            attractor_speed: ATTRACTOR_SPEED, lorenz_rho: LORENZ_RHO, rossler_c: ROSSLER_C, aizawa_d: AIZAWA_D, thomas_b: THOMAS_B,
            attractor_scale: ATTRACTOR_SCALE, particles_size: PARTICLES_SIZE,
            ambience_density: AMBIENCE_DENSITY, ambience_warp: AMBIENCE_WARP,
            ambience_ink: AMBIENCE_INK, windmill_ink: WINDMILL_INK,
            spectrum_smoothing: UNIT, beat_sensitivity: UNIT, time_scale: TIME_SCALE,
            bloom_threshold: UNIT, bloom_radius: UNIT, color_cycle: COLOR_CYCLE,
            scene_scale: SCENE_SCALE, offset_x: OFFSET, offset_y: OFFSET, saturation: SATURATION,
            contrast: CONTRAST, tint_amount: UNIT, vignette: UNIT,
            tunnel_speed: TUNNEL_SPEED,
            tunnel_curve: TUNNEL_CURVE,
            terrain_speed: TERRAIN_SPEED,
            terrain_height: TERRAIN_HEIGHT,
            fireworks_size: FIREWORKS_SIZE,
            fireworks_gravity: FIREWORKS_GRAVITY,
            galaxy_twist: GALAXY_TWIST,
            galaxy_speed: GALAXY_SPEED,
            galaxy_tilt: GALAXY_TILT,
            cymatics_detail: CYMATICS_DETAIL,
            cymatics_shake: CYMATICS_SHAKE,
            metaballs_size: METABALLS_SIZE,
            metaballs_speed: METABALLS_SPEED,
            aurora_speed: AURORA_SPEED,
            aurora_height: AURORA_HEIGHT,
            fractal_speed: FRACTAL_SPEED,
            fractal_zoom: FRACTAL_ZOOM,
            ink_flow: INK_FLOW,
            ink_swirl: INK_SWIRL,
            particles_tilt: PARTICLES_TILT,
            silk_speed: SILK_SPEED,
            silk_curl: SILK_CURL,
            silk_burst: SILK_BURST,
            shapes_spin: SHAPES_SPIN,
            shapes_hold: SHAPES_HOLD,
            shapes_scatter: SHAPES_SCATTER,
            flock_speed: FLOCK_SPEED,
            flock_cohesion: FLOCK_COHESION,
            flock_scare: FLOCK_SCARE,
            spectrum_height: SPECTRUM_HEIGHT,
            spectrum_gap: SPECTRUM_GAP,
            spectrum_spin: SPECTRUM_SPIN,
            flames_rise: FLAMES_RISE,
            flames_sway: FLAMES_SWAY,
            flames_sparks: FLAMES_SPARKS,
            honeycomb_tilt: HONEYCOMB_TILT,
            honeycomb_spin: HONEYCOMB_SPIN,
            honeycomb_wave: HONEYCOMB_WAVE,
            plen_spin: PLEN_SPIN,
            plen_height: PLEN_HEIGHT,
            spirograph_ratio: SPIROGRAPH_RATIO,
            spirograph_offset: SPIROGRAPH_OFFSET,
            spirograph_speed: SPIROGRAPH_SPEED,
            bolts_jag: BOLTS_JAG,
            bolts_life: BOLTS_LIFE,
            bolts_sparks: BOLTS_SPARKS,
            pipes_speed: PIPES_SPEED,
            pipes_size: PIPES_SIZE,
            pipes_fill: PIPES_FILL,
            pipes_spin: PIPES_SPIN,
            staytrue_size: STAYTRUE_SIZE,
            staytrue_flap: STAYTRUE_FLAP,
            staytrue_waves: STAYTRUE_WAVES,
            staytrue_speed: STAYTRUE_SPEED,
            image_size: IMAGE_SIZE,
            image_scatter: IMAGE_SCATTER,
        );
        clamp_u!(self,
            line_count: LINE_COUNT, grid_tile_rows: GRID_ROWS, ring_bands: RING_BANDS,
            ring_steps: RING_STEPS, alchemy_complexity: ALCHEMY_COMPLEXITY,
            alchemy_particles: ALCHEMY_PARTICLES, niagara_steps: NIAGARA_STEPS,
            windmill_edge_lines: WINDMILL_EDGE_LINES, particles_grid: PARTICLES_GRID,
            corona_shape: CORONA_SHAPE, corona_rays: CORONA_RAYS, sphere_rings: SPHERE_RINGS,
            pull_peaks: PULL_PEAKS, pull_texture: PULL_TEXTURE,
            attractor_trails: ATTRACTOR_TRAILS,
            tunnel_sides: TUNNEL_SIDES,
            fireworks_sparks: FIREWORKS_SPARKS,
            galaxy_stars: GALAXY_STARS,
            galaxy_arms: GALAXY_ARMS,
            cymatics_mode: CYMATICS_MODE,
            cymatics_grains: CYMATICS_GRAINS,
            metaballs_count: METABALLS_COUNT,
            aurora_curtains: AURORA_CURTAINS,
            fractal_detail: FRACTAL_DETAIL,
            ink_jets: INK_JETS,
            silk_threads: SILK_THREADS,
            shapes_points: SHAPES_POINTS,
            flock_birds: FLOCK_BIRDS,
            spectrum_shape: SPECTRUM_SHAPE,
            spectrum_layout: SPECTRUM_LAYOUT,
            spectrum_bars: SPECTRUM_BARS,
            leds_rows: LEDS_ROWS,
            honeycomb_rings: HONEYCOMB_RINGS,
            plen_turns: PLEN_TURNS,
            plen_petals: PLEN_PETALS,
            plen_jets: PLEN_JETS,
            spirograph_figure: SPIROGRAPH_FIGURE,
            spirograph_petals: SPIROGRAPH_PETALS,
            bolts_origin: BOLTS_ORIGIN,
            bolts_branches: BOLTS_BRANCHES,
            pipes_count: PIPES_COUNT,
            pipes_joints: PIPES_JOINTS,
            staytrue_style: STAYTRUE_STYLE,
            mesh_style: MESH_STYLE,
            mesh_detail: MESH_DETAIL,
            image_points: IMAGE_POINTS,
            image_effect: IMAGE_EFFECT,
            image_colors: IMAGE_COLORS,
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
        for engine in VisualPreset::all() {
            let value = toml::Value::try_from(engine).unwrap();
            assert_eq!(value.as_str(), Some(engine.key()), "{engine:?}");
            assert_eq!(VisualPreset::from_alias(engine.key()), Some(engine));
        }
        let mut order = VisualPreset::all().map(|engine| engine as usize);
        order.sort_unstable();
        assert!(order.into_iter().eq(0..ENGINES.len()), "falta o se repite un motor");
    }

    #[test]
    fn gallery_order_follows_groups() {
        let grouped: Vec<_> = SceneGroup::all().into_iter().flat_map(SceneGroup::engines).collect();
        assert_eq!(grouped, VisualPreset::all());
        assert_eq!(SceneGroup::Bars.engines().count(), 5);
        assert_eq!(SceneGroup::Plenoptic.engines().count(), 5);
    }

    /// Dentro de «Esferas» no va «Esfera pulso»: el grupo ya lo dice. Y como
    /// el nombre también sale sin su grupo, no se repite entre escenas.
    #[test]
    fn names_do_not_repeat_their_group() {
        let mut seen = std::collections::HashSet::new();
        for engine in VisualPreset::all() {
            let (name, group) =
                (engine.name().to_lowercase(), engine.group().name().to_lowercase());
            let single = group.strip_suffix("es").or(group.strip_suffix('s')).unwrap_or(&group);
            assert!(!name.contains(single), "{group} -> {name}");
            assert!(seen.insert(name), "{engine:?} repite nombre");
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
