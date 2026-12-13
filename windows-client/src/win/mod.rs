//! Sichere Hüllen um die Windows-API.
//!
//! Nur in diesem Ordner steht `unsafe`. Der restliche Code (`app/`, `ui/`)
//! ruft ausschließlich die Funktionen hier auf und bleibt normales Rust.
//! Jede Funktion kapselt genau einen Windows-Vorgang und ist für sich lesbar.

pub mod audio;
pub mod clipboard;
pub mod gfx;
pub mod http;
pub mod registry;
pub mod system;
pub mod tray;
pub mod window;

pub use windows_sys::Win32::Foundation::HWND;
pub use windows_sys::Win32::UI::WindowsAndMessaging::HICON;

/// Rust-Text → nullterminierter UTF-16-Text, wie ihn Windows erwartet.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Nullterminierten UTF-16-Text aus einem Puffer lesen.
pub fn from_wide(buffer: &[u16]) -> String {
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..len])
}
