//! Descripción corta de cada campo de las pestañas comunes: qué cambia en
//! la escena. Los ajustes propios de cada escena traen la suya en
//! [`super::scene`].

/// Texto que explica qué cambia el campo `label`.
pub fn describe(label: &str) -> Option<&'static str> {
    Some(match label {
        // Luz
        "brillo" => "Fuerza del resplandor alrededor de la luz.",
        "umbral" => "Desde qué intensidad brilla; bajo hace brillar todo.",
        "radio del resplandor" => "Qué tan lejos se extiende el resplandor.",
        "exposición" => "Brillo general de la imagen.",
        "contraste" => "Diferencia entre zonas claras y oscuras.",
        "viñeta" => "Oscurece los bordes de la pantalla.",
        // Color
        "ciclo de color" => "Qué tan rápido recorre la paleta.",
        "tono" => "Gira todos los colores en la rueda de color.",
        "saturación" => "Intensidad del color; 0 es blanco y negro.",
        "fuerza del tinte" => "Cuánto tiñe la imagen el color de tinte.",
        "tamaño de la escena" => "Agranda o achica toda la escena.",
        "posición horizontal" => "Mueve la escena a la izquierda o a la derecha.",
        "posición vertical" => "Mueve la escena arriba o abajo.",
        "Reflejar izquierda a derecha" => "La mitad izquierda se copia en espejo a la derecha.",
        "Reflejar arriba a abajo" => "La mitad de arriba se copia en espejo abajo.",
        "velocidad de la escena" => "0 congela la animación; 2 la acelera al doble.",
        // Mosaico
        "Repetir en mosaico" => "Repite la escena en una rejilla de copias tenues.",
        "filas" => "Cuántas filas de copias tiene el mosaico.",
        "solape" => "Cuánto se encima cada copia con la de al lado.",
        "opacidad" => "Qué tan visibles son las copias del mosaico.",
        // Reacción
        "suavizado del movimiento" => "Más suavizado: la figura se mueve más lento y fluido.",
        "suavizado del espectro" => "Más suavizado: las frecuencias cambian más lento.",
        "peso de frecuencias" => "Cuánto influyen graves y agudos en forma y color.",
        "sensibilidad a golpes" => "Qué tan fácil detecta un beat; más es más golpes.",
        // Aleatorio
        "Ir cambiando de escena solo" => "Cambia de escena sola cada cierto tiempo.",
        "tiempo por escena" => "Tiempo en cada escena antes de cambiar.",
        "Cambiar en el golpe" => "Espera al siguiente beat para cambiar (hasta 4 s).",
        "fundido" => "Duración del fundido a negro entre escenas.",
        "Todas, también las que crees después" => "Incluye toda escena nueva automáticamente.",
        // Ventana
        "Seguir a Spotify" => "Pega la ventana junto a la de Spotify.",
        "Siempre visible" => "La ventana queda encima de las demás.",
        "Ocultar controles en pantalla completa" => "El dock se esconde si no mueves el mouse.",
        "Buscar al abrir" => "Busca una versión nueva cada vez que abres Veeet.",
        "opacidad flotante" => "Transparencia de la ventana en modo flotante.",
        "Ignorar clics en modo flotante" => "Los clics pasan a la ventana de abajo.",
        _ => return None,
    })
}
