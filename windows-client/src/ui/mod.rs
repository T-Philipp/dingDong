//! Oberfläche: was angezeigt wird und wo man klicken kann.
//!
//! Die Module hier entscheiden nichts. Sie lesen den Zustand (`App`), zeichnen ihn
//! und übersetzen Klicks in Aktionen. Was eine Aktion bewirkt, steht in `app/`.

pub mod flyout;
pub mod popup;
pub mod theme;

/// Platziert ein Fenster unten rechts im Arbeitsbereich des Hauptmonitors
/// (über der Taskleiste, nie auf dem Beamer). Größe in DIP.
pub fn place_bottom_right(hwnd: crate::win::HWND, size: (i32, i32), scale: f32) {
    let (w, h) = ((size.0 as f32 * scale) as i32, (size.1 as f32 * scale) as i32);
    let margin = (12.0 * scale) as i32;
    let (_, _, right, bottom) = crate::win::system::work_area();
    crate::win::window::show_at(hwnd, right - w - margin, bottom - h - margin, w, h);
}
