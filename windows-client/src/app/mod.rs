//! Steuerung: entscheidet, was wann passiert.
//!
//! - `state`  – der gesamte Zustand (`App`) und der Zustandsautomat (`Phase`)
//! - `gong`   – Ablauf: Termin planen, Vorwarnung, Gong, Aussetzen
//! - `flyout` – was die Klicks im Flyout bewirken
//! - `sync`   – Zeiten laden und Uhr prüfen (im Hintergrund)
//! - `files`  – Einstellungen, Zwischenspeicher, Sounds
//! - `events` – Fenstermeldungen von Windows an die passende Stelle weiterleiten
//! - `log`    – kurzes Protokoll in %APPDATA%\dingDong\dingdong.log

pub mod events;
pub mod files;
pub mod flyout;
pub mod gong;
pub mod log;
pub mod state;
pub mod sync;

use crate::ui::theme::{Fonts, Palette};
use crate::win::{gfx, registry, system, tray, window};
use dingdong::clock::{HOUR, Ticks};
use state::{App, FlyoutState, Look, Phase, PopupState, Schedule, Timer, TrayIcons, Windows};
use std::sync::atomic::{AtomicI64, Ordering};

/// Eigene Meldungen an das Hauptfenster.
pub const MSG_TRAY: u32 = window::WM_APP + 1;
pub const MSG_TIMES_FETCHED: u32 = window::WM_APP + 2;
pub const MSG_CLOCK_CHECKED: u32 = window::WM_APP + 3;

/// Tray-Symbole, passend zu dunkler bzw. heller Taskleiste.
const ICON_DARK: &[u8] = include_bytes!("../../assets/tray-dark.ico");
const ICON_LIGHT: &[u8] = include_bytes!("../../assets/tray-light.ico");
const ICON_RING_DARK: &[u8] = include_bytes!("../../assets/tray-ring-dark.ico");
const ICON_RING_LIGHT: &[u8] = include_bytes!("../../assets/tray-ring-light.ico");

/// Von NTP gemessene Abweichung der PC-Uhr; wird auf jede Zeitabfrage addiert.
static CLOCK_OFFSET: AtomicI64 = AtomicI64::new(0);

/// Aktuelle lokale Uhrzeit, korrigiert um die Abweichung der PC-Uhr.
pub fn now() -> Ticks {
    system::local_now() + CLOCK_OFFSET.load(Ordering::Relaxed)
}

pub fn run() {
    if !system::claim_single_instance("Local\\dingDong-tray") {
        return; // läuft schon
    }
    system::enable_dpi_awareness();
    gfx::start_gdiplus();

    let files = state::Files::locate();
    log::init(&files.log);
    let first_run = !files.settings.exists();
    let (settings, settings_read_at) = files::load_settings(&files);
    let slots = files::read_cached_times(&files);

    events::register_classes();
    let windows = Windows {
        main: window::create(events::MAIN_CLASS, window::Kind::Hidden),
        popup: window::create(events::POPUP_CLASS, window::Kind::Overlay { takes_focus: false }),
        flyout: window::create(events::FLYOUT_CLASS, window::Kind::Overlay { takes_focus: true }),
    };
    let look = current_look();
    for hwnd in [windows.popup, windows.flyout] {
        window::style_overlay(hwnd, look.palette.border);
    }
    let icon_size = system::small_icon_size();
    let tray_icons = TrayIcons {
        normal: [tray::load_icon(ICON_DARK, icon_size), tray::load_icon(ICON_LIGHT, icon_size)],
        ringing: [tray::load_icon(ICON_RING_DARK, icon_size), tray::load_icon(ICON_RING_LIGHT, icon_size)],
    };

    state::install(App {
        tray: tray::Tray { hwnd: windows.main, callback_message: MSG_TRAY },
        windows,
        tray_icons,
        files,
        settings,
        settings_read_at,
        schedule: Schedule { slots, fetched_at: None, next_gong: None, handled_until: 0, skipped: None },
        phase: Phase::Idle,
        player: Default::default(),
        popup: PopupState { size: None, hover: None, animating: false },
        flyout: FlyoutState {
            visible: false,
            hidden_at_ms: 0,
            view: crate::ui::flyout::View::Main,
            hover: None,
            sound_list_open: false,
            confirm_exit: false,
            autostart: false,
            sounds: Vec::new(),
        },
        look,
    });

    if first_run {
        if let Ok(exe) = std::env::current_exe() {
            registry::set_autostart(true, &exe);
            log::write("Erster Start: Autostart eingerichtet");
        }
    }
    state::with_app(|app| {
        gong::show_tray(app);
        gong::reschedule(app);
        sync::fetch_times(app);
        sync::check_clock(app.windows.main);
        if std::env::args().any(|arg| arg == "--test") {
            gong::start_rehearsal(app); // Probelauf direkt beim Start, z. B. zum Vorführen
        }
        window::set_timer(app.windows.main, Timer::RefreshTimes.id(), (6 * HOUR / 10_000) as u32);
        window::set_timer(app.windows.main, Timer::CheckClock.id(), (24 * HOUR / 10_000) as u32);
    });
    log::write(&format!("Gestartet (Version {})", env!("CARGO_PKG_VERSION")));
    window::run_message_loop();
}

/// Design, Skalierung und Schriften so, wie Windows sie gerade eingestellt hat.
pub fn current_look() -> Look {
    let (dark, dpi) = (registry::apps_use_dark_theme(), system::system_dpi());
    Look { dark, taskbar_dark: registry::taskbar_is_dark(), dpi, fonts: Fonts::load(dpi), palette: Palette::new(dark) }
}

/// Windows hat das Design (hell/dunkel) gewechselt.
pub fn on_theme_changed(app: &mut App) {
    let (dark, taskbar_dark) = (registry::apps_use_dark_theme(), registry::taskbar_is_dark());
    app.look.dark = dark;
    app.look.taskbar_dark = taskbar_dark;
    app.look.palette = Palette::new(dark);
    for hwnd in [app.windows.popup, app.windows.flyout] {
        window::set_border_color(hwnd, app.look.palette.border);
        window::redraw(hwnd);
    }
    gong::update_tray(app);
}

/// Setzt die von NTP gemessene Abweichung der PC-Uhr.
pub fn set_clock_offset(offset: Ticks) -> Ticks {
    CLOCK_OFFSET.swap(offset, Ordering::Relaxed)
}
