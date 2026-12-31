//! Lleva lo que entrega la tarjeta de sonido a mono de 48 kHz.

/// Mezcla a mono y cambia la tasa por interpolación lineal. Conserva la
/// posición entre bloques para que no se oigan (ni se vean) los cortes.
pub struct ToMono {
    channels: usize,
    /// Muestras de entrada por cada muestra de salida.
    step: f64,
    /// Posición de la próxima salida, contada desde `previous`.
    position: f64,
    previous: Option<f32>,
}

impl ToMono {
    pub fn new(channels: u16, input_rate: u32, output_rate: u32) -> Self {
        Self {
            channels: usize::from(channels.max(1)),
            step: f64::from(input_rate.max(1)) / f64::from(output_rate.max(1)),
            position: 0.0,
            previous: None,
        }
    }

    /// Agrega a `out` el bloque `input`, con los canales intercalados.
    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        // La mezcla estéreo va en los dos primeros canales: promediar los de
        // una salida 7.1 casi vacía dejaría la señal muy baja.
        let used = self.channels.min(2);
        for frame in input.chunks_exact(self.channels) {
            let sample = frame[..used].iter().sum::<f32>() / used as f32;
            let sample = if sample.is_finite() { sample } else { 0.0 };
            let Some(previous) = self.previous.replace(sample) else {
                continue;
            };
            while self.position < 1.0 {
                out.push(previous + (sample - previous) * self.position as f32);
                self.position += self.step;
            }
            self.position -= 1.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(rate: u32, hz: f32, frames: usize) -> Vec<f32> {
        (0..frames).map(|i| (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin()).collect()
    }

    /// Cruces por cero hacia arriba: los ciclos que trae la señal.
    fn cycles(samples: &[f32]) -> usize {
        samples.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
    }

    #[test]
    fn a_la_misma_tasa_no_cambia_la_senal() {
        let input = sine(48_000, 440.0, 4800);
        let mut out = Vec::new();
        ToMono::new(1, 48_000, 48_000).push(&input, &mut out);
        // La última muestra espera a la siguiente.
        assert_eq!(out, input[..input.len() - 1]);
    }

    #[test]
    fn conserva_duracion_y_tono_al_cambiar_la_tasa() {
        for rate in [44_100, 96_000, 192_000, 16_000] {
            let mut out = Vec::new();
            ToMono::new(1, rate, 48_000).push(&sine(rate, 440.0, rate as usize), &mut out);
            assert!(out.len().abs_diff(48_000) <= 4, "{rate}: {}", out.len());
            assert!(cycles(&out).abs_diff(440) <= 1, "{rate}: {}", cycles(&out));
        }
    }

    #[test]
    fn el_tamano_de_los_bloques_no_cambia_el_resultado() {
        let input = sine(44_100, 1000.0, 10_000);
        let mut whole = Vec::new();
        ToMono::new(1, 44_100, 48_000).push(&input, &mut whole);
        let mut parts = Vec::new();
        let mut resampler = ToMono::new(1, 44_100, 48_000);
        for block in input.chunks(333) {
            resampler.push(block, &mut parts);
        }
        assert_eq!(whole, parts);
    }

    #[test]
    fn mezcla_los_dos_primeros_canales() {
        let mut out = Vec::new();
        ToMono::new(2, 48_000, 48_000).push(&[1.0, 0.0, 0.5, 0.5, 0.0, 0.0], &mut out);
        assert_eq!(out, [0.5, 0.5]);
        // 7.1 con música solo en los frontales.
        let mut frame = [0.0; 8];
        frame[0] = 0.8;
        frame[1] = 0.8;
        let mut out = Vec::new();
        ToMono::new(8, 48_000, 48_000).push(&[frame, frame].concat(), &mut out);
        assert_eq!(out, [0.8]);
    }
}
