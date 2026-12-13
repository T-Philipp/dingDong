//! dingDong für Windows: Tray-App, die vor den Zusammenkünften einen Gong abspielt.
//!
//! Aufbau (Details in ARCHITEKTUR.md):
//! - `dingdong` (lib.rs) – plattformunabhängiger Kern: Zeitrechnung, Zeiten, Einstellungen
//! - `app/`              – Steuerung: was wann passiert
//! - `ui/`               – Oberfläche: Hinweisfenster und Flyout zeichnen
//! - `win/`              – sichere Hüllen um die Windows-API (nur hier steht `unsafe`)

#![windows_subsystem = "windows"]

mod app;
mod ui;
mod win;

fn main() {
    app::run();
}
