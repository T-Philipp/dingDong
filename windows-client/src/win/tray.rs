//! Symbol im Infobereich der Taskleiste.

use super::{HICON, HWND};
use std::ptr::null_mut;
use windows_sys::Win32::UI::Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconFromResourceEx, IDI_APPLICATION, LoadIconW};

/// Alle Klicks aufs Symbol kommen als diese Meldung beim Fenster `hwnd` an.
pub struct Tray {
    pub hwnd: HWND,
    pub callback_message: u32,
}

impl Tray {
    /// Symbol anzeigen (auch nach einem Neustart des Explorers erneut aufrufen).
    pub fn show(&self, icon: HICON, tooltip: &str) {
        self.send(NIM_ADD, icon, tooltip);
    }

    pub fn update(&self, icon: HICON, tooltip: &str) {
        self.send(NIM_MODIFY, icon, tooltip);
    }

    fn send(&self, action: u32, icon: HICON, tooltip: &str) {
        let mut data = base_data(self.hwnd);
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = self.callback_message;
        data.hIcon = icon;
        for (slot, c) in data.szTip.iter_mut().zip(tooltip.encode_utf16().take(127)) {
            *slot = c;
        }
        unsafe { Shell_NotifyIconW(action, &data) };
    }
}

/// Symbol entfernen (beim Beenden).
pub fn remove(hwnd: HWND) {
    let data = base_data(hwnd);
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
}

fn base_data(hwnd: HWND) -> NOTIFYICONDATAW {
    // SAFETY: NOTIFYICONDATAW besteht nur aus Zahlen, Zeigern und Puffern; „alles null“ ist gültig.
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data
}

/// Lädt das passende Bild aus einer eingebetteten `.ico`-Datei; notfalls das Standard-App-Symbol.
pub fn load_icon(ico: &[u8], size: i32) -> HICON {
    let icon = dingdong::ico::best_image(ico, size as u32)
        .map(|image| unsafe { CreateIconFromResourceEx(image.as_ptr(), image.len() as u32, 1, 0x0003_0000, size, size, 0) })
        .unwrap_or(null_mut());
    if icon.is_null() { unsafe { LoadIconW(null_mut(), IDI_APPLICATION) } } else { icon }
}
