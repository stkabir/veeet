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
    /// Vista previa de la imagen de la escena y botón para elegir otra.
    Image,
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
            Kind::Toggle(_) | Kind::Choice(..) | Kind::Bump(_) | Kind::Image => {}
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
        P::Tunnel => &TUNNEL,
        P::Terrain => &TERRAIN,
        P::Fireworks => &FIREWORKS,
        P::Galaxy => &GALAXY,
        P::Cymatics => &CYMATICS,
        P::Metaballs => &METABALLS,
        P::Aurora => &AURORA,
        P::Fractal => &FRACTAL,
        P::Ink => &INK,
        P::Silk => &SILK,
        P::Shapes => &SHAPES,
        P::Flock => &FLOCK,
        P::Spectrum => &SPECTRUM,
        P::Spirograph => &SPIROGRAPH,
        P::Bolts => &BOLTS,
        P::Pipes => &PIPES,
        P::StayTrue => &STAYTRUE,
        P::Image => &IMAGE,
        P::Flames => &FLAMES,
        P::Leds => &LEDS,
        P::Honeycomb => &HONEYCOMB,
        P::PlenSpiral => &PLEN_SPIRAL,
        P::PlenFlower => &PLEN_FLOWER,
        P::PlenFountain => &PLEN_FOUNTAIN,
        P::MeshBubble => &MESH_BUBBLE,
        P::MeshPulse => &MESH_PULSE,
        P::MeshSheet => &MESH_SHEET,
        P::MeshShapes => &MESH_SHAPES,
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
const SPHERE_DENSITY: Item =
    f!("densidad", sphere_density, r::SPHERE_DENSITY, "Cuántas partículas forman la esfera.");
const SPHERE_SPEED: Item = f!(
    "giro",
    sphere_speed,
    r::SPHERE_SPEED,
    "Velocidad del giro de la esfera; negativo al revés."
);
const PLEN_SPIN: Item =
    f!("giro", plen_spin, r::PLEN_SPIN, "Velocidad del giro y del humo; negativo al revés.");
const POINT_SIZE: Item =
    f!("grosor", particles_size, r::PARTICLES_SIZE, "Tamaño de cada partícula de la esfera.");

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
        f!(
            "tinta",
            ambience_ink,
            r::AMBIENCE_INK,
            "Cuánto se enrolla el gas en remolinos, como tinta en agua; 0 lo quita."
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

const NEEDS_SPIKES: When =
    When { ok: |v| v.corona_shape == 1, why: "Solo en la forma espigas: el sol no usa líneas." };

static CORONA: Scene = Scene {
    items: &[
        Item::Group("RAYOS"),
        choice!(
            "forma",
            corona_shape,
            &["sol", "espigas"],
            "Sol son rayos triangulares con núcleo; espigas son líneas finas que giran más rápido con los graves."
        ),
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
        f!("grosor", line_width, r::LINE_WIDTH, "Grosor de las espigas.", NEEDS_SPIKES),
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

/// La esfera en burbuja y en pulso: solo el pulso lanza chorros con punta.
macro_rules! sphere {
    ($name:ident, $hint:literal $(, $tip:expr)?) => {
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
            $hint,
        ),
    ],
};
    };
}

sphere!(
    SPHERE_BUBBLE,
    "Hilos de luz que corren por una burbuja; cada zona se hincha con su banda y el golpe la salpica y manda una ola."
);
sphere!(
    SPHERE_PULSE,
    "Un corazón de partículas: cada golpe las avienta desde el centro y la esfera las jala de vuelta.",
    f!("ancho de punta", sphere_tip, r::SPHERE_TIP, "Ancho de la punta de cada chorro.")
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
            "Qué tan lejos de la esfera nace cada pico."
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
            "Con cuánta fuerza atrae cada pico a las partículas."
        ),
        f!(
            "ancho de punta",
            sphere_tip,
            r::SPHERE_TIP,
            "Cuánta superficie se desprende hacia cada pico: un hilo o medio lado."
        ),
        choice!(
            "textura",
            pull_texture,
            &["partículas", "líquida"],
            "Partículas sueltas que orbitan cada pico, o una membrana lisa y brillante."
        ),
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro de la esfera."),
        Item::Hint(
            "Cada golpe abre un pico de gravedad: arranca partículas, las hace orbitar y al apagarse las deja caer de regreso.",
        ),
    ],
};

/// Las escenas del Plenóptico: comparten el humo y cada una suma lo suyo. Las
/// barras no tienen grosor de línea.
macro_rules! plenoptic {
    ($name:ident, $hint:literal $(, $own:expr)*) => {
static $name: Scene = Scene {
    items: &[
        Item::Group("ESTILO"),
        $($own,)*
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
plenoptic!(
    PLEN_SPIRAL,
    "La onda se enrolla y el humo entra al centro; de vez en cuando un golpe cambia el sentido.",
    int!("vueltas", plen_turns, r::PLEN_TURNS, "Cuántas vueltas da cada brazo de la espiral."),
    PLEN_SPIN,
    LINE_WIDTH
);
plenoptic!(
    PLEN_FLOWER,
    "Los graves abren los pétalos y el humo sale hacia afuera.",
    int!("pétalos", plen_petals, r::PLEN_PETALS, "Cuántos pétalos tiene cada corona."),
    PLEN_SPIN,
    LINE_WIDTH
);
plenoptic!(
    PLEN_FOUNTAIN,
    "Cada chorro sube con su banda: graves al centro, agudos a los lados.",
    int!("chorros", plen_jets, r::PLEN_JETS, "Cuántos chorros caen a cada lado."),
    f!("altura", plen_height, r::PLEN_HEIGHT, "Qué tan alto suben los chorros."),
    LINE_WIDTH
);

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
            "Puntos de la malla en el lado corto; con enlaces topa antes que sin ellos."
        ),
        f!(
            "inclinación",
            particles_tilt,
            r::PARTICLES_TILT,
            "0 la ve de frente y 1 casi acostada."
        ),
        f!("grosor", particles_size, r::PARTICLES_SIZE, "Tamaño de cada punto y sus enlaces."),
        f!(
            "enlaces",
            particles_links,
            r::PARTICLES_LINKS,
            "Líneas entre vecinos; en 0 quedan solo puntos y caben más."
        ),
        f!("estela", fx_trail, r::TRAIL, "Qué tan largo es el rastro de la malla."),
        Item::Group("OLAS"),
        f!(
            "golpe",
            particles_shock,
            r::PARTICLES_SHOCK,
            "Qué tan fuerte empuja la malla cada beat; 0 lo apaga."
        ),
        f!(
            "tensión",
            particles_tension,
            r::PARTICLES_TENSION,
            "Más tensa se calma antes; floja deja olas largas."
        ),
        SENSITIVITY,
        Item::Hint("Cada golpe cae en un punto distinto; las notas la hacen vibrar."),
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
        f!(
            "tinta",
            windmill_ink,
            r::WINDMILL_INK,
            "Cuánto se enrolla la nube en remolinos, como tinta en agua; 0 lo quita."
        ),
        f!(3 "amplitud de la onda", windmill_amplitude, r::WINDMILL_AMPLITUDE, "Qué tanto ondulan las aspas con el audio."),
        SENSITIVITY,
    ],
};

static TUNNEL: Scene = Scene {
    items: &[
        Item::Group("VUELO"),
        f!(
            "velocidad",
            tunnel_speed,
            r::TUNNEL_SPEED,
            "Qué tan rápido avanzas; los graves y los golpes aceleran."
        ),
        int!(
            "lados",
            tunnel_sides,
            r::TUNNEL_SIDES,
            "Lados de cada anillo: 4 es cuadrado, 6 hexágono y muchos lo hacen redondo."
        ),
        f!("curvas", tunnel_curve, r::TUNNEL_CURVE, "Qué tanto serpentea el camino; 0 es recto."),
        LINE_WIDTH,
        SENSITIVITY,
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
    ],
};

static TERRAIN: Scene = Scene {
    items: &[
        Item::Group("VALLE"),
        f!("velocidad", terrain_speed, r::TERRAIN_SPEED, "Qué tan rápido avanzas por el valle."),
        f!(
            "altura",
            terrain_height,
            r::TERRAIN_HEIGHT,
            "Qué tan altas son las montañas que levanta el espectro."
        ),
        toggle!(
            "Sol en el horizonte",
            terrain_sun,
            "Muestra el sol a rayas que late con los graves."
        ),
        LINE_WIDTH,
        SENSITIVITY,
    ],
};

static FIREWORKS: Scene = Scene {
    items: &[
        Item::Group("ESTALLIDOS"),
        int!(
            "chispas",
            fireworks_sparks,
            r::FIREWORKS_SPARKS,
            "Cuántas chispas suelta cada estallido."
        ),
        f!(
            "tamaño",
            fireworks_size,
            r::FIREWORKS_SIZE,
            "Qué tan lejos llegan las chispas; el golpe más fuerte abre más."
        ),
        f!(
            "gravedad",
            fireworks_gravity,
            r::FIREWORKS_GRAVITY,
            "Qué tan rápido caen las chispas; 0 las deja flotando."
        ),
        f!(
            "tamaño del punto",
            particles_size,
            r::PARTICLES_SIZE,
            "Qué tan grande es cada punto de luz."
        ),
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
    ],
};

static GALAXY: Scene = Scene {
    items: &[
        Item::Group("GALAXIA"),
        int!("estrellas", galaxy_stars, r::GALAXY_STARS, "Cuántas estrellas forman la galaxia."),
        int!("brazos", galaxy_arms, r::GALAXY_ARMS, "Cuántos brazos tiene la espiral."),
        f!(
            "enrollado",
            galaxy_twist,
            r::GALAXY_TWIST,
            "Qué tan enrollados van los brazos; 0 los deja rectos."
        ),
        f!("giro", galaxy_speed, r::GALAXY_SPEED, "Velocidad de giro; negativo al revés."),
        f!("inclinación", galaxy_tilt, r::GALAXY_TILT, "0 la ve de canto y 1 de frente."),
        f!(
            "tamaño del punto",
            particles_size,
            r::PARTICLES_SIZE,
            "Qué tan grande es cada punto de luz."
        ),
        SENSITIVITY,
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
    ],
};

static CYMATICS: Scene = Scene {
    items: &[
        Item::Group("PLACA"),
        choice!(
            "cambio",
            cymatics_mode,
            &["figuras", "al azar", "continuo"],
            "Figuras: 14 clásicas según la nota. Al azar: cada golpe arma una nueva. Continuo: la forma cambia sin parar con las notas."
        ),
        int!(
            "granos",
            cymatics_grains,
            r::CYMATICS_GRAINS,
            "Cuántos granos de arena hay en la placa."
        ),
        f!(
            "detalle",
            cymatics_detail,
            r::CYMATICS_DETAIL,
            "Más detalle hace figuras más finas y repetidas."
        ),
        f!(
            "vibración",
            cymatics_shake,
            r::CYMATICS_SHAKE,
            "Cuánto salta la arena con el volumen y los golpes."
        ),
        f!(
            "tamaño del punto",
            particles_size,
            r::PARTICLES_SIZE,
            "Qué tan grande es cada punto de luz."
        ),
        SENSITIVITY,
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
    ],
};

static METABALLS: Scene = Scene {
    items: &[
        Item::Group("GOTAS"),
        int!(
            "gotas",
            metaballs_count,
            r::METABALLS_COUNT,
            "Cuántas gotas hay; cada una sigue una banda."
        ),
        f!(
            "tamaño",
            metaballs_size,
            r::METABALLS_SIZE,
            "Qué tan grandes son; más grandes se funden más."
        ),
        f!("velocidad", metaballs_speed, r::METABALLS_SPEED, "Qué tan rápido flotan."),
        SENSITIVITY,
    ],
};

static AURORA: Scene = Scene {
    items: &[
        Item::Group("CORTINAS"),
        f!("velocidad", aurora_speed, r::AURORA_SPEED, "Qué tan rápido ondulan las cortinas."),
        f!("altura", aurora_height, r::AURORA_HEIGHT, "Qué tan alto suben los rayos."),
        int!(
            "cortinas",
            aurora_curtains,
            r::AURORA_CURTAINS,
            "Cuántas cortinas de luz hay, una detrás de otra."
        ),
        SENSITIVITY,
    ],
};

static FRACTAL: Scene = Scene {
    items: &[
        Item::Group("FIGURA"),
        f!("velocidad", fractal_speed, r::FRACTAL_SPEED, "Qué tan rápido se transforma la figura."),
        f!(
            "zoom",
            fractal_zoom,
            r::FRACTAL_ZOOM,
            "Qué tan cerca se ve; el golpe acerca un poco más."
        ),
        int!(
            "detalle",
            fractal_detail,
            r::FRACTAL_DETAIL,
            "Más detalle dibuja hilos más finos y pide más a la tarjeta gráfica."
        ),
        SENSITIVITY,
    ],
};

static INK: Scene = Scene {
    items: &[
        Item::Group("FLUIDO"),
        f!("corriente", ink_flow, r::INK_FLOW, "Qué tan rápido se mueve el fluido."),
        f!(
            "remolinos",
            ink_swirl,
            r::INK_SWIRL,
            "Qué tanto se enrolla la tinta; el golpe los aviva."
        ),
        int!(
            "chorros",
            ink_jets,
            r::INK_JETS,
            "Cuántos chorros sueltan tinta; cada uno sigue un grupo de bandas."
        ),
        SENSITIVITY,
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
    ],
};

static SILK: Scene = Scene {
    items: &[
        Item::Group("HILOS"),
        int!("hilos", silk_threads, r::SILK_THREADS, "Cuántos hilos de luz hay."),
        f!("velocidad", silk_speed, r::SILK_SPEED, "Qué tan rápido corren."),
        f!("curvas", silk_curl, r::SILK_CURL, "Más hace corrientes chicas y cerradas."),
        f!(
            "estallido",
            silk_burst,
            r::SILK_BURST,
            "Con cuánta fuerza los revienta cada golpe; 0 lo apaga."
        ),
        f!("grosor", particles_size, r::PARTICLES_SIZE, "Grosor de cada hilo."),
        SENSITIVITY,
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
    ],
};

static SHAPES: Scene = Scene {
    items: &[
        Item::Group("FIGURA"),
        int!("puntos", shapes_points, r::SHAPES_POINTS, "Cuántos puntos arman la figura."),
        f!("giro", shapes_spin, r::SHAPES_SPIN, "Velocidad de giro; negativo al revés."),
        f!(@ "tiempo por figura", shapes_hold, r::SHAPES_HOLD, fmt_secs,
            "Lo mínimo que dura cada figura; cambia en el golpe siguiente."),
        f!(
            "dispersión",
            shapes_scatter,
            r::SHAPES_SCATTER,
            "Qué tan lejos vuelan los puntos al cambiar de figura."
        ),
        f!(
            "tamaño del punto",
            particles_size,
            r::PARTICLES_SIZE,
            "Qué tan grande es cada punto de luz."
        ),
        SENSITIVITY,
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
    ],
};

static FLOCK: Scene = Scene {
    items: &[
        Item::Group("PARVADA"),
        int!("pájaros", flock_birds, r::FLOCK_BIRDS, "Cuántos pájaros vuelan."),
        f!("velocidad", flock_speed, r::FLOCK_SPEED, "Qué tan rápido vuelan; los graves aceleran."),
        f!(
            "unión",
            flock_cohesion,
            r::FLOCK_COHESION,
            "Qué tan junta vuela la parvada; el volumen la junta más."
        ),
        f!(
            "susto",
            flock_scare,
            r::FLOCK_SCARE,
            "Con cuánta fuerza los espanta cada golpe; 0 lo apaga."
        ),
        f!("tamaño", particles_size, r::PARTICLES_SIZE, "Qué tan grande es cada pájaro."),
        SENSITIVITY,
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
    ],
};

const BARS_OR_DOTS: When =
    When { ok: |v| v.spectrum_shape < 2, why: "La separación es para barras y puntos." };
const LINE_OR_FILL: When =
    When { ok: |v| v.spectrum_shape >= 2, why: "El grosor es para línea y relleno." };
const IN_CIRCLE: When =
    When { ok: |v| v.spectrum_layout == 2, why: "El giro es para el acomodo en círculo." };
const OUTLINED: When =
    When { ok: |v| matches!(v.staytrue_style, 2 | 3), why: "El grosor es para contorno y ondas." };

static SPECTRUM: Scene = Scene {
    items: &[
        Item::Group("FORMA"),
        choice!(
            "forma",
            spectrum_shape,
            &["barras", "puntos", "línea", "relleno"],
            "Cómo se dibuja cada banda."
        ),
        choice!(
            "acomodo",
            spectrum_layout,
            &["recta", "al centro", "círculo"],
            "En recta van de graves a agudos; al centro y en círculo se repiten en espejo."
        ),
        int!("cantidad", spectrum_bars, r::SPECTRUM_BARS, "Cuántas bandas se dibujan."),
        f!("alto", spectrum_height, r::SPECTRUM_HEIGHT, "Qué tan alto llega una banda al máximo."),
        f!(
            "separación",
            spectrum_gap,
            r::SPECTRUM_GAP,
            "Hueco entre barras o puntos.",
            BARS_OR_DOTS
        ),
        f!("grosor", line_width, r::LINE_WIDTH, "Grosor de la línea.", LINE_OR_FILL),
        toggle!("Espejo", spectrum_mirror, "Dibuja las bandas también hacia el otro lado."),
        Item::Group("MOVIMIENTO"),
        toggle!(
            "Picos que caen",
            spectrum_peaks,
            "Marca lo más alto que llegó cada banda y lo deja caer despacio."
        ),
        f!(
            "giro",
            spectrum_spin,
            r::SPECTRUM_SPIN,
            "Velocidad de giro del círculo; negativo al revés.",
            IN_CIRCLE
        ),
        SENSITIVITY,
    ],
};

static LEDS: Scene = Scene {
    items: &[
        Item::Group("APARATO"),
        int!("columnas", spectrum_bars, r::SPECTRUM_BARS, "Cuántas bandas se dibujan."),
        int!("segmentos", leds_rows, r::LEDS_ROWS, "Cuántas luces tiene cada columna."),
        f!("alto", spectrum_height, r::SPECTRUM_HEIGHT, "Qué tan alto es el ecualizador."),
        f!("separación", spectrum_gap, r::SPECTRUM_GAP, "Hueco entre una luz y otra."),
        Item::Group("MOVIMIENTO"),
        toggle!(
            "Picos que caen",
            spectrum_peaks,
            "Deja prendida la luz más alta que tocó cada banda y la baja despacio."
        ),
        SENSITIVITY,
        Item::Hint(
            "Con colores propios: el primero abajo, el segundo en medio y el tercero arriba.",
        ),
    ],
};

static FLAMES: Scene = Scene {
    items: &[
        Item::Group("LLAMAS"),
        int!("cantidad", spectrum_bars, r::SPECTRUM_BARS, "Cuántas llamas hay, una por banda."),
        f!("alto", spectrum_height, r::SPECTRUM_HEIGHT, "Qué tan alto llega una llama al máximo."),
        f!("ondulación", flames_sway, r::FLAMES_SWAY, "Cuánto se doblan las llamas y su estela."),
        SENSITIVITY,
        Item::Group("AIRE"),
        f!("subida", flames_rise, r::FLAMES_RISE, "Qué tan rápido sube el fuego que se desprende."),
        f!("estela", fx_trail, r::TRAIL, "Cuánto tarda en apagarse lo que sube."),
        f!("chispas", flames_sparks, r::FLAMES_SPARKS, "Cuántas suelta cada golpe; 0 las quita."),
    ],
};

static HONEYCOMB: Scene = Scene {
    items: &[
        Item::Group("PANAL"),
        int!(
            "vueltas",
            honeycomb_rings,
            r::HONEYCOMB_RINGS,
            "Cuántas vueltas de columnas rodean a la del centro."
        ),
        f!("alto", spectrum_height, r::SPECTRUM_HEIGHT, "Qué tan alto sube una columna al máximo."),
        f!("separación", spectrum_gap, r::SPECTRUM_GAP, "Hueco entre columnas."),
        f!(
            "inclinación",
            honeycomb_tilt,
            r::HONEYCOMB_TILT,
            "Desde dónde se ve: 0 casi de lado, 1 casi desde arriba."
        ),
        Item::Group("MOVIMIENTO"),
        f!(
            "giro",
            honeycomb_spin,
            r::HONEYCOMB_SPIN,
            "Velocidad de giro del panal; negativo al revés."
        ),
        f!(
            "ola",
            honeycomb_wave,
            r::HONEYCOMB_WAVE,
            "Alto de la ola que manda cada golpe; 0 la quita."
        ),
        SENSITIVITY,
    ],
};

static SPIROGRAPH: Scene = Scene {
    items: &[
        Item::Group("FIGURA"),
        choice!(
            "figura",
            spirograph_figure,
            &["engranes", "péndulos"],
            "Engranes: un círculo que rueda dentro de otro. Péndulos: curvas que se bordan entre sí."
        ),
        int!("pétalos", spirograph_petals, r::SPIROGRAPH_PETALS, "Cuántas puntas tiene la figura."),
        f!(
            "proporción",
            spirograph_ratio,
            r::SPIROGRAPH_RATIO,
            "Qué tan abiertas son las puntas; más alto las vuelve rizos."
        ),
        f!(
            "desfase",
            spirograph_offset,
            r::SPIROGRAPH_OFFSET,
            "Separación entre un trazo y el siguiente; 0 deja uno solo."
        ),
        LINE_WIDTH,
        Item::Group("MOVIMIENTO"),
        f!(
            "velocidad",
            spirograph_speed,
            r::SPIROGRAPH_SPEED,
            "Qué tan rápido corre la punta que dibuja."
        ),
        toggle!(
            "Cambiar con el golpe",
            spirograph_change,
            "El golpe la transforma en otra figura parecida."
        ),
        SENSITIVITY,
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
    ],
};

static BOLTS: Scene = Scene {
    items: &[
        Item::Group("RAYOS"),
        choice!(
            "origen",
            bolts_origin,
            &["arriba", "centro", "lados"],
            "De dónde salen los rayos."
        ),
        int!("ramas", bolts_branches, r::BOLTS_BRANCHES, "Cuántas ramas saca cada rayo."),
        f!("quiebre", bolts_jag, r::BOLTS_JAG, "Qué tan quebrado va el camino."),
        f!(@ "duración", bolts_life, r::BOLTS_LIFE, fmt_secs, "Cuánto tarda en apagarse."),
        f!(
            "chispas",
            bolts_sparks,
            r::BOLTS_SPARKS,
            "Cuántas chispas sueltan; los agudos sacan más."
        ),
        LINE_WIDTH,
        SENSITIVITY,
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
    ],
};

static PIPES: Scene = Scene {
    items: &[
        Item::Group("TUBOS"),
        int!("tubos", pipes_count, r::PIPES_COUNT, "Cuántos crecen a la vez."),
        f!("grosor", pipes_size, r::PIPES_SIZE, "Qué tan gruesos son."),
        choice!(
            "uniones",
            pipes_joints,
            &["codos", "esferas", "mixtas"],
            "Qué lleva cada vuelta: un codo, una esfera o de las dos."
        ),
        f!(
            "llenado",
            pipes_fill,
            r::PIPES_FILL,
            "Qué tanto se llena el laberinto antes de volver a empezar."
        ),
        Item::Group("MOVIMIENTO"),
        f!(
            "velocidad",
            pipes_speed,
            r::PIPES_SPEED,
            "Qué tan rápido crecen; los golpes los empujan."
        ),
        f!(
            "giro",
            pipes_spin,
            r::PIPES_SPIN,
            "Velocidad con la que gira la cámara; negativo al revés."
        ),
        SENSITIVITY,
    ],
};

static STAYTRUE: Scene = Scene {
    items: &[
        Item::Group("LOGO"),
        choice!(
            "estilo",
            staytrue_style,
            &["logo", "barras", "contorno", "ondas", "partículas"],
            "Entero, con barras del espectro, con contornos que crecen adentro como una gota en el agua, con ondas que salen de su orilla o hecho de puntos."
        ),
        f!("tamaño", staytrue_size, r::STAYTRUE_SIZE, "Qué tan grande es el logo."),
        f!(
            "golpe",
            staytrue_flap,
            r::STAYTRUE_FLAP,
            "Cuánto se abre la cuña y se separan las tablas con cada golpe; en contorno y ondas, también cuánto se enciende la ola."
        ),
        f!("grosor", line_width, r::LINE_WIDTH, "Grosor de las líneas.", OUTLINED),
        Item::Group("ONDAS"),
        f!(
            "fuerza",
            staytrue_waves,
            r::STAYTRUE_WAVES,
            "Cuánto se marcan las ondas que salen del logo; 0 las apaga."
        ),
        f!(
            "velocidad",
            staytrue_speed,
            r::STAYTRUE_SPEED,
            "Qué tan rápido viajan hacia la orilla."
        ),
        SENSITIVITY,
        Item::Hint(
            "Con colores personalizados: el 1 es el lado izquierdo, el 2 el derecho y el 3 la cuña.",
        ),
    ],
};

/// Las mallas: comparten acabado, detalle y grosor; cada una suma lo suyo.
macro_rules! mesh {
    ($name:ident, $hint:literal, $($own:expr),* $(,)?) => {
static $name: Scene = Scene {
    items: &[
        Item::Group("MALLA"),
        choice!(
            "acabado",
            mesh_style,
            &["alambre", "sólida", "facetas"],
            "Alambre: se ve a través. Sólida: lo de enfrente tapa lo de atrás. Facetas: caras con luz."
        ),
        int!("detalle", mesh_detail, r::MESH_DETAIL, "Qué tan fina es la malla."),
        LINE_WIDTH,
        SENSITIVITY,
        $($own,)*
        Item::Hint($hint),
    ],
};
    };
}

const MESH_ZONES: Item = int!(
    "zonas",
    sphere_rings,
    r::SPHERE_RINGS,
    "En cuántas zonas se reparte la malla; a cada una la mueve una banda."
);
const MESH_BULGE: Item =
    f!("hinchazón", sphere_bulge, r::SPHERE_BULGE, "Cuánto se levanta cada zona con su banda.");
const MESH_SPIN: Item =
    f!("giro", sphere_speed, r::SPHERE_SPEED, "Velocidad de giro; negativo al revés.");
const MESH_SHUFFLE: Item = Item::Row(Row {
    label: "barajar zonas",
    key: "sphere_shuffle",
    kind: Kind::Bump(|v| &mut v.sphere_shuffle),
    desc: "Reparte de nuevo las zonas y sus bandas al azar.",
    when: None,
});

mesh!(
    MESH_BUBBLE,
    "Cada golpe jala un punto y la ola recorre toda la esfera.",
    Item::Group("MOVIMIENTO"),
    MESH_SPIN,
    MESH_ZONES,
    MESH_BULGE,
    MESH_SHUFFLE,
);
mesh!(
    MESH_PULSE,
    "El golpe avienta los paneles y deja ver el corazón. El detalle topa en 16.",
    Item::Group("MOVIMIENTO"),
    MESH_SPIN,
    MESH_ZONES,
    MESH_BULGE,
    f!("ancho de punta", sphere_tip, r::SPHERE_TIP, "Ancho de la punta de cada montaña."),
    MESH_SHUFFLE,
);
mesh!(
    MESH_SHEET,
    "Cada golpe estalla en un punto distinto; las notas son pesos que jalan las líneas.",
    f!("inclinación", particles_tilt, r::PARTICLES_TILT, "0 la ve de frente y 1 casi acostada."),
    Item::Group("ESTIRÓN"),
    f!(
        "golpe",
        particles_shock,
        r::PARTICLES_SHOCK,
        "Con cuánta fuerza la abre cada golpe; 0 lo apaga."
    ),
    f!(
        "tensión",
        particles_tension,
        r::PARTICLES_TENSION,
        "Más tensa se calma antes; floja se estira más."
    ),
);
mesh!(
    MESH_SHAPES,
    "Esfera, dona, cubo, nudo, diamante, disco, cinta y estrella, con la misma malla.",
    Item::Group("FIGURA"),
    f!("giro", shapes_spin, r::SHAPES_SPIN, "Velocidad de giro; negativo al revés."),
    f!(@ "tiempo por figura", shapes_hold, r::SHAPES_HOLD, fmt_secs,
        "Lo mínimo que dura cada figura; cambia en el golpe siguiente."),
    f!(
        "sacudida",
        shapes_scatter,
        r::SHAPES_SCATTER,
        "Cuánto se infla y se retuerce al cambiar de figura."
    ),
);

static IMAGE: Scene = Scene {
    items: &[
        Item::Group("IMAGEN"),
        Item::Row(Row {
            label: "imagen",
            key: "image",
            kind: Kind::Image,
            desc: "Elige un PNG, JPG o WebP, o suéltalo en la ventana. Se guarda dentro de la escena.",
            when: None,
        }),
        int!(
            "puntos",
            image_points,
            r::IMAGE_POINTS,
            "Cuántos puntos la forman; más puntos, más detalle."
        ),
        f!("tamaño", image_size, r::IMAGE_SIZE, "Qué tan grande se ve."),
        f!(
            "tamaño del punto",
            particles_size,
            r::PARTICLES_SIZE,
            "Qué tan grande es cada punto de luz."
        ),
        choice!(
            "colores",
            image_colors,
            &["de la imagen", "paleta"],
            "Los de la imagen, o la paleta de la pestaña Color."
        ),
        Item::Group("MOVIMIENTO"),
        choice!(
            "efecto",
            image_effect,
            &["onda", "explosión", "profundidad"],
            "Onda: la recorren anillos de sonido. Explosión: cada golpe la rompe. Profundidad: lo claro sale hacia ti."
        ),
        f!("dispersión", image_scatter, r::IMAGE_SCATTER, "Qué tan lejos se mueven los puntos."),
        SENSITIVITY,
        f!("estela", fx_trail, r::TRAIL, "Cuánto dura el rastro antes de apagarse."),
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
