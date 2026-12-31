//! Mac y Linux: todo lo que suena en la salida por defecto, con cpal.
//!
//! En Mac, abrir una salida como entrada crea una derivación del audio del
//! sistema (macOS 14.6 o posterior). En Linux se graba el «monitor» de la
//! salida, que ofrecen PulseAudio y PipeWire.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, ErrorKind, Host, StreamConfig};

use super::super::resample::ToMono;
use super::{AudioShared, CaptureState, SAMPLE_RATE, lock, set_state};
use crate::config::AudioCfg;

const MIN_BACKOFF: Duration = Duration::from_millis(400);
const MAX_BACKOFF: Duration = Duration::from_secs(3);
/// Cada cuánto se revisa si el usuario cambió la salida por defecto.
const DEVICE_CHECK: Duration = Duration::from_secs(1);
/// Silencio absoluto desde el arranque antes de hablar del permiso.
const MUTE_AFTER: Duration = Duration::from_secs(6);

pub(super) fn capture_thread(
    shared: Arc<Mutex<AudioShared>>,
    stop: Arc<AtomicBool>,
    _cfg: AudioCfg,
) {
    let mut backoff = MIN_BACKOFF;
    // Ya llegó algún sonido: el permiso está dado.
    let heard = Arc::new(AtomicBool::new(false));
    while !stop.load(Ordering::Relaxed) {
        let started = Instant::now();
        match listen(&shared, &stop, &heard) {
            // Cambió la salida: se abre la nueva sin esperar.
            Ok(()) => {
                backoff = MIN_BACKOFF;
                continue;
            }
            Err(err) => {
                log::warn!("Captura interrumpida: {err:#}");
                set_state(&shared, CaptureState::Error(format!("{err:#}")));
                backoff = if started.elapsed() > Duration::from_secs(5) {
                    MIN_BACKOFF
                } else {
                    (backoff * 2).min(MAX_BACKOFF)
                };
            }
        }
        let until = Instant::now() + backoff;
        while Instant::now() < until && !stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Escucha hasta que se pida parar o cambie la salida por defecto.
fn listen(
    shared: &Arc<Mutex<AudioShared>>,
    stop: &AtomicBool,
    heard: &Arc<AtomicBool>,
) -> Result<()> {
    let host = open_host()?;
    let output = host.default_output_device().context("no hay salida de audio")?;
    let output_id = output.id().context("identificando la salida de audio")?;
    let (device, config) = source(&host, output)?;

    let mut to_mono = ToMono::new(config.channels, config.sample_rate, SAMPLE_RATE);
    let mut mono = Vec::with_capacity(4096);
    let samples = Arc::clone(shared);
    let heard_here = Arc::clone(heard);
    let (failed, failure) = mpsc::channel();
    let stream = device
        .build_input_stream(
            config,
            move |data: &[f32], _| {
                mono.clear();
                to_mono.push(data, &mut mono);
                if mono.iter().any(|s| *s != 0.0) {
                    heard_here.store(true, Ordering::Relaxed);
                }
                lock(&samples).push(&mono);
            },
            move |err: cpal::Error| {
                // Un bloque perdido no se nota en la escena.
                if !matches!(err.kind(), ErrorKind::Xrun) {
                    let _ = failed.send(err);
                }
            },
            None,
        )
        .context("abriendo el audio del sistema")?;
    stream.play().context("iniciando la captura")?;
    let running = || CaptureState::Running { source: "todo el sistema".to_string() };
    set_state(shared, running());

    let started = Instant::now();
    let mut checked = Instant::now();
    let mut mute = false;
    while !stop.load(Ordering::Relaxed) {
        if let Ok(err) = failure.recv_timeout(Duration::from_millis(100)) {
            return Err(err).context("escuchando el audio del sistema");
        }
        // Solo Mac entrega silencio cuando falta el permiso.
        let silent = cfg!(target_os = "macos") && !heard.load(Ordering::Relaxed);
        let now_mute = silent && started.elapsed() > MUTE_AFTER;
        if now_mute != mute {
            mute = now_mute;
            set_state(shared, if mute { CaptureState::Mute } else { running() });
        }
        if checked.elapsed() >= DEVICE_CHECK {
            checked = Instant::now();
            let current = host.default_output_device().and_then(|d| d.id().ok());
            if current.is_some_and(|id| id != output_id) {
                log::info!("Cambió la salida de audio");
                return Ok(());
            }
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn open_host() -> Result<Host> {
    Ok(cpal::default_host())
}

/// La propia salida. Se usa su formato: pedir otro cambiaría el del equipo.
#[cfg(target_os = "macos")]
fn source(_host: &Host, output: Device) -> Result<(Device, StreamConfig)> {
    // Con micrófono en el mismo aparato, cpal grabaría el micrófono.
    if output.supports_input() {
        bail!("esta salida también tiene micrófono y no se puede escuchar: elige otra en Sonido");
    }
    let config = output.default_output_config().context("leyendo el formato de la salida")?;
    Ok((output, config.config()))
}

#[cfg(target_os = "linux")]
fn open_host() -> Result<Host> {
    // ALSA no ofrece lo que suena, solo el micrófono.
    cpal::host_from_id(cpal::HostId::PulseAudio).context("no se encontró PulseAudio ni PipeWire")
}

/// El monitor de la salida. El servidor convierte a la tasa que se pida.
#[cfg(target_os = "linux")]
fn source(host: &Host, output: Device) -> Result<(Device, StreamConfig)> {
    let monitor = format!("{}.monitor", output.id()?.id());
    let device = host
        .devices()
        .context("buscando el monitor de la salida")?
        .find(|device| device.id().is_ok_and(|id| id.id() == monitor));
    let Some(device) = device else {
        bail!("la salida de audio no tiene monitor ({monitor})");
    };
    let config = StreamConfig {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        buffer_size: cpal::BufferSize::Default,
    };
    Ok((device, config))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::super::AudioEngine;
    use super::*;

    /// Necesita un servidor PulseAudio con algo sonando: CI lo prepara (ver
    /// `.github/workflows/beta-mac-linux.yml`).
    #[test]
    #[ignore = "necesita PulseAudio con sonido"]
    fn escucha_lo_que_suena_en_la_salida() {
        let engine = AudioEngine::start(AudioCfg::default());
        let until = Instant::now() + Duration::from_secs(10);
        let mut state = CaptureState::Starting;
        while Instant::now() < until {
            thread::sleep(Duration::from_millis(100));
            let snapshot = engine.poll(SAMPLE_RATE as usize);
            state = snapshot.state;
            if snapshot.samples.iter().any(|s| s.abs() > 0.01) {
                return;
            }
        }
        panic!("no llegó sonido: {}", state.label());
    }
}
