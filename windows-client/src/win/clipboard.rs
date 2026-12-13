//! Text aus der Zwischenablage lesen (für die Adresse der Online-Liste).

use super::HWND;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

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
            // nie über den Puffer hinaus lesen, auch wenn das Nullzeichen fehlt
            let limit = (GlobalSize(handle) / 2).min(4096);
            let text = (!ptr.is_null()).then(|| {
                // SAFETY: höchstens `limit` Zeichen, und die liegen im gesperrten Puffer.
                let len = (0..limit).find(|&i| *ptr.add(i) == 0).unwrap_or(limit);
                String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
            });
            GlobalUnlock(handle);
            text
        };
        CloseClipboard();
        text
    }
}
