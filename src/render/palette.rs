/// Alquimia: ciclo cálido-frío continuo (magenta, ámbar, lima, cian,
/// violeta) que se recorre con el tiempo.
pub const ALCHEMY: &[(f32, [f32; 3])] = &[
    (0.00, [1.00, 0.25, 0.65]),
    (0.20, [1.00, 0.62, 0.18]),
    (0.40, [0.62, 1.00, 0.25]),
    (0.60, [0.15, 0.85, 1.00]),
    (0.80, [0.55, 0.30, 1.00]),
    (1.00, [1.00, 0.25, 0.65]),
];

/// Color de 8 bits (sRGB) a `0..1`.
pub fn rgb8(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| v as f32 / 255.0)
}

/// Degradado cíclico a → b → c → a. `t` da la vuelta en 1.
pub fn cycle3(colors: &[[f32; 3]; 3], t: f32) -> [f32; 3] {
    let t = t.rem_euclid(1.0) * 3.0;
    let i = (t as usize).min(2);
    let k = t - i as f32;
    let (a, b) = (colors[i], colors[(i + 1) % 3]);
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

/// Los tres colores personalizados del preset, si el modo es `Custom`.
pub fn custom(cfg: &crate::visual::VisualCfg) -> Option<[[f32; 3]; 3]> {
    (cfg.color_mode == crate::visual::ColorMode::Custom)
        .then(|| [rgb8(cfg.color_a), rgb8(cfg.color_b), rgb8(cfg.color_c)])
}

/// Interpola linealmente una tabla de paradas `(t, rgb)` ordenada por `t`.
/// `t` se recorta a `[0, 1]`.
pub fn sample(stops: &[(f32, [f32; 3])], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    let mut prev = stops[0];
    for &next in &stops[1..] {
        if t <= next.0 {
            let span = (next.0 - prev.0).max(1e-6);
            let k = (t - prev.0) / span;
            return [
                prev.1[0] + (next.1[0] - prev.1[0]) * k,
                prev.1[1] + (next.1[1] - prev.1[1]) * k,
                prev.1[2] + (next.1[2] - prev.1[2]) * k,
            ];
        }
        prev = next;
    }
    stops[stops.len() - 1].1
}

/// Color en `t` de los colores personalizados (si los hay) o de la paleta
/// de Alquimia, que es la propia de casi todas las escenas.
pub fn paint(custom: &Option<[[f32; 3]; 3]>, t: f32) -> [f32; 3] {
    match custom {
        Some(colors) => cycle3(colors, t),
        None => sample(ALCHEMY, t.rem_euclid(1.0)),
    }
}

/// Canal sRGB (0..1) a lineal.
pub fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}
