//! Hintergrundaufgaben: Zeiten vom Server laden und die PC-Uhr per NTP prüfen.
//!
//! Beides läuft in eigenen Threads, damit die Oberfläche nie hängt. Das Ergebnis
//! meldet der Thread per Fenstermeldung an das Hauptfenster zurück.

use super::state::App;
use super::{MSG_CLOCK_CHECKED, MSG_TIMES_FETCHED, gong, log, now};
use crate::win::window::SendableWindow;
use crate::win::{HWND, http};
use dingdong::clock::SECOND;
use dingdong::schedule::Timetable;
use dingdong::settings::Source;

/// Lädt die Zeiten neu und speichert sie bei Erfolg im Zwischenspeicher.
pub fn fetch_times(app: &App) {
    if app.settings.source != Source::Online || app.settings.url.is_empty() {
        return; // Zeiten stehen am PC, nichts zu laden
    }
    let url = app.settings.url.clone();
    let cache = app.files.times_cache.clone();
    let main = SendableWindow(app.windows.main);
    std::thread::spawn(move || {
        let ok = match http::get(&url) {
            Ok(json) if !Timetable::parse(&json).is_empty() => std::fs::write(&cache, json).is_ok(),
            Ok(_) => {
                log::write(&format!("{url}: keine gültigen Zeiten enthalten"));
                false
            }
            Err(error) => {
                log::write(&format!("Zeiten abrufen fehlgeschlagen ({url}): {error}"));
                false
            }
        };
        main.post(MSG_TIMES_FETCHED, ok as usize);
    });
}

pub fn on_times_fetched(app: &mut App, ok: bool) {
    if ok {
        app.schedule.online = super::files::read_cached_times(&app.files);
        app.schedule.fetched_at = Some(now());
    }
    app.schedule.fetch_failed = !ok;
    gong::reschedule(app);
}

/// Misst die Abweichung der PC-Uhr; die App rechnet danach mit korrigierter Zeit.
pub fn check_clock(main: HWND) {
    let main = SendableWindow(main);
    std::thread::spawn(move || match dingdong::ntp::measure_offset() {
        Some(offset) => {
            let previous = super::set_clock_offset(offset);
            if (offset - previous).abs() > SECOND {
                log::write(&format!("PC-Uhr weicht um {:.1} s ab, wird ausgeglichen", offset as f64 / SECOND as f64));
            }
            main.post(MSG_CLOCK_CHECKED, 0);
        }
        None => log::write("NTP nicht erreichbar, nutze PC-Uhr"),
    });
}
