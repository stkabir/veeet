//! Ajustes propios de cada escena como datos: una fila por control con su
//! campo, rango, formato y descripción. De esta tabla salen la pestaña
//! Escena, los tooltips, el «restablecer» de la pestaña y los dos ajustes
//! rápidos del dock.

use std::ops::RangeInclusive;

use crate::config::{VisualCfg, VisualPreset, range as r};

use super::widgets::{fmt_2_dec, fmt_3_dec, fmt_secs};

pub type F32 = fn(&mut VisualCfg) -> &mut f32;
pub type U32 = fn(&mut VisualCfg) -> &mut u32;
pub type Bool = fn(&mut VisualCfg) -> &mut bool;

pub enum Kind {
    Slider(F32, RangeInclusive<f32>, fn(f64) -> String),
    Int(U32, RangeInclusive<u32>),
    Toggle(Bool),
    Choice(U32, &'static [&'static str]),
    /// Botón que suma 1 al contador (rearma algo al azar).
    Bump(U32),
}

/// Un control solo tiene efecto cuando `ok` es cierto; si no, se muestra
/// apagado con `why` debajo.
pub struct When {
    pub ok: fn(&VisualCfg) -> bool,
    pub why: &'static str,
}

pub struct Row {
    pub label: &'static str,
    /// Nombre del campo de [`VisualCfg`] (el mismo del archivo de preset).
    pub key: &'static str,
    pub kind: Kind,
    pub desc: &'static str,
    pub when: Option<When>,
}

pub enum Item {
    Group(&'static str),
    Row(Row),
    /// Nota sobre la escena entera.
    Hint(&'static str),
}

pub struct Scene {
    pub items: &'static [Item],
}

impl Scene {
    pub fn rows(&self) -> impl Iterator<Item = &'static Row> {
        self.items.iter().filter_map(|item| match item {
            Item::Row(row) => Some(row),
            _ => None,
        })
    }

    #[cfg(test)]
    pub fn row(&self, key: &str) -> Option<&'static Row> {
        self.rows().find(|row| row.key == key)
    }
}

/// «Sorpréndeme»: mueve cada slider de la escena al azar alrededor de su
/// valor de fábrica (hasta un cuarto de su rango), así el resultado varía
/// pero sigue pareciéndose a la escena. Interruptores y opciones no cambian.
pub fn surprise(v: &mut VisualCfg, mut seed: u64) {
    let mut random = move || {
        // splitmix64 → [-1, 1)
        seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f32 / (1u64 << 53) as f32 * 2.0 - 1.0
    };
    let mut fresh = VisualCfg::defaults_for(v.preset);
    for row in scene(v.preset).rows() {
        match &row.kind {
            Kind::Slider(get, range, _) => {
                let span = range.end() - range.start();
                let value = *get(&mut fresh) + random() * span * 0.25;
                *get(v) = value.clamp(*range.start(), *range.end());
            }
            Kind::Int(get, range) => {
                let span = (range.end() - range.start()) as f32;
                let value = *get(&mut fresh) as f32 + random() * span * 0.25;
                *get(v) = (value.round() as u32).clamp(*range.start(), *range.end());
            }
            Kind::Toggle(_) | Kind::Choice(..) | Kind::Bump(_) => {}
        }
    }
}

pub fn scene(engine: VisualPreset) -> &'static Scene {
    use VisualPreset as P;
    match engine {
        P::WavyForm3 => &WAVE,
        P::WaveRing => &RING,
        P::Alchemy => &ALCHEMY,
        P::Ambience => &AMBIENCE,
        P::Scope => &SCOPE,
        P::Niagara => &NIAGARA,
        P::Windmill => &WINDMILL,
        P::XMarks => &XMARKS,
        P::Particles => &PARTICLES,
        P::Corona => &CORONA,
        P::Spikes => &SPIKES,
        P::SphereBubble => &SPHERE_BUBBLE,
        P::SpherePulse => &SPHERE_PULSE,
        P::Gravity => &GRAVITY,
        P::PlenCircles => &PLEN_CIRCLES,
        P::PlenLines => &PLEN_LINES,
        P::PlenBars => &PLEN_BARS,
        P::Lorenz => &LORENZ,
        P::Rossler => &ROSSLER,
        P::Aizawa => &AIZAWA,
        P::Thomas => &THOMAS,
    }
}

/// Slider de 2 decimales (o `fmt` si se da).
macro_rules! f {
    (@when) => { None };
    (@when $when:expr) => { Some($when) };
    (3 $label:literal, $field:ident, $range:expr, $desc:literal $(, $when:expr)?) => {
        f!(@ $label, $field, $range, fmt_3_dec, $desc $(, $when)?)
    };
    ($label:literal, $field:ident, $range:expr, $desc:literal $(, $when:expr)?) => {
        f!(@ $label, $field, $range, fmt_2_dec, $desc $(, $when)?)
    };
    (@ $label:literal, $field:ident, $range:expr, $fmt:expr, $desc:literal $(, $when:expr)?) => {
        Item::Row(Row {
            label: $label,
            key: stringify!($field),
            kind: Kind::Slider(|v| &mut v.$field, $range, $fmt),
            desc: $desc,
            when: f!(@when $($when)?),
        })
    };
}

macro_rules! int {
    ($label:literal, $field:ident, $range:expr, $desc:literal $(, $when:expr)?) => {
        Item::Row(Row {
            label: $label,
            key: stringify!($field),
            kind: Kind::Int(|v| &mut v.$field, $range),
            desc: $desc,
            when: f!(@when $($when)?),
        })
    };
}

macro_rules! toggle {
    ($label:literal, $field:ident, $desc:literal) => {
        Item::Row(Row {
            label: $label,
            key: stringify!($field),
            kind: Kind::Toggle(|v| &mut v.$field),
            desc: $desc,
            when: None,
        })
    };
}

macro_rules! choice {
    ($label:literal, $field:ident, $options:expr, $desc:literal) => {
        Item::Row(Row {
            label: $label,
            key: stringify!($field),
            kind: Kind::Choice(|v| &mut v.$field, $options),
            desc: $desc,
            when: None,
        })
    };
}

const SENSITIVITY: Item =
    f!("sensibilidad", sensitivity, r::SENSITIVITY, "Qué tanto se mueve la figura con el volumen.");
const LINE_WIDTH: Item = f!("grosor", line_width, r::LINE_WIDTH, "Grosor de las líneas.");
const SPHERE_DENSITY: Item = f!(
    "densidad",
    sphere_density,
    r::SPHERE_DENSITY,
    "Puntos que cubren la esfera: más densidad, red más fina. Con mucha densidad los enlaces se quitan solos para caber en el presupuesto."
);
const SPHERE_SPEED: Item = f!(
    "giro",
    sphere_speed,
    r::SPHERE_SPEED,
    "Velocidad del giro de la esfera; negativo al revés."
);
const POINT_SIZE: Item =
    f!("grosor", particles_size, r::PARTICLES_SIZE, "Tamaño de cada punto de la esfera.");

static WAVE: Scene = Scene {
    items: &[
        Item::Group("FORMA"),
        SENSITIVITY,
        f!(
            "ancho",
            wave_width,
            r::WAVE_WIDTH,
            "Qué tanto de la pantalla ocupa la onda a lo ancho."
        ),
        LINE_WIDTH,
        f!(
            "distancia de cámara",
            camera_z,
            r::CAMERA_Z,
            "Acerca o aleja la onda; menos es más zoom (por defecto 1.56)."
        ),
        Item::Group("MOVIMIENTO"),
        f!(
            "variación",
            line_variation,
            r::VARIATION,
            "Cuánto se separan y ondulan las líneas entre sí."
        ),
        int!(
            "líneas",
            line_count,
            r::LINE_COUNT,
            "Cuántas copias de la onda se dibujan.",
            NEEDS_VARIATION
        ),
        f!(
            "ritmo de variación",
            variation_speed,
            r::VARIATION_SPEED,
            "Qué tan rápido cambia esa variación.",
            NEEDS_VARIATION
        ),
    ],
};

const NEEDS_VARIATION: When =
    When { ok: |v| v.line_variation > 0.0, why: "Sube la variación para separar las líneas." };

static RING: Scene = Scene {
    items: &[
        Item::Group("FORMA"),
        int!(
            "anillos",
            ring_bands,
            r::RING_BANDS,
            "Un anillo por rango de frecuencia: graves al centro."
        ),
        f!("radio", ring_radius, r::RING_RADIUS, "Tamaño del anillo exterior; 1 llega al borde."),
        f!(
            "anillo interior",
            ring_inner,
            r::RING_INNER,
            "Tamaño del anillo más chico respecto al exterior."
        ),
        f!(
            "amplitud de la onda",
            ring_amplitude,
            r::RING_AMPLITUDE,
            "Qué tanto se deforma cada anillo con el audio."
        ),
        LINE_WIDTH,
        int!(
            "detalle",
            ring_steps,
            r::RING_STEPS,
            "Puntos por anillo: más es una curva más suave."
        ),
        Item::Group("MOVIMIENTO"),
        f!(
            "rotación",
            ring_rotation,
            r::RING_ROTATION,
            "Velocidad de giro de los anillos; negativo al revés."
        ),
        f!("estela líquida", ring_trail, r::TRAIL, "Cuánto dura el rastro que dejan los anillos."),
        f!(
            "flujo de la estela",
            ring_flow,
            r::RING_FLOW,
            "Qué tanto se mueve y ondula ese rastro."
        ),
        SENSITIVITY,
    ],
};

static ALCHEMY: Scene = Scene {
    items: &[
        Item::Group("FORMA"),
        int!(
            "curvas",
            alchemy_complexity,
            r::ALCHEMY_COMPLEXITY,
            "Cuántas curvas de luz se dibujan a la vez."
        ),
        f!("tamaño", alchemy_size, r::ALCHEMY_SIZE, "Tamaño de las curvas en pantalla."),
        int!(
            "partículas",
            alchemy_particles,
            r::ALCHEMY_PARTICLES,
            "Puntos de luz que orbitan alrededor de las curvas."
        ),
        toggle!(
            "Estrella en cada golpe",
            alchemy_star,
            "Dispara rayos desde el centro en cada beat."
        ),
        Item::Group("MOVIMIENTO Y ECO"),
        f!(
            "velocidad",
            alchemy_speed,
            r::ALCHEMY_SPEED,
            "Velocidad del movimiento y del ciclo de efectos."
        ),
        f!(
            "fuerza del remolino",
            alchemy_motion,
            r::ALCHEMY_MOTION,
            "Cuánto giran y se acercan las copias anteriores."
        ),
        f!(@ "tiempo por modo", alchemy_mode_time, r::ALCHEMY_MODE_TIME, fmt_secs,
            "Cada cuánto cambia el efecto de la estela."),
        f!("estela", alchemy_trail, r::TRAIL, "Cuánto dura la imagen anterior antes de apagarse."),
        toggle!(
            "Sumar caleidoscopio al ciclo",
            alchemy_kaleido,
            "Incluye el efecto espejo de 6 lados entre los modos."
        ),
    ],
};

static AMBIENCE: Scene = Scene {
    items: &[
        Item::Group("NUBES"),
        f!(
            "escala",
            ambience_scale,
            r::AMBIENCE_SCALE,
            "Tamaño de las formas del gas; más es más chico."
        ),
        f!(
            "brillo de las nubes",
            ambience_brightness,
            r::AMBIENCE_BRIGHTNESS,
            "Qué tan luminoso es el gas."
        ),
        f!(
            "densidad",
            ambience_density,
            r::AMBIENCE_DENSITY,
            "Cuánto gas llena la pantalla; menos deja huecos."
        ),
        f!("turbulencia", ambience_warp, r::AMBIENCE_WARP, "Cuánto se retuerce y enrosca el gas."),
        Item::Group("FLUJO"),
        f!("velocidad", ambience_speed, r::AMBIENCE_SPEED, "Qué tan rápido fluye el gas."),
        f!(
            "cambio con el golpe",
            ambience_morph,
            r::AMBIENCE_MORPH,
            "Cuánto cambia de forma el gas en cada beat."
        ),
    ],
};

static SCOPE: Scene = Scene {
    items: &[
        Item::Group("FORMA"),
        f!("alto de la onda", scope_height, r::SCOPE_HEIGHT, "Altura máxima del osciloscopio."),
        LINE_WIDTH,
        SENSITIVITY,
        Item::Group("ESTELA"),
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
        f!(3 "expansión", scope_expand, r::SCOPE_EXPAND, "Las copias viejas se abren (más de 1) o se cierran."),
        f!("desenfoque", scope_blur, r::SCOPE_BLUR, "Qué tan borroso queda el rastro."),
        toggle!("Onda en espejo", scope_mirror, "Agrega una segunda onda invertida con otro tono."),
    ],
};

static CORONA: Scene = Scene {
    items: &[
        Item::Group("RAYOS"),
        int!("rayos", corona_rays, r::CORONA_RAYS, "Cantidad de rayos alrededor del núcleo."),
        f!(
            "giro",
            corona_speed,
            r::CORONA_SPEED,
            "Velocidad de giro de la corona; negativo al revés."
        ),
        f!(
            "estiramiento",
            corona_amplitude,
            r::CORONA_AMPLITUDE,
            "Qué tanto crecen los rayos con el espectro."
        ),
        SENSITIVITY,
        Item::Group("FOGONAZO"),
        f!(
            "impulso",
            corona_flare,
            r::CORONA_FLARE,
            "Fogonazo del núcleo y empujón de la estela en cada golpe; 0 lo apaga."
        ),
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro que dejan los rayos."),
    ],
};

static SPIKES: Scene = Scene {
    items: &[
        Item::Group("RAYOS"),
        int!("rayos", spike_rays, r::SPIKE_RAYS, "Cantidad de rayos alrededor del centro."),
        f!(
            "estiramiento",
            spike_amplitude,
            r::SPIKE_AMPLITUDE,
            "Qué tanto crecen los rayos con el espectro."
        ),
        LINE_WIDTH,
        SENSITIVITY,
        Item::Group("GIRO"),
        f!(
            "giro",
            spike_speed,
            r::SPIKE_SPEED,
            "Giro base de los rayos; los graves los aceleran (Bass Spin)."
        ),
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro de los rayos."),
    ],
};

/// La esfera en burbuja y en pulso: solo el pulso tiene meseta.
macro_rules! sphere {
    ($name:ident $(, $tip:expr)?) => {
static $name: Scene = Scene {
        items: &[
        Item::Group("ESFERA"),
        int!(
            "zonas",
            sphere_rings,
            r::SPHERE_RINGS,
            "Zonas en que se reparte la esfera: cada una representa una banda, barajadas al azar."
        ),
        SPHERE_DENSITY,
        SPHERE_SPEED,
        SENSITIVITY,
        Item::Row(Row {
            label: "barajar zonas",
            key: "sphere_shuffle",
            kind: Kind::Bump(|v| &mut v.sphere_shuffle),
            desc: "Reparte de nuevo las zonas y sus bandas al azar.",
            when: None,
        }),
        Item::Group("DEFORMACIÓN"),
        f!(
            "hinchazón",
            sphere_bulge,
            r::SPHERE_BULGE,
            "Cuánto se levanta cada zona con la energía de su banda: súbela para montañas pronunciadas."
        ),
        $($tip,)?
        POINT_SIZE,
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro de la esfera."),
        Item::Hint(
            "La superficie se reparte en zonas (cada una, una banda) y la red de puntos se estira donde suena cada golpe.",
        ),
    ],
};
    };
}

sphere!(SPHERE_BUBBLE);
sphere!(
    SPHERE_PULSE,
    f!(
        "ancho de punta",
        sphere_tip,
        r::SPHERE_TIP,
        "Ancho de la meseta de la montaña; la falda nace del tamaño del parche y cada nivel se hace más pequeño hacia arriba."
    )
);

static GRAVITY: Scene = Scene {
    items: &[
        Item::Group("ESFERA"),
        f!(
            "radio",
            pull_radius,
            r::PULL_RADIUS,
            "Qué tan grande es la esfera en pantalla (fracción del lado menor de la ventana)."
        ),
        SPHERE_DENSITY,
        SPHERE_SPEED,
        POINT_SIZE,
        SENSITIVITY,
        Item::Group("JALÓN"),
        f!(
            "altura del pico",
            sphere_bulge,
            r::SPHERE_BULGE,
            "Qué tan alto sale cada pico al nacer: súbela para espinas pronunciadas."
        ),
        int!(
            "picos",
            pull_peaks,
            r::PULL_PEAKS,
            "Cuántos picos viven a la vez: cada golpe nace uno, se apilan y el más viejo se apaga."
        ),
        f!(
            "jalón",
            pull_slide,
            r::PULL_SLIDE,
            "Cuánto se desliza la superficie hacia cada pico: el jalón que arruga la red y la hace rebotar como jalea."
        ),
        f!(
            "ancho de punta",
            sphere_tip,
            r::SPHERE_TIP,
            "Qué tan aguda es cada pico: fina como espina o ancha como montaña."
        ),
        choice!(
            "textura",
            pull_texture,
            &["red", "líquida"],
            "Red es la retícula de enlaces y puntos; líquida rellena la superficie como una membrana lisa y brillante."
        ),
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro de la esfera."),
        Item::Hint(
            "Una esfera en una sola pieza que salta en cada golpe: nace un pico al azar, estira la superficie y jala a los puntos cercanos; el más fuerte inclina a la esfera entera.",
        ),
    ],
};

/// Los tres modos del Plenóptico; las barras no tienen grosor de línea.
macro_rules! plenoptic {
    ($name:ident, $hint:literal $(, $width:expr)?) => {
static $name: Scene = Scene {
    items: &[
        Item::Group("ESTILO"),
        $($width,)?
        SENSITIVITY,
        Item::Group("HUMO"),
        f!("estela", fx_trail, r::TRAIL, "El humo: cuánto tarda en apagarse el rastro."),
        Item::Hint(
            $hint,
        ),
    ],
};
    };
}

plenoptic!(
    PLEN_CIRCLES,
    "La paleta cicla como el original (120 s); la velocidad está en Color.",
    LINE_WIDTH
);
plenoptic!(
    PLEN_LINES,
    "Trazos naranja y azul en espejo; el ciclo de color está en Color.",
    LINE_WIDTH
);
plenoptic!(PLEN_BARS, "Barras de espectro espejadas, del centro a las puntas.");

/// Los cuatro atractores comparten forma y cola; cambia su parámetro de caos.
macro_rules! attractor {
    ($name:ident, $group:literal, $label:literal, $field:ident, $range:expr, $desc:literal) => {
        static $name: Scene = Scene {
            items: &[
                Item::Group($group),
                f!(
                    "velocidad",
                    attractor_speed,
                    r::ATTRACTOR_SPEED,
                    "Qué tan rápido se dibuja el atractor."
                ),
                f!($label, $field, $range, $desc),
                Item::Group("COLAS"),
                int!(
                    "trayectorias",
                    attractor_trails,
                    r::ATTRACTOR_TRAILS,
                    "Cuántas colas se tejen en el atractor; cada una lleva su tono."
                ),
                f!(
                    "tamaño",
                    attractor_scale,
                    r::ATTRACTOR_SCALE,
                    "Tamaño del atractor en pantalla."
                ),
                LINE_WIDTH,
                f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro de la línea."),
                Item::Hint("El golpe empuja la trayectoria y los graves estiran el caos."),
            ],
        };
    };
}

attractor!(
    LORENZ,
    "LORENZ · MARIPOSA",
    "rho",
    lorenz_rho,
    r::LORENZ_RHO,
    "Caos de Lorenz: más rho es más revuelto."
);
attractor!(
    ROSSLER,
    "RÖSSLER · CASCADA",
    "c",
    rossler_c,
    r::ROSSLER_C,
    "Caos de Rössler: más c da más cascadas altas."
);
attractor!(
    AIZAWA,
    "AIZAWA · TORO",
    "d",
    aizawa_d,
    r::AIZAWA_D,
    "Giro del toro de Aizawa: más d, más apretado."
);
attractor!(
    THOMAS,
    "THOMAS · GIRO",
    "b",
    thomas_b,
    r::THOMAS_B,
    "Disipación de Thomas: menos b es más caótico."
);

static XMARKS: Scene = Scene {
    items: &[
        Item::Group("X"),
        f!(
            "giro",
            xmarks_spin,
            r::XMARKS_SPIN,
            "Velocidad de giro de la X y del líquido; negativo al revés."
        ),
        f!(3 "amplitud de la onda", xmarks_amplitude, r::XMARKS_AMPLITUDE, "Qué tanto ondulan los brazos de la X con el audio."),
        LINE_WIDTH,
        SENSITIVITY,
        Item::Group("LÍQUIDO"),
        f!(
            "flujo",
            xmarks_zoom,
            r::XMARKS_ZOOM,
            "El empujón del líquido por cuadro; 0 congela el zoom."
        ),
        f!(
            "sparkles",
            xmarks_sparkles,
            r::XMARKS_SPARKLES,
            "Cantidad de cruces dispersas en algunos golpes; 0 las apaga."
        ),
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro que deja la X."),
        Item::Hint("La X solo se dibuja en cada golpe; la estela es el líquido."),
    ],
};

static PARTICLES: Scene = Scene {
    items: &[
        Item::Group("MALLA"),
        int!(
            "rejilla",
            particles_grid,
            r::PARTICLES_GRID,
            "Puntos de la malla en el lado corto; más puntos hasta el tope del motor."
        ),
        f!(
            "tensión",
            particles_tension,
            r::PARTICLES_TENSION,
            "Qué tan fuerte regresa cada punto a su reposo."
        ),
        f!("grosor", particles_size, r::PARTICLES_SIZE, "Tamaño de cada punto."),
        f!(
            "enlaces",
            particles_links,
            r::PARTICLES_LINKS,
            "Líneas tenues entre vecinos; solo con mallas chicas."
        ),
        f!("estela", fx_trail, r::TRAIL, "Qué tan largo es el rastro de la malla."),
        Item::Group("GOLPE"),
        f!(
            "onda de choque",
            particles_shock,
            r::PARTICLES_SHOCK,
            "Fuerza con la que el golpe recorre la malla; 0 la apaga."
        ),
        Item::Hint("Los graves hinchan el centro y el golpe enciende la malla en onda."),
    ],
};

static NIAGARA: Scene = Scene {
    items: &[
        Item::Group("CASCADA"),
        f!(
            "velocidad",
            niagara_speed,
            r::NIAGARA_SPEED,
            "Qué tan rápido viajan las líneas hacia el centro."
        ),
        f!(
            "separación",
            niagara_emit,
            r::NIAGARA_EMIT,
            "Distancia al centro donde nacen las líneas."
        ),
        f!(3 "contracción", niagara_squeeze, r::NIAGARA_SQUEEZE, "Cuánto se juntan por cuadro; menos es más rápido."),
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
        Item::Group("LÍNEAS"),
        int!(
            "escalones",
            niagara_steps,
            r::NIAGARA_STEPS,
            "Tramos de cada línea; más da una forma más fina."
        ),
        f!("grosor", niagara_line, r::NIAGARA_LINE, "Grosor de las líneas que nacen."),
        SENSITIVITY,
        toggle!(
            "Emitir con el volumen, no solo en golpes",
            niagara_continuous,
            "Sin esto, solo nacen líneas en cada beat."
        ),
    ],
};

static WINDMILL: Scene = Scene {
    items: &[
        Item::Group("ASPA"),
        f!(
            "giro",
            windmill_speed,
            r::WINDMILL_SPEED,
            "Velocidad del aspa; negativo gira al revés."
        ),
        f!(3 "ancho de la franja", windmill_width, r::WINDMILL_WIDTH, "Espacio negro entre las aspas; 0 las pega."),
        int!(
            "líneas por borde",
            windmill_edge_lines,
            r::WINDMILL_EDGE_LINES,
            "Cuántas líneas forman cada aspa."
        ),
        f!(3 "separación de líneas dobles", windmill_edge_gap, r::WINDMILL_EDGE_GAP, "Distancia entre las líneas de un aspa."),
        f!(
            "juntar ondas",
            windmill_join,
            r::WINDMILL_JOIN,
            "1 = las dos aspas ondulan juntas, sin abrirse."
        ),
        Item::Group("NUBE"),
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura la nube antes de apagarse."),
        f!(
            "difusión",
            windmill_blur,
            r::WINDMILL_BLUR,
            "Qué tanto se esparce la nube que dejan las aspas."
        ),
        f!(3 "amplitud de la onda", windmill_amplitude, r::WINDMILL_AMPLITUDE, "Qué tanto ondulan las aspas con el audio."),
        SENSITIVITY,
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LIGHT_KEYS;

    /// «Sorpréndeme» deja todo dentro de los rangos válidos.
    #[test]
    fn surprise_stays_in_range() {
        for engine in VisualPreset::all() {
            for seed in 0..20 {
                let mut v = VisualCfg::defaults_for(engine);
                surprise(&mut v, seed);
                let mut clamped = v.clone();
                clamped.clamp();
                assert_eq!(clamped, v, "{engine:?} semilla {seed}");
            }
        }
    }

    /// Cada ajuste propio del motor tiene su control en la pestaña Escena
    /// (salvo el brillo, que va en Luz, y el peso de frecuencias, que va en Reacción), y cada
    /// control apunta a un ajuste que el motor usa.
    #[test]
    fn rows_match_engine_keys() {
        for engine in VisualPreset::all() {
            let scene = scene(engine);
            for row in scene.rows() {
                assert!(engine.uses(row.key), "{engine:?} muestra `{}`", row.key);
            }
            for key in engine.keys() {
                let elsewhere = LIGHT_KEYS.contains(key) || *key == "freq_influence";
                assert!(elsewhere || scene.row(key).is_some(), "{engine:?} no muestra `{key}`");
            }
        }
    }
}
