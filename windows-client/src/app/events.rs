//! Fenstermeldungen von Windows an die passende Stelle weiterleiten.
//!
//! Drei Fenster: das unsichtbare Hauptfenster (Tray, Timer, Systemmeldungen),
//! das Hinweisfenster und das Flyout.

use super::state::{Timer, with_app};
use super::{MSG_CLOCK_CHECKED, MSG_TIMES_FETCHED, MSG_TRAY, flyout, gong, log, now, sync};
use crate::ui;
use crate::win::window::{self, Message, window_procedure};
use crate::win::{audio, gfx, tray};
use std::sync::OnceLock;

pub const MAIN_CLASS: &str = "dingDongMain";
pub const POPUP_CLASS: &str = "dingDongPopup";
pub const FLYOUT_CLASS: &str = "dingDongFlyout";

window_procedure!(main_procedure => on_main_message);
window_procedure!(popup_procedure => on_popup_message);
window_procedure!(flyout_procedure => on_flyout_message);

/// Meldung, die Windows nach einem Neustart des Explorers schickt (Tray-Symbol neu anmelden).
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

pub fn register_classes() {
    window::register_class(MAIN_CLASS, main_procedure, false);
    window::register_class(POPUP_CLASS, popup_procedure, true);
    window::register_class(FLYOUT_CLASS, flyout_procedure, true);
    let _ = TASKBAR_CREATED.set(window::register_message("TaskbarCreated"));
}

/// Rückgabe `None` = Windows-Standardverhalten.
fn on_main_message(m: &Message) -> Option<isize> {
    match m.id {
        MSG_TRAY => {
            let event = (m.lparam as u32) & 0xFFFF;
            if event == window::WM_LBUTTONUP || event == window::WM_RBUTTONUP {
                with_app(flyout::toggle);
            }
        }
        window::WM_TIMER => {
            with_app(|app| match Timer::from_id(m.wparam) {
                Some(Timer::Schedule) => {
                    super::files::reload_settings_if_changed(app);
                    gong::reschedule(app);
                }
                Some(Timer::Countdown) => gong::on_countdown(app),
                Some(Timer::Gong) => gong::on_gong_timer(app),
                Some(Timer::CloseNotice) => gong::close_popup(app),
                Some(Timer::RefreshTimes) => {
                    super::files::reload_settings_if_changed(app);
                    sync::fetch_times(app);
                }
                Some(Timer::CheckClock) => sync::check_clock(app.windows.main),
                Some(Timer::Animation) => window::redraw(app.windows.popup),
                Some(Timer::FlyoutRefresh) => window::redraw(app.windows.flyout),
                None => {}
            });
        }
        audio::FINISHED_MESSAGE => {
            with_app(gong::on_playback_finished);
        }
        MSG_TIMES_FETCHED => {
            with_app(|app| sync::on_times_fetched(app, m.wparam != 0));
        }
        MSG_CLOCK_CHECKED | window::WM_TIMECHANGE => {
            with_app(gong::on_clock_changed);
        }
        window::WM_POWERBROADCAST => {
            if m.is_resume() {
                log::write("Aus Standby aufgewacht");
                with_app(|app| {
                    gong::on_clock_changed(app);
                    sync::fetch_times(app);
                });
            }
            return Some(1);
        }
        window::WM_SETTINGCHANGE => {
            if m.setting_name().as_deref() == Some("ImmersiveColorSet") {
                with_app(super::on_theme_changed);
            }
            return None;
        }
        window::WM_DESTROY => {
            tray::remove(m.hwnd);
            with_app(|app| app.player.finished());
            window::quit();
        }
        window::WM_DPICHANGED => {
            with_app(super::rebuild_tray_icons); // andere Skalierung → Symbol neu zeichnen
            return None;
        }
        id if Some(&id) == TASKBAR_CREATED.get() => {
            with_app(|app| {
                super::rebuild_tray_icons(app);
                gong::show_tray(app);
            });
        }
        _ => return None,
    }
    Some(0)
}

fn on_popup_message(m: &Message) -> Option<isize> {
    match m.id {
        window::WM_ERASEBKGND => return Some(1),
        window::WM_MOUSEACTIVATE => return Some(window::MA_NOACTIVATE as isize), // nie den Fokus stehlen
        window::WM_PAINT => {
            let painted = with_app(|app| {
                gfx::paint(m.hwnd, app.look.dpi, |canvas| ui::popup::draw(app, canvas, now(), gong::animation_clock()))
            });
            painted?; // Zustand belegt: dann räumt Windows die Zeichenanforderung auf
        }
        window::WM_MOUSEMOVE => {
            with_app(|app| gong::on_popup_hover(app, Some(m.mouse_position())));
            window::notify_mouse_leave(m.hwnd);
        }
        window::WM_MOUSELEAVE => {
            with_app(|app| gong::on_popup_hover(app, None));
        }
        window::WM_LBUTTONUP => {
            let (x, y) = m.mouse_position();
            with_app(|app| gong::on_popup_click(app, x, y));
        }
        _ => return None,
    }
    Some(0)
}

fn on_flyout_message(m: &Message) -> Option<isize> {
    match m.id {
        window::WM_ERASEBKGND => return Some(1),
        window::WM_PAINT => {
            let painted = with_app(|app| gfx::paint(m.hwnd, app.look.dpi, |canvas| ui::flyout::draw(app, canvas, now())));
            painted?;
        }
        window::WM_ACTIVATE if m.is_deactivation() => {
            with_app(flyout::close); // Klick daneben schließt das Flyout
        }
        window::WM_KEYDOWN if m.wparam == 0x1B => {
            with_app(flyout::on_escape); // Esc
        }
        window::WM_MOUSEMOVE => {
            with_app(|app| flyout::on_hover(app, Some(m.mouse_position())));
            window::notify_mouse_leave(m.hwnd);
        }
        window::WM_MOUSELEAVE => {
            with_app(|app| flyout::on_hover(app, None));
        }
        window::WM_MOUSEWHEEL => {
            let (direction, (x, y)) = m.wheel();
            with_app(|app| flyout::on_wheel(app, direction, x, y));
        }
        window::WM_LBUTTONUP => {
            let (x, y) = m.mouse_position();
            if let Some((followup, main)) = with_app(|app| flyout::on_click(app, x, y).map(|f| (f, app.windows.main))).flatten() {
                flyout::run_followup(followup, main);
            }
        }
        _ => return None,
    }
    Some(0)
}
