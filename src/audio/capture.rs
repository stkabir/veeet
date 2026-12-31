//! Captura del audio que suena. Lo común vive aquí; cada sistema tiene su hilo:
//! `wasapi` en Windows (una app o toda la salida) y `system` en Mac y Linux
//! (toda la salida).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use super::sessions::AudioApp;
use crate::config::AudioCfg;

#[cfg(windows)]
#[path = "capture/wasapi.rs"]
mod backend;
#[cfg(not(windows))]
#[path = "capture/system.rs"]
mod backend;

/// Se puede escuchar una sola app. Fuera de Windows se oye todo el sistema.
pub const PER_APP: bool = cfg!(windows);

/// Tasa a la que se pide el audio (y a la que lo analiza la app).
pub const SAMPLE_RATE: u32 = 48_000;
pub const RING_SECONDS: usize = 2;

/// Mac entrega silencio, sin avisar, cuando falta el permiso de grabar audio:
/// no se distingue de que no suene nada, así que se dicen las dos cosas.
const MUTE_HINT: &str = "no llega sonido: si hay música, permite a Veeet en Ajustes del Sistema › Privacidad y seguridad › Grabación de pantalla y audio del sistema, y vuelve a abrirlo";

#[derive(Clone, Debug)]
pub enum CaptureState {
    Starting,
    Searching,
    Running {
        source: String,
    },
    /// El sistema dejó abrir la captura pero no ha llegado ningún sonido.
    Mute,
    Error(String),
}

impl CaptureState {
    pub fn label(&self) -> String {
        match self {
            Self::Starting => "preparando audio".to_string(),
            Self::Searching => "esperando audio".to_string(),
            Self::Running { source } => format!("escuchando {source}"),
            Self::Mute => MUTE_HINT.to_string(),
            Self::Error(err) => format!("error: {err}"),
        }
    }
}

pub struct AudioShared {
    pub samples: VecDeque<f32>,
    pub state: CaptureState,
    pub last_sample_at: Option<Instant>,
    /// Apps con sesión de audio (para el modo automático y el menú).
    pub apps: Vec<AudioApp>,
}

impl AudioShared {
    fn new() -> Self {
        Self {
            samples: VecDeque::with_capacity(SAMPLE_RATE as usize * RING_SECONDS),
            state: CaptureState::Starting,
            last_sample_at: None,
            apps: Vec::new(),
        }
    }

    fn push(&mut self, chunk: &[f32]) {
        let cap = SAMPLE_RATE as usize * RING_SECONDS;
        if chunk.len() >= cap {
            self.samples.clear();
            self.samples.extend(&chunk[chunk.len() - cap..]);
        } else {
            if self.samples.len() + chunk.len() > cap {
                let drop = self.samples.len() + chunk.len() - cap;
                self.samples.drain(..drop);
            }
            self.samples.extend(chunk);
        }
        self.last_sample_at = Some(Instant::now());
    }
}

pub struct AudioSnapshot {
    pub samples: Vec<f32>,
    pub state: CaptureState,
    pub last_sample_at: Option<Instant>,
    pub apps: Vec<AudioApp>,
}

pub struct AudioEngine {
    shared: Arc<Mutex<AudioShared>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl AudioEngine {
    pub fn start(cfg: AudioCfg) -> Self {
        let shared = Arc::new(Mutex::new(AudioShared::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_shared = Arc::clone(&shared);
        let thread_stop = Arc::clone(&stop);

        let handle = thread::Builder::new()
            .name("veeet-audio".to_string())
            .spawn(move || backend::capture_thread(thread_shared, thread_stop, cfg))
            .expect("no se pudo crear el hilo de audio");

        Self { shared, stop, handle: Some(handle) }
    }

    /// Drena hasta `max` muestras mono del buffer compartido.
    pub fn poll(&self, max: usize) -> AudioSnapshot {
        let mut shared = lock(&self.shared);
        let take = shared.samples.len().min(max);
        let samples: Vec<f32> = shared.samples.drain(..take).collect();
        AudioSnapshot {
            samples,
            state: shared.state.clone(),
            last_sample_at: shared.last_sample_at,
            apps: shared.apps.clone(),
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// El estado compartido aunque otro hilo haya entrado en pánico con él
/// tomado: son solo muestras y textos, siempre válidos.
fn lock(shared: &Mutex<AudioShared>) -> std::sync::MutexGuard<'_, AudioShared> {
    shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn set_state(shared: &Arc<Mutex<AudioShared>>, state: CaptureState) {
    let mut shared = lock(shared);
    if !matches!(state, CaptureState::Running { .. })
        || !matches!(shared.state, CaptureState::Running { .. })
    {
        log::info!("Audio: {}", state.label());
    }
    shared.state = state;
}
