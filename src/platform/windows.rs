//! Windows: lo que egui no ofrece se pide a Win32.

use std::ffi::OsStr;

use eframe::egui;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetForegroundWindow, SetWindowPos,
};

/// La ventana de la app, como la pide Win32.
pub type Window = HWND;

pub fn window_from_raw(handle: raw_window_handle::RawWindowHandle) -> Option<Window> {
    match handle {
        raw_window_handle::RawWindowHandle::Win32(win32) => {
            Some(HWND(win32.hwnd.get() as *mut core::ffi::c_void))
        }
        _ => None,
    }
}

/// Esc presionado con `own` en primer plano. `GetAsyncKeyState` es global:
/// sin revisar el foco, un Esc en otra app sacaría a Veeet de pantalla
/// completa.
pub fn escape_pressed(own: Window, _ctx: &egui::Context) -> bool {
    unsafe {
        GetForegroundWindow() == own && (GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000) != 0
    }
}

pub fn set_dark_title_bar(hwnd: Window, dark: bool) {
    let dark_mode: u32 = u32::from(dark);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_mode as *const u32 as *const core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
        if dark {
            let caption: u32 = 0x0016_1616;
            let text: u32 = 0x00FF_FFFF;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                &caption as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_TEXT_COLOR,
                &text as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

pub fn focus_window(hwnd: Window, _ctx: &egui::Context) {
    unsafe {
        let _ = SetForegroundWindow(hwnd);
    }
}

pub fn set_topmost(hwnd: Window, _ctx: &egui::Context, topmost: bool) {
    let insert_after = if topmost { Some(HWND_TOPMOST) } else { Some(HWND_NOTOPMOST) };
    unsafe {
        let _ =
            SetWindowPos(hwnd, insert_after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Identificador de la ventana, para el panel de depuración.
pub fn window_id(hwnd: Window) -> isize {
    hwnd.0 as isize
}

/// Abre una carpeta o una página con el programa que use el sistema.
pub fn open(target: impl AsRef<OsStr>) -> std::io::Result<()> {
    std::process::Command::new("explorer").arg(target).spawn().map(drop)
}

/// Un proceso en ejecución: pid, ejecutable y padre.
pub struct ProcessInfo {
    pub pid: u32,
    pub exe: String,
    pub parent: Option<u32>,
}

/// Los procesos en ejecución, solo con nombre y padre. `System::new_all()`
/// lee además CPU, memoria y discos: decenas de ms que aquí no hacen falta.
pub fn processes() -> Vec<ProcessInfo> {
    let Ok(mut sys) = sysinfo::System::new() else {
        return Vec::new();
    };
    sys.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::nothing(),
    );
    sys.processes()
        .iter()
        .map(|(pid, process)| ProcessInfo {
            pid: pid.as_u32(),
            exe: process.name().to_string_lossy().into_owned(),
            parent: process.parent().map(|p| p.as_u32()),
        })
        .collect()
}

/// `name` con o sin `.exe`, sin distinguir mayúsculas.
pub fn exe_matches(exe: &str, name: &str) -> bool {
    let name = name.trim();
    let strip = |s: &str| {
        let lower = s.to_ascii_lowercase();
        lower.strip_suffix(".exe").map(str::to_owned).unwrap_or(lower)
    };
    strip(exe) == strip(name)
}
