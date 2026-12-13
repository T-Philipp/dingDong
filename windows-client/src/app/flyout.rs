//! Was die Klicks im Flyout bewirken. Aussehen und Aufbau: `ui::flyout`.

use super::state::{App, Timer};
use super::{files, gong, log, now, sync};
use crate::ui::{self, flyout as view};
use crate::win::{registry, system, window};
use std::path::PathBuf;

/// Was nach einem Klick noch zu tun ist, wenn der Zustand wieder frei ist.
/// (Dateien öffnen und Beenden lösen weitere Fenstermeldungen aus.)
pub enum Followup {
    Open(PathBuf),
    Exit,
}

/// Klick aufs Tray-Symbol: Flyout öffnen bzw. schließen.
pub fn toggle(app: &mut App) {
    if app.flyout.visible {
        close(app);
    } else if system::uptime_ms().saturating_sub(app.flyout.hidden_at_ms) > 400 {
        // (Das Flyout schließt sich beim Klick aufs Symbol schon selbst; nicht gleich wieder öffnen.)
        open(app);
    }
}

fn open(app: &mut App) {
    files::reload_settings_if_changed(app);
    let flyout = &mut app.flyout;
    flyout.sounds = files::list_sounds(&app.files.audio_dir);
    flyout.autostart = registry::autostart_enabled();
    flyout.view = view::View::Main;
    flyout.sound_list_open = false;
    flyout.confirm_exit = false;
    flyout.hover = None;
    flyout.visible = true;
    relayout(app);
    window::activate(app.windows.flyout);
    window::set_timer(app.windows.main, Timer::FlyoutRefresh.id(), 5000);
}

pub fn close(app: &mut App) {
    if !app.flyout.visible {
        return;
    }
    app.flyout.visible = false;
    app.flyout.hidden_at_ms = system::uptime_ms();
    window::kill_timer(app.windows.main, Timer::FlyoutRefresh.id());
    window::hide(app.windows.flyout);
}

/// Größe an den Inhalt anpassen und neu zeichnen.
fn relayout(app: &App) {
    let height = view::layout(app, now()).height;
    ui::place_bottom_right(app.windows.flyout, (view::WIDTH, height), app.look.scale());
    window::redraw(app.windows.flyout);
}

/// Esc: aus der Einrichtung zurück, sonst schließen.
pub fn on_escape(app: &mut App) {
    if app.flyout.view == view::View::Setup {
        on_action(app, view::Action::Back);
    } else {
        close(app);
    }
}

/// Maus über dem Flyout (Position in Pixeln).
pub fn on_hover(app: &mut App, position: Option<(i32, i32)>) {
    let scale = app.look.scale();
    let hover = position.and_then(|(x, y)| view::action_at(app, now(), x as f32 / scale, y as f32 / scale));
    if hover != app.flyout.hover {
        app.flyout.hover = hover;
        window::redraw(app.windows.flyout);
    }
}

/// Klick ins Flyout (Position in Pixeln).
pub fn on_click(app: &mut App, x: i32, y: i32) -> Option<Followup> {
    let scale = app.look.scale();
    let action = view::action_at(app, now(), x as f32 / scale, y as f32 / scale)?;
    on_action(app, action)
}

fn on_action(app: &mut App, action: view::Action) -> Option<Followup> {
    use view::Action::*;
    match action {
        PlayOrStop => gong::play_or_stop(app),
        ToggleSkip => gong::toggle_skip(app),
        OpenSetup => switch_view(app, view::View::Setup),
        Back => switch_view(app, view::View::Main),
        SetLead(minutes) => {
            app.settings.lead_minutes = minutes;
            files::save_settings(app);
            gong::reschedule(app);
        }
        ToggleSoundList => app.flyout.sound_list_open = !app.flyout.sound_list_open,
        PickSound(index) => {
            app.settings.sound = match index {
                0 => String::new(),
                n => app.flyout.sounds.get(n - 1).cloned().unwrap_or_default(),
            };
            app.flyout.sound_list_open = false;
            files::save_settings(app);
        }
        ToggleAutostart => {
            if let Ok(exe) = std::env::current_exe() {
                registry::set_autostart(!app.flyout.autostart, &exe);
            }
            app.flyout.autostart = registry::autostart_enabled();
        }
        StartRehearsal => {
            close(app);
            gong::start_rehearsal(app);
            return None;
        }
        RefreshTimes => sync::fetch_times(app),
        OpenSettingsFile => {
            close(app);
            return Some(Followup::Open(app.files.settings.clone()));
        }
        OpenSoundFolder => {
            close(app);
            let _ = std::fs::create_dir_all(&app.files.audio_dir);
            return Some(Followup::Open(app.files.audio_dir.clone()));
        }
        OpenLog => {
            close(app);
            log::write("Log geöffnet");
            return Some(Followup::Open(app.files.log.clone()));
        }
        AskExit => app.flyout.confirm_exit = true,
        CancelExit => app.flyout.confirm_exit = false,
        ConfirmExit => return Some(Followup::Exit),
    }
    if app.flyout.visible {
        relayout(app);
    }
    None
}

fn switch_view(app: &mut App, view: view::View) {
    app.flyout.view = view;
    app.flyout.sound_list_open = false;
    app.flyout.confirm_exit = false;
    app.flyout.hover = None;
}

/// Erledigt, was nach dem Klick noch ansteht (außerhalb des Zustandszugriffs).
pub fn run_followup(followup: Followup, main: crate::win::HWND) {
    match followup {
        Followup::Open(path) => system::open(&path),
        Followup::Exit => window::close(main),
    }
}
