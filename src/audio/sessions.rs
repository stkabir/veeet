//! Aplicaciones que reproducen sonido: cuáles son y a cuál seguir en modo
//! automático. Leer sus sesiones solo se puede en Windows (ver `monitor`).

use std::time::{Duration, Instant};

#[cfg(windows)]
mod monitor;
#[cfg(windows)]
pub use monitor::SessionMonitor;

/// Pico a partir del cual una sesión cuenta como "sonando".
pub const ACTIVE_PEAK: f32 = 0.004;

/// Apps que reciben el audio de otras y lo vuelven a reproducir (mejoradores,
/// mezcladores virtuales). Suenan siempre que suena cualquier otra cosa, así
/// que en modo automático solo se eligen si no hay nada mejor.
const RELAYS: &[&str] = &[
    "fxsound",
    "voicemeeter",
    "audiorelay",
    "steelseriessonar",
    "sonar",
    "nahimic",
    "boom3d",
    "dfx",
    "equalizerapo",
    "peace",
];

pub fn is_relay(exe: &str) -> bool {
    let exe = exe.to_ascii_lowercase();
    let stem = exe.strip_suffix(".exe").unwrap_or(&exe);
    RELAYS.iter().any(|r| stem.starts_with(r))
}

/// Una aplicación con al menos una sesión de audio en alguna salida activa.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioApp {
    /// Nombre del ejecutable (p. ej. `chrome.exe`).
    pub exe: String,
    /// PID raíz del árbol de procesos de esa app (lo que pide el loopback).
    pub root_pid: u32,
    /// Pico actual (0–1) sumando todas sus sesiones.
    pub peak: f32,
    /// Título de su ventana principal, si tiene.
    pub title: String,
}

impl AudioApp {
    pub fn is_active(&self) -> bool {
        self.peak > ACTIVE_PEAK
    }

    /// Reproduce el audio de otras apps (FxSound, Voicemeeter…).
    pub fn is_relay(&self) -> bool {
        is_relay(&self.exe)
    }

    /// Nombre legible: sin `.exe` y con mayúscula inicial.
    pub fn display_name(&self) -> String {
        display_exe(&self.exe)
    }
}

pub fn display_exe(exe: &str) -> String {
    let stem = exe
        .rsplit_once('.')
        .filter(|(_, ext)| ext.eq_ignore_ascii_case("exe"))
        .map_or(exe, |(stem, _)| stem);
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Decide a qué app seguir en modo automático.
///
/// Se queda con la fuente actual mientras suene. Si la actual lleva un rato en
/// silencio (pausa) y otra app está sonando de forma sostenida, cambia a esa.
pub struct AutoPicker {
    preferred: String,
    current_silent_since: Option<Instant>,
    candidate: Option<(u32, Instant)>,
}

/// Silencio de la fuente actual antes de buscar otra.
const SWITCH_AFTER_SILENCE: Duration = Duration::from_millis(1200);
/// Tiempo que otra app debe sonar seguida para cambiar a ella.
const CANDIDATE_HOLD: Duration = Duration::from_millis(350);

impl AutoPicker {
    pub fn new(preferred: &str) -> Self {
        Self { preferred: preferred.to_string(), current_silent_since: None, candidate: None }
    }

    /// Fuente inicial: la app más fuerte que suene; si no suena nada, la
    /// preferida (Spotify) si está abierta; si no, `None` (todo el sistema).
    pub fn initial(&mut self, apps: &[AudioApp]) -> Option<AudioApp> {
        self.current_silent_since = None;
        self.candidate = None;
        apps.iter()
            .filter(|a| a.is_active())
            .max_by(|a, b| self.rank(a).cmp(&self.rank(b)).then(a.peak.total_cmp(&b.peak)))
            .or_else(|| apps.iter().find(|a| a.exe.eq_ignore_ascii_case(&self.preferred)))
            .cloned()
    }

    /// `Some(app)` si hay que cambiar de fuente. `current` es el PID raíz que se
    /// está capturando (`None` = todo el sistema).
    pub fn update(&mut self, apps: &[AudioApp], current: Option<u32>) -> Option<AudioApp> {
        let now = Instant::now();
        let current_app = current.and_then(|pid| apps.iter().find(|a| a.root_pid == pid));
        let current_active = current_app.is_some_and(AudioApp::is_active);
        // Un reenviador (FxSound…) "suena" siempre que suena otra app: si hay
        // una app real sonando, la preferimos.
        let relay_shadowed = current_app.is_some_and(AudioApp::is_relay)
            && apps.iter().any(|a| a.is_active() && !a.is_relay());

        if current_active && !relay_shadowed {
            self.current_silent_since = None;
            self.candidate = None;
            return None;
        }
        // Capturando todo el sistema: en cuanto una app suene, la tomamos.
        // Con una app en pausa: esperamos un poco antes de soltarla.
        if current.is_some() && !relay_shadowed {
            let since = *self.current_silent_since.get_or_insert(now);
            if now.duration_since(since) < SWITCH_AFTER_SILENCE {
                return None;
            }
        }

        let best = apps
            .iter()
            .filter(|a| a.is_active() && Some(a.root_pid) != current)
            .max_by(|a, b| self.rank(a).cmp(&self.rank(b)).then(a.peak.total_cmp(&b.peak)));
        let Some(best) = best else {
            self.candidate = None;
            return None;
        };
        match self.candidate {
            Some((pid, since)) if pid == best.root_pid => {
                if now.duration_since(since) >= CANDIDATE_HOLD {
                    self.candidate = None;
                    self.current_silent_since = None;
                    return Some(best.clone());
                }
            }
            _ => self.candidate = Some((best.root_pid, now)),
        }
        None
    }

    /// Orden de preferencia: apps reales antes que reenviadores; entre ellas,
    /// la preferida (Spotify) primero.
    fn rank(&self, app: &AudioApp) -> (bool, bool) {
        (!app.is_relay(), app.exe.eq_ignore_ascii_case(&self.preferred))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(exe: &str, pid: u32, peak: f32) -> AudioApp {
        AudioApp { exe: exe.to_string(), root_pid: pid, peak, title: String::new() }
    }

    /// Llama a `update` durante `ms` y devuelve el primer cambio.
    fn run(p: &mut AutoPicker, apps: &[AudioApp], cur: Option<u32>, ms: u64) -> Option<AudioApp> {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            if let Some(a) = p.update(apps, cur) {
                return Some(a);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }

    #[test]
    fn prefiere_app_real_sobre_reenviador() {
        let mut p = AutoPicker::new("Spotify.exe");
        let apps = [app("FxSound.exe", 1, 0.5), app("Spotify.exe", 2, 0.4)];
        assert_eq!(p.initial(&apps).unwrap().root_pid, 2);
        // Capturando FxSound: cambia a Spotify sin esperar silencio.
        assert_eq!(run(&mut p, &apps, Some(1), 600).unwrap().root_pid, 2);
    }

    #[test]
    fn spotify_en_pausa_pasa_al_navegador() {
        let mut p = AutoPicker::new("Spotify.exe");
        let sonando = [app("Spotify.exe", 2, 0.4), app("chrome.exe", 3, 0.3)];
        // Mientras Spotify suene, no se cambia.
        assert!(run(&mut p, &sonando, Some(2), 600).is_none());
        let pausa = [app("Spotify.exe", 2, 0.0), app("chrome.exe", 3, 0.3)];
        // Poco silencio: aún no.
        assert!(run(&mut p, &pausa, Some(2), 800).is_none());
        // Pasado el umbral, cambia a Chrome.
        assert_eq!(run(&mut p, &pausa, Some(2), 1500).unwrap().root_pid, 3);
    }

    #[test]
    fn todo_el_sistema_toma_la_primera_app() {
        let mut p = AutoPicker::new("Spotify.exe");
        let apps = [app("chrome.exe", 3, 0.3)];
        assert_eq!(run(&mut p, &apps, None, 800).unwrap().root_pid, 3);
    }

    #[test]
    fn nombres() {
        assert!(is_relay("FxSound.exe"));
        assert!(is_relay("voicemeeter8x64.exe"));
        assert!(!is_relay("Spotify.exe"));
        assert_eq!(display_exe("chrome.exe"), "Chrome");
    }
}
