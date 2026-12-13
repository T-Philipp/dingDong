//! Registry: Autostart und Hell/Dunkel-Einstellung von Windows.

use super::wide;
use std::path::Path;
use std::ptr::null_mut;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const THEME_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const APP_NAME: &str = "dingDong";

/// Startet dingDong bei der Anmeldung?
pub fn autostart_enabled() -> bool {
    let (key, name) = (wide(RUN_KEY), wide(APP_NAME));
    let mut size = 0u32;
    let status = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut size) };
    status == 0
}

/// Trägt `exe` in den Autostart des Benutzers ein oder entfernt ihn.
pub fn set_autostart(enabled: bool, exe: &Path) {
    let (key, name) = (wide(RUN_KEY), wide(APP_NAME));
    unsafe {
        if enabled {
            let value = wide(&format!("\"{}\"", exe.display()));
            let bytes = (value.len() * 2) as u32;
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, value.as_ptr().cast(), bytes);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
        }
    }
}

/// Nutzen Apps das dunkle Design?
pub fn apps_use_dark_theme() -> bool {
    read_theme_flag("AppsUseLightTheme") == Some(0)
}

/// Ist die Taskleiste dunkel? (bestimmt die Farbe des Tray-Icons)
pub fn taskbar_is_dark() -> bool {
    read_theme_flag("SystemUsesLightTheme") == Some(0)
}

fn read_theme_flag(name: &str) -> Option<u32> {
    let (key, name) = (wide(THEME_KEY), wide(name));
    let (mut value, mut size) = (0u32, 4u32);
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&raw mut value).cast(), &mut size)
    };
    (status == 0).then_some(value)
}
