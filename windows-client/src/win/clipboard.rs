//! Text aus der Zwischenablage lesen (für die Adresse der Online-Liste).

use super::HWND;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};

/// Format „Unicode-Text“ (CF_UNICODETEXT).
const UNICODE_TEXT: u32 = 13;

/// Text in der Zwischenablage, höchstens 4096 Zeichen.
pub fn read_text(owner: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(owner) == 0 {
            return None;
        }
        let handle = GetClipboardData(UNICODE_TEXT);
        let text = if handle.is_null() {
            None
        } else {
            let ptr = GlobalLock(handle) as *const u16;
            let text = (!ptr.is_null()).then(|| {
                // SAFETY: CF_UNICODETEXT ist nullterminiert; gelesen wird höchstens bis 4096 Zeichen.
                let len = (0..4096).find(|&i| *ptr.add(i) == 0).unwrap_or(4096);
                String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
            });
            GlobalUnlock(handle);
            text
        };
        CloseClipboard();
        text
    }
}
