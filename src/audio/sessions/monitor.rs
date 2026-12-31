//! Sesiones de audio de Windows: qué aplicaciones están reproduciendo sonido
//! y con qué nivel. Sirve para el modo automático (seguir a la app que suena)
//! y para la lista de apps que se puede elegir a mano.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, TRUE};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    MMDeviceEnumerator, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, Interface};

use super::AudioApp;

#[derive(Clone)]
struct ProcInfo {
    exe: String,
    parent: Option<u32>,
}

/// Lee las sesiones de audio. Hay que usarlo desde un hilo con COM iniciado.
pub struct SessionMonitor {
    procs: HashMap<u32, ProcInfo>,
    last_proc_refresh: Option<Instant>,
    titles: HashMap<String, String>,
    last_titles: Option<Instant>,
    own_pid: u32,
}

impl SessionMonitor {
    pub fn new() -> Self {
        Self {
            procs: HashMap::new(),
            last_proc_refresh: None,
            titles: HashMap::new(),
            last_titles: None,
            own_pid: std::process::id(),
        }
    }

    /// Apps con sesión de audio, la más fuerte primero.
    pub fn scan(&mut self) -> Vec<AudioApp> {
        let sessions = match unsafe { list_sessions() } {
            Ok(sessions) => sessions,
            Err(err) => {
                log::debug!("No pude leer las sesiones de audio: {err}");
                return Vec::new();
            }
        };

        if sessions.iter().any(|(pid, _)| !self.procs.contains_key(pid)) {
            self.refresh_procs();
        }

        let mut by_root: HashMap<u32, AudioApp> = HashMap::new();
        for (pid, peak) in sessions {
            if pid == 0 || pid == self.own_pid {
                continue;
            }
            let Some((root_pid, exe)) = self.root_of(pid) else {
                continue;
            };
            let app = by_root.entry(root_pid).or_insert_with(|| AudioApp {
                exe,
                root_pid,
                peak: 0.0,
                title: String::new(),
            });
            app.peak = app.peak.max(peak);
        }

        let mut apps: Vec<AudioApp> = by_root.into_values().collect();
        self.refresh_titles(&apps);
        for app in &mut apps {
            if let Some(title) = self.titles.get(&app.exe.to_ascii_lowercase()) {
                app.title = title.clone();
            }
        }
        apps.sort_by(|a, b| {
            b.peak
                .total_cmp(&a.peak)
                .then_with(|| a.exe.to_ascii_lowercase().cmp(&b.exe.to_ascii_lowercase()))
        });
        apps
    }

    fn refresh_procs(&mut self) {
        // Refrescar la tabla de procesos es caro; como mucho cada 2 s.
        if self.last_proc_refresh.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        self.last_proc_refresh = Some(Instant::now());
        self.procs = crate::platform::processes()
            .into_iter()
            .map(|p| (p.pid, ProcInfo { exe: p.exe, parent: p.parent }))
            .collect();
    }

    /// Sube por el árbol mientras el padre sea el mismo ejecutable. Así las
    /// sesiones de los subprocesos de Chrome/Edge/Firefox se agrupan en el
    /// proceso principal, que es el que se pasa al loopback (con su árbol).
    fn root_of(&self, pid: u32) -> Option<(u32, String)> {
        let info = self.procs.get(&pid)?;
        let mut root = pid;
        let mut seen = HashSet::from([pid]);
        while let Some(parent) = self.procs.get(&root).and_then(|p| p.parent) {
            match self.procs.get(&parent) {
                Some(p) if p.exe.eq_ignore_ascii_case(&info.exe) && seen.insert(parent) => {
                    root = parent;
                }
                _ => break,
            }
        }
        Some((root, info.exe.clone()))
    }

    fn refresh_titles(&mut self, apps: &[AudioApp]) {
        if self.last_titles.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) {
            return;
        }
        self.last_titles = Some(Instant::now());
        let wanted: HashSet<String> = apps.iter().map(|a| a.exe.to_ascii_lowercase()).collect();
        self.titles = window_titles(&wanted);
    }
}

impl Default for SessionMonitor {
    fn default() -> Self {
        Self::new()
    }
}

/// (pid, pico) de cada sesión de todas las salidas activas, sin los sonidos
/// del sistema. Se miran todas porque con FxSound, Voicemeeter y similares la
/// música va a un dispositivo virtual y no a la salida por defecto. El loopback
/// por proceso captura a la app esté en el dispositivo que esté.
unsafe fn list_sessions() -> windows::core::Result<Vec<(u32, f32)>> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let devices = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut out = Vec::new();
        for d in 0..devices.GetCount()? {
            let Ok(device) = devices.Item(d) else {
                continue;
            };
            let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                continue;
            };
            list_device_sessions(&manager, &mut out);
        }
        Ok(out)
    }
}

unsafe fn list_device_sessions(manager: &IAudioSessionManager2, out: &mut Vec<(u32, f32)>) {
    unsafe {
        let Ok(sessions) = manager.GetSessionEnumerator() else {
            return;
        };
        let count = sessions.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(control) = sessions.GetSession(i) else {
                continue;
            };
            let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            // S_OK = sesión de sonidos del sistema; S_FALSE = sesión normal.
            if control2.IsSystemSoundsSession().0 == 0 {
                continue;
            }
            let Ok(pid) = control2.GetProcessId() else {
                continue;
            };
            let peak = control
                .cast::<IAudioMeterInformation>()
                .and_then(|meter| meter.GetPeakValue())
                .unwrap_or(0.0);
            out.push((pid, peak));
        }
    }
}

struct TitleCtx<'a> {
    wanted: &'a HashSet<String>,
    exes: HashMap<u32, Option<String>>,
    best: HashMap<String, (i64, String)>,
}

/// Título de la ventana visible más grande de cada ejecutable pedido.
fn window_titles(wanted: &HashSet<String>) -> HashMap<String, String> {
    if wanted.is_empty() {
        return HashMap::new();
    }
    let mut ctx = TitleCtx { wanted, exes: HashMap::new(), best: HashMap::new() };
    unsafe {
        let _ = EnumWindows(Some(enum_title), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.best.into_iter().map(|(exe, (_, title))| (exe, title)).collect()
}

unsafe extern "system" fn enum_title(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lparam.0 as *mut TitleCtx<'_>) };
    if !unsafe { IsWindowVisible(hwnd).as_bool() } {
        return TRUE;
    }
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    if style & WS_EX_TOOLWINDOW.0 as isize != 0 {
        return TRUE;
    }
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return TRUE;
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    let exe = ctx.exes.entry(pid).or_insert_with(|| exe_name(pid)).clone();
    let Some(exe) = exe else {
        return TRUE;
    };
    let key = exe.to_ascii_lowercase();
    if !ctx.wanted.contains(&key) {
        return TRUE;
    }
    let mut buf = vec![0u16; len as usize + 1];
    let copied = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
    buf.truncate(copied);
    let title = String::from_utf16_lossy(&buf).trim().to_string();
    if title.is_empty() {
        return TRUE;
    }
    let mut rect = RECT::default();
    let area = if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
        (rect.right - rect.left) as i64 * (rect.bottom - rect.top) as i64
    } else {
        0
    };
    if ctx.best.get(&key).is_none_or(|(best, _)| area > *best) {
        ctx.best.insert(key, (area, title));
    }
    TRUE
}

fn exe_name(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        path.rsplit(['\\', '/']).next().map(str::to_string)
    }
}
