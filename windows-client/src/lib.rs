//! Plattformunabhängiger Kern von dingDong.
//!
//! Alles in dieser Bibliothek ist reines Rust ohne Windows-Aufrufe und damit
//! auf jedem Betriebssystem testbar (`cargo test --lib`). Die Windows-App selbst
//! steckt in `main.rs` und den Ordnern `app/`, `ui/` und `win/`.
//! Überblick: siehe ARCHITEKTUR.md.

pub mod clock;
pub mod motion;
pub mod ntp;
pub mod schedule;
pub mod settings;
pub mod tray_icon;
pub mod url;
