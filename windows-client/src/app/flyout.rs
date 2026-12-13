//! Was die Klicks im Flyout bewirken. Aussehen und Aufbau: `ui::flyout`.

use super::state::{App, Draft, Timer};
use super::{files, gong, log, now, sync};
use crate::ui::{self, flyout as view};
use crate::win::{clipboard, registry, system, window};
use dingdong::clock::{DAY, MINUTE, SECOND, Ticks, start_of_day};
use dingdong::schedule::{Change, Dated, Weekly};
use dingdong::settings::{MAX_ENTRIES, Source};
use dingdong::url::{HttpUrl, latest_gist_url};
use std::path::PathBuf;

/// Schrittweite der Uhrzeit-Felder.
const TIME_STEP: i64 = 5;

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

pub fn open(app: &mut App) {
    files::reload_settings_if_changed(app);
    let flyout = &mut app.flyout;
    flyout.sounds = files::list_sounds(&app.files.audio_dir);
    flyout.autostart = registry::autostart_enabled();
    flyout.view = if app.settings.source == Source::Unset { view::View::Welcome } else { view::View::Main };
    flyout.sound_list_open = false;
    flyout.draft = None;
    flyout.hint = None;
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

/// Esc: eine Ansicht zurück, in der Hauptansicht schließen.
pub fn on_escape(app: &mut App) {
    if matches!(app.flyout.view, view::View::Main | view::View::Welcome) {
        close(app);
    } else {
        on_action(app, view::Action::Back);
    }
}

/// Mausrad über dem Flyout (Position in Pixeln): Zahlenfelder hoch- oder runterzählen.
pub fn on_wheel(app: &mut App, direction: i32, x: i32, y: i32) {
    let scale = app.look.scale();
    if let Some(action) = view::wheel_action_at(app, now(), x as f32 / scale, y as f32 / scale, direction) {
        on_action(app, action);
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
        Back => {
            let previous = match app.flyout.view {
                view::View::AddChange => view::View::Times,
                view::View::Times => view::View::Setup,
                _ => view::View::Main,
            };
            switch_view(app, previous);
        }
        OpenTimes => switch_view(app, view::View::Times),
        ChooseSource(source) => choose_source(app, source),
        SetGongMinutes(minutes) => {
            app.settings.gong_minutes = minutes;
            settings_changed(app);
        }
        MeetingDay(i, step) => {
            if let Some(m) = app.settings.meetings.get_mut(i) {
                m.weekday = (m.weekday as i32 + step).rem_euclid(7) as u8;
                settings_changed(app);
            }
        }
        MeetingTime(i, step) => {
            if let Some(m) = app.settings.meetings.get_mut(i) {
                m.start = step_time_of_day(m.start, step);
                settings_changed(app);
            }
        }
        RemoveMeeting(i) => {
            if i < app.settings.meetings.len() {
                app.settings.meetings.remove(i);
                settings_changed(app);
            }
        }
        AddMeeting => {
            let meetings = &mut app.settings.meetings;
            if meetings.len() < MAX_ENTRIES {
                // Vorschlag: Do 19:00, weitere zwei Tage nach dem letzten
                let next = meetings.last().map_or(Weekly { weekday: 3, start: 19 * 3600 }, |m| Weekly { weekday: (m.weekday + 2) % 7, start: m.start });
                meetings.push(next);
                settings_changed(app);
            }
        }
        PasteUrl => paste_url(app),
        OpenBuilder => {
            close(app);
            return Some(Followup::Open(PathBuf::from(view::BUILDER_URL)));
        }
        RemoveChange(i) => {
            if i < app.settings.changes.len() {
                app.settings.changes.remove(i);
                settings_changed(app);
            }
        }
        NewChange => {
            let choices = gong::timetable(app).upcoming(gong::gong_offset(app), now(), 6);
            let new_start = choices.first().map_or(start_of_day(now()) + DAY + 19 * dingdong::clock::HOUR, |c| c.start_at);
            app.flyout.draft = Some(Draft { choices, chosen: 0, moved: true, new_start, note: 0 });
            switch_view(app, view::View::AddChange);
        }
        ChooseOccurrence(i) => {
            if let Some(draft) = &mut app.flyout.draft {
                if let Some(choice) = draft.choices.get(i) {
                    draft.chosen = i;
                    draft.new_start = choice.start_at;
                }
            }
        }
        SetMoved(moved) => {
            if let Some(draft) = &mut app.flyout.draft {
                draft.moved = moved;
            }
        }
        DraftDay(step) => {
            let today = start_of_day(now());
            if let Some(draft) = &mut app.flyout.draft {
                let moved = draft.new_start + step as Ticks * DAY;
                if moved >= today && moved < today + 400 * DAY {
                    draft.new_start = moved;
                }
            }
        }
        DraftTime(step) => {
            if let Some(draft) = &mut app.flyout.draft {
                let day = start_of_day(draft.new_start);
                let seconds = ((draft.new_start - day) / SECOND) as u32;
                draft.new_start = day + step_time_of_day(seconds, step) as Ticks * SECOND;
            }
        }
        SetNote(i) => {
            if let Some(draft) = &mut app.flyout.draft {
                draft.note = i.min(view::NOTES.len() - 1);
            }
        }
        SaveChange => {
            if let Some(change) = app.flyout.draft.take().and_then(|d| draft_to_change(&d)) {
                log::write(&format!("Ausnahme eingetragen: {}", view::change_label(&change)));
                app.settings.changes.push(change);
                settings_changed(app);
            }
            switch_view(app, view::View::Times);
        }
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
        RefreshTimes => {
            app.flyout.hint = None;
            sync::fetch_times(app);
        }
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
    if view != view::View::AddChange {
        app.flyout.draft = None;
    }
    app.flyout.hint = None;
    app.flyout.view = view;
    app.flyout.sound_list_open = false;
    app.flyout.confirm_exit = false;
    app.flyout.hover = None;
}

/// Einstellungen speichern und den nächsten Termin neu bestimmen.
fn settings_changed(app: &mut App) {
    files::save_settings(app);
    gong::reschedule(app);
}

fn choose_source(app: &mut App, source: Source) {
    let first_time = app.flyout.view == view::View::Welcome;
    if app.settings.source != source {
        app.settings.source = source;
        log::write(match source {
            Source::Local => "Quelle: hier am PC",
            _ => "Quelle: Online-Liste",
        });
        app.schedule.fetched_at = None;
        app.schedule.fetch_failed = false;
        settings_changed(app);
        sync::fetch_times(app);
    }
    if first_time {
        switch_view(app, view::View::Times);
    }
}

/// Adresse der Online-Liste aus der Zwischenablage übernehmen.
fn paste_url(app: &mut App) {
    let text = clipboard::read_text(app.windows.flyout).unwrap_or_default();
    let url = latest_gist_url(text.trim());
    if HttpUrl::parse(&url).is_none() || url.contains(char::is_whitespace) {
        app.flyout.hint = Some("Keine Internetadresse in der Zwischenablage".into());
        return;
    }
    app.flyout.hint = None;
    log::write(&format!("Neue Adresse der Online-Liste: {url}"));
    app.settings.url = url;
    app.schedule.online = Default::default();
    app.schedule.fetched_at = None;
    app.schedule.fetch_failed = false;
    settings_changed(app);
    sync::fetch_times(app);
}

/// Uhrzeit um `step` × 5 Minuten verstellen, auf 5 Minuten gerundet, über Mitternacht hinweg.
fn step_time_of_day(seconds: u32, step: i32) -> u32 {
    let minutes = seconds as i64 / 60;
    let rounded = minutes - minutes.rem_euclid(TIME_STEP);
    let target = if step < 0 && rounded != minutes { rounded } else { rounded + step as i64 * TIME_STEP };
    (target.rem_euclid(24 * 60) * (MINUTE / SECOND)) as u32
}

fn draft_to_change(draft: &Draft) -> Option<Change> {
    let chosen = draft.choices.get(draft.chosen)?;
    let dated = |t: Ticks| Dated { day: start_of_day(t) / DAY, start: ((t - start_of_day(t)) / SECOND) as u32 };
    Some(Change {
        skip: Some(dated(chosen.start_at)),
        add: draft.moved.then(|| dated(draft.new_start)),
        note: view::NOTES[draft.note].0.to_string(),
    })
}

/// Erledigt, was nach dem Klick noch ansteht (außerhalb des Zustandszugriffs).
pub fn run_followup(followup: Followup, main: crate::win::HWND) {
    match followup {
        Followup::Open(path) => system::open(&path),
        Followup::Exit => window::close(main),
    }
}

#[cfg(test)]
mod tests {
    use super::step_time_of_day;

    const fn hm(h: u32, m: u32) -> u32 {
        h * 3600 + m * 60
    }

    #[test]
    fn time_steps_by_five_minutes() {
        assert_eq!(step_time_of_day(hm(19, 0), 1), hm(19, 5));
        assert_eq!(step_time_of_day(hm(19, 0), -1), hm(18, 55));
        // krumme Zeit rastet erst auf 5 Minuten ein
        assert_eq!(step_time_of_day(hm(18, 58), 1), hm(19, 0));
        assert_eq!(step_time_of_day(hm(18, 58), -1), hm(18, 55));
        // über Mitternacht
        assert_eq!(step_time_of_day(hm(23, 55), 1), 0);
        assert_eq!(step_time_of_day(0, -1), hm(23, 55));
    }
}
