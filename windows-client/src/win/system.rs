//! Systemfunktionen: Uhrzeit, Bildschirm, DPI, Einzelinstanz, Dateien öffnen.

use super::{HWND, wide};
use dingdong::clock::Ticks;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, FILETIME, GetLastError, RECT, SYSTEMTIME};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::System::Time::SystemTimeToFileTime;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{SM_CXSMICON, SPI_GETWORKAREA, SW_SHOWNORMAL, SystemParametersInfoW};

/// Lokale Wanduhrzeit der PC-Uhr in Ticks.
pub fn local_now() -> Ticks {
    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        let mut ft = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        SystemTimeToFileTime(&st, &mut ft);
        ((ft.dwHighDateTime as i64) << 32) | ft.dwLowDateTime as i64
    }
}

/// Millisekunden seit Systemstart (für Animationen und kurze Abstände).
pub fn uptime_ms() -> u64 {
    unsafe { GetTickCount64() }
}

/// Gibt `false` zurück, wenn dingDong bereits läuft.
pub fn claim_single_instance(name: &str) -> bool {
    let name = wide(name);
    // Das Handle bleibt bewusst bis zum Programmende offen.
    unsafe {
        CreateMutexW(null(), 1, name.as_ptr());
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}

/// Scharfe Darstellung bei Bildschirmskalierung (125 %, 150 % …).
pub fn enable_dpi_awareness() {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Bildschirmauflösung in DPI (96 = 100 %).
pub fn system_dpi() -> u32 {
    unsafe { GetDpiForSystem() }.max(96)
}

/// Kantenlänge kleiner Icons (Tray) in Pixeln für die aktuelle Skalierung des Bildschirms,
/// auf dem `hwnd` liegt (16 bei 100 %, 20 bei 125 %, 24 bei 150 % …).
pub fn small_icon_size(hwnd: HWND) -> u32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
    unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.max(16) as u32
}

/// Arbeitsbereich des Hauptmonitors (ohne Taskleiste) in Pixeln: (links, oben, rechts, unten).
pub fn work_area() -> (i32, i32, i32, i32) {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast(), 0) };
    (r.left, r.top, r.right, r.bottom)
}

/// Öffnet eine Datei oder einen Ordner mit dem zugehörigen Programm.
pub fn open(path: &Path) {
    let (verb, file) = (wide("open"), wide(&path.to_string_lossy()));
    unsafe { ShellExecuteW(null_mut::<core::ffi::c_void>() as HWND, verb.as_ptr(), file.as_ptr(), null(), null(), SW_SHOWNORMAL) };
}
