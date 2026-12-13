//! Fenster anlegen, anzeigen, Timer und Meldungsschleife.

use super::{HWND, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{InvalidateRect, ScreenToClient};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};

/// Maus hat das Fenster verlassen. (In windows-sys nur im großen Modul UI::Controls enthalten.)
pub const WM_MOUSELEAVE: u32 = 0x02A3;
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

pub use wm::{
    MA_NOACTIVATE, WM_ACTIVATE, WM_APP, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_POWERBROADCAST, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMECHANGE, WM_TIMER,
};

/// Fensterhandle, das an einen Hintergrund-Thread übergeben werden darf.
/// Ein HWND ist nur eine Nummer; `post` ist aus jedem Thread erlaubt.
#[derive(Clone, Copy)]
pub struct SendableWindow(pub HWND);
// SAFETY: Das Handle wird im anderen Thread nur an PostMessageW übergeben, das threadsicher ist.
unsafe impl Send for SendableWindow {}

impl SendableWindow {
    /// Meldung an das Fenster schicken (aus jedem Thread).
    pub fn post(self, id: u32, wparam: usize) {
        post(self.0, id, wparam);
    }
}

/// Eine Fenstermeldung, wie Windows sie an die Fensterprozedur schickt.
#[derive(Clone, Copy)]
pub struct Message {
    pub hwnd: HWND,
    pub id: u32,
    pub wparam: usize,
    pub lparam: isize,
}

impl Message {
    /// Mausposition in Fensterkoordinaten (Pixel) bei Mausmeldungen.
    pub fn mouse_position(&self) -> (i32, i32) {
        let x = (self.lparam & 0xFFFF) as u16 as i16 as i32;
        let y = ((self.lparam >> 16) & 0xFFFF) as u16 as i16 as i32;
        (x, y)
    }

    /// Bei WM_MOUSEWHEEL: Richtung (+1 = vom Benutzer weg/hoch, −1 = runter) und
    /// Mausposition in Fensterkoordinaten (Windows liefert Bildschirmkoordinaten).
    pub fn wheel(&self) -> (i32, (i32, i32)) {
        let delta = ((self.wparam >> 16) & 0xFFFF) as u16 as i16;
        let (x, y) = self.mouse_position();
        let mut point = POINT { x, y };
        unsafe { ScreenToClient(self.hwnd, &mut point) };
        (if delta > 0 { 1 } else { -1 }, (point.x, point.y))
    }

    /// Bei WM_SETTINGCHANGE: Name der geänderten Einstellung (z. B. „ImmersiveColorSet“).
    pub fn setting_name(&self) -> Option<String> {
        if self.lparam == 0 {
            return None;
        }
        let ptr = self.lparam as *const u16;
        // SAFETY: Windows übergibt bei WM_SETTINGCHANGE einen nullterminierten Text oder null.
        unsafe {
            let len = (0..256).find(|&i| *ptr.add(i) == 0)?;
            Some(String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len)))
        }
    }

    /// Bei WM_ACTIVATE: Wird das Fenster gerade deaktiviert?
    pub fn is_deactivation(&self) -> bool {
        self.wparam & 0xFFFF == wm::WA_INACTIVE as usize
    }

    /// Bei WM_POWERBROADCAST: Ist der PC gerade aus dem Standby aufgewacht?
    pub fn is_resume(&self) -> bool {
        self.wparam == wm::PBT_APMRESUMEAUTOMATIC as usize || self.wparam == wm::PBT_APMRESUMESUSPEND as usize
    }
}

/// Fensterprozedur im Windows-Format. Wird mit [`window_procedure!`] erzeugt.
pub type Procedure = unsafe extern "system" fn(HWND, u32, usize, isize) -> isize;

/// Erzeugt eine Fensterprozedur, die jede Meldung an eine normale Rust-Funktion
/// `fn(&Message) -> Option<isize>` weitergibt. `None` heißt: Windows-Standardverhalten.
macro_rules! window_procedure {
    ($name:ident => $handler:path) => {
        unsafe extern "system" fn $name(hwnd: $crate::win::HWND, id: u32, wparam: usize, lparam: isize) -> isize {
            let message = $crate::win::window::Message { hwnd, id, wparam, lparam };
            match $handler(&message) {
                Some(result) => result,
                None => $crate::win::window::default_procedure(&message),
            }
        }
    };
}
pub(crate) use window_procedure;

pub fn default_procedure(m: &Message) -> isize {
    unsafe { wm::DefWindowProcW(m.hwnd, m.id, m.wparam, m.lparam) }
}

/// Meldet eine Fensterklasse an. `shadow` gibt Popups einen Schatten.
pub fn register_class(name: &str, procedure: Procedure, shadow: bool) {
    let name = wide(name);
    let class = wm::WNDCLASSEXW {
        cbSize: size_of::<wm::WNDCLASSEXW>() as u32,
        style: if shadow { wm::CS_DROPSHADOW } else { 0 },
        lpfnWndProc: Some(procedure),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: unsafe { GetModuleHandleW(null()) },
        hIcon: null_mut(),
        hCursor: unsafe { wm::LoadCursorW(null_mut(), wm::IDC_ARROW) },
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: name.as_ptr(),
        hIconSm: null_mut(),
    };
    unsafe { wm::RegisterClassExW(&class) };
}

/// Welche Art Fenster angelegt wird.
pub enum Kind {
    /// Unsichtbares Fenster für Tray, Timer und Systemmeldungen.
    /// Bewusst kein „Message-Only“-Fenster, damit Standby- und Theme-Meldungen ankommen.
    Hidden,
    /// Randloses Fenster über allen anderen, ohne Taskleisteneintrag.
    /// `takes_focus = false`: Es nimmt anderen Programmen nie den Fokus weg.
    Overlay { takes_focus: bool },
}

pub fn create(class: &str, kind: Kind) -> HWND {
    let (ex_style, style) = match kind {
        Kind::Hidden => (0, 0),
        Kind::Overlay { takes_focus } => {
            let no_activate = if takes_focus { 0 } else { wm::WS_EX_NOACTIVATE };
            (wm::WS_EX_TOPMOST | wm::WS_EX_TOOLWINDOW | no_activate, wm::WS_POPUP)
        }
    };
    let (class, title) = (wide(class), wide("dingDong"));
    unsafe {
        wm::CreateWindowExW(
            ex_style,
            class.as_ptr(),
            title.as_ptr(),
            style,
            0,
            0,
            10,
            10,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    }
}

/// Runde Ecken (Windows 11) und Rahmenfarbe für ein Overlay-Fenster.
pub fn style_overlay(hwnd: HWND, border_color: u32) {
    let corner = DWMWCP_ROUND;
    unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const corner).cast(), 4);
    }
    set_border_color(hwnd, border_color);
}

/// Rahmenfarbe (Windows 11; unter Windows 10 wirkungslos).
pub fn set_border_color(hwnd: HWND, color: u32) {
    unsafe { DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR as u32, (&raw const color).cast(), 4) };
}

/// Zeigt ein Overlay an der Bildschirmposition `(x, y)` mit Größe `(w, h)` in Pixeln, ohne Fokus zu nehmen.
pub fn show_at(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    let flags = wm::SWP_NOACTIVATE | wm::SWP_SHOWWINDOW;
    unsafe { wm::SetWindowPos(hwnd, wm::HWND_TOPMOST, x, y, w, h, flags) };
}

pub fn hide(hwnd: HWND) {
    unsafe { wm::ShowWindow(hwnd, wm::SW_HIDE) };
}

/// Holt ein Fenster in den Vordergrund (für das Flyout nach einem Tray-Klick).
pub fn activate(hwnd: HWND) {
    unsafe { wm::SetForegroundWindow(hwnd) };
}

/// Fenster beim nächsten Durchlauf neu zeichnen lassen.
pub fn redraw(hwnd: HWND) {
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

/// Größe des Fensterinhalts in Pixeln.
pub fn client_size(hwnd: HWND) -> (i32, i32) {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { wm::GetClientRect(hwnd, &mut r) };
    (r.right, r.bottom)
}

/// Startet oder ersetzt einen Timer; er feuert alle `ms` Millisekunden WM_TIMER mit `id`.
pub fn set_timer(hwnd: HWND, id: usize, ms: u32) {
    unsafe { wm::SetTimer(hwnd, id, ms, None) };
}

pub fn kill_timer(hwnd: HWND, id: usize) {
    unsafe { wm::KillTimer(hwnd, id) };
}

/// Stellt eine Meldung in die Warteschlange des Fensters (auch aus anderen Threads).
pub fn post(hwnd: HWND, id: u32, wparam: usize) {
    unsafe { wm::PostMessageW(hwnd, id, wparam, 0) };
}

/// Fenster schließen lassen (führt zu WM_DESTROY).
pub fn close(hwnd: HWND) {
    unsafe { wm::PostMessageW(hwnd, wm::WM_CLOSE, 0, 0) };
}

pub fn quit() {
    unsafe { wm::PostQuitMessage(0) };
}

/// Ab jetzt einmalig WM_MOUSELEAVE schicken, wenn die Maus das Fenster verlässt.
pub fn notify_mouse_leave(hwnd: HWND) {
    let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
    unsafe { TrackMouseEvent(&mut track) };
}

/// Systemweit eindeutige Meldungsnummer, z. B. für „TaskbarCreated“.
pub fn register_message(name: &str) -> u32 {
    let name = wide(name);
    unsafe { wm::RegisterWindowMessageW(name.as_ptr()) }
}

/// Verarbeitet Meldungen, bis `quit()` aufgerufen wurde.
pub fn run_message_loop() {
    unsafe {
        let mut msg: wm::MSG = std::mem::zeroed();
        while wm::GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            wm::TranslateMessage(&msg);
            wm::DispatchMessageW(&msg);
        }
    }
}
