//! Ablauf rund um den Gong.
//!
//! ```text
//!  Idle ──(Vorwarnzeit erreicht)──▶ Warning ──(Gong-Zeitpunkt)──▶ Playing ──(fertig)──▶ Idle
//!                                     │  └─ Aussetzen ─────────────────────────────────▶ Idle
//!                                     └─ Probelauf endet ──▶ Notice ──(5 s)──▶ Idle
//!                                                  Fehler beim Abspielen ──▶ Notice (bis „Schließen“)
//! ```
//!
//! Zwischen den Terminen schläft der Prozess. Geweckt wird er höchstens stündlich
//! zum Nachrechnen, damit Standby, Zeitumstellung oder Uhrkorrekturen nie stören.

use super::state::{App, Notice, Phase, Skip, Timer, Warning};
use super::{files, log, now};
use crate::ui::{self, popup};
use crate::win::{system, window};
use dingdong::clock::{DAY, HOUR, MINUTE, SECOND, Ticks, format_day_time, start_of_day};
use dingdong::schedule::Timetable;
use dingdong::settings::Source;

/// So lange darf ein Gong-Timer zu spät kommen, bevor der Termin als verpasst gilt.
const MISSED_AFTER: Ticks = 3 * SECOND;

fn ms(ticks: Ticks) -> u32 {
    (ticks / 10_000).clamp(1, u32::MAX as Ticks) as u32
}

// ───────────────────────── Planen ─────────────────────────

/// Alle geltenden Termine: Online-Liste bzw. am PC eingetragene, plus die Ausnahmen vom PC.
pub fn timetable(app: &App) -> Timetable {
    let base = match app.settings.source {
        Source::Online => app.schedule.online.clone(),
        Source::Local => Timetable { weekly: app.settings.meetings.clone(), changes: Vec::new() },
        Source::Unset => Timetable::default(),
    };
    base.with_changes(&app.settings.changes)
}

/// Abstand zwischen Gong und Beginn der Zusammenkunft.
pub fn gong_offset(app: &App) -> Ticks {
    app.settings.gong_minutes as Ticks * MINUTE
}

/// Bestimmt den nächsten Termin und stellt den Wecker.
pub fn reschedule(app: &mut App) {
    window::kill_timer(app.windows.main, Timer::Schedule.id());
    let now = now();
    if app.schedule.skipped.as_ref().is_some_and(|s| now > s.gong_at) {
        app.schedule.skipped = None; // ausgesetzter Termin ist vorbei
    }
    if app.settings.drop_past_changes(start_of_day(now) / DAY) {
        files::save_settings(app); // erledigte Ausnahmen aufräumen
    }
    let table = timetable(app);
    app.schedule.next = table.next(gong_offset(app), now, app.schedule.handled_until);
    if let Phase::Warning(w) = &app.phase {
        // Gilt der vorgewarnte Termin noch? (Geprüft unabhängig von der Uhrzeit, damit
        // ein Neuplanen in den Millisekunden um den Gong herum ihn nicht abbricht.)
        let still_planned = table.next(gong_offset(app), w.gong_at - 1, app.schedule.handled_until).is_some_and(|o| o.gong_at == w.gong_at);
        if !w.rehearsal && !still_planned {
            // Termin wurde während der Vorwarnung geändert oder abgesagt
            log::write("Vorwarnung beendet: Termin geändert");
            close_popup(app); // plant danach neu
            return;
        }
    }
    update_tray(app);
    if app.flyout.visible {
        window::redraw(app.windows.flyout);
    }

    let (Phase::Idle, Some(gong_at)) = (&app.phase, app.schedule.next_gong()) else { return };
    let warn_at = gong_at - app.settings.lead_minutes as Ticks * MINUTE;
    if now >= warn_at {
        start_warning(app, gong_at, false);
    } else {
        // höchstens eine Stunde schlafen, dann neu rechnen
        let wait = (warn_at - now).clamp(50 * 10_000, HOUR);
        window::set_timer(app.windows.main, Timer::Schedule.id(), ms(wait));
    }
}

// ───────────────────────── Vorwarnung ─────────────────────────

pub fn start_rehearsal(app: &mut App) {
    if matches!(app.phase, Phase::Idle) {
        start_warning(app, now() + popup::REHEARSAL_LEAD, true);
    }
}

fn start_warning(app: &mut App, gong_at: Ticks, rehearsal: bool) {
    app.phase = Phase::Warning(Warning { gong_at, acknowledged: false, rehearsal, expanded: false });
    if app.settings.lead_minutes == 0 && !rehearsal {
        ring(app); // ohne Vorwarnung direkt läuten
        return;
    }
    log::write(if rehearsal { "Probelauf gestartet" } else { "Vorwarnung angezeigt" });
    update_tray(app);
    window::set_timer(app.windows.main, Timer::Countdown.id(), 1000);
    arm_gong_timer(app);
    update_popup(app);
}

/// Stellt den Timer exakt auf den Gong-Zeitpunkt.
fn arm_gong_timer(app: &App) {
    if let Phase::Warning(w) = &app.phase {
        window::set_timer(app.windows.main, Timer::Gong.id(), ms(w.gong_at - now()));
    }
}

/// Sekündlich während der Vorwarnung.
pub fn on_countdown(app: &mut App) {
    if let Phase::Warning(w) = &app.phase {
        if now() > w.gong_at + MISSED_AFTER {
            missed(app);
            return;
        }
    }
    update_popup(app);
}

pub fn on_gong_timer(app: &mut App) {
    window::kill_timer(app.windows.main, Timer::Gong.id());
    let Phase::Warning(w) = &app.phase else { return };
    if now() + 20 * 10_000 < w.gong_at {
        arm_gong_timer(app); // Timer kam zu früh (z. B. nach einer Uhrkorrektur)
    } else {
        ring(app);
    }
}

/// Die Uhr hat sich geändert (Zeitumstellung, NTP-Korrektur, Standby): neu rechnen.
pub fn on_clock_changed(app: &mut App) {
    match &app.phase {
        Phase::Idle => reschedule(app),
        Phase::Warning(w) if now() > w.gong_at + MISSED_AFTER => missed(app),
        Phase::Warning(_) => arm_gong_timer(app),
        _ => {}
    }
}

fn missed(app: &mut App) {
    if let Phase::Warning(w) = &app.phase {
        log::write("Gong verpasst (Standby oder Zeitsprung)");
        if !w.rehearsal {
            app.schedule.handled_until = w.gong_at;
        }
    }
    close_popup(app);
}

// ───────────────────────── Gong ─────────────────────────

fn ring(app: &mut App) {
    window::kill_timer(app.windows.main, Timer::Countdown.id());
    window::kill_timer(app.windows.main, Timer::Gong.id());
    let Phase::Warning(w) = &app.phase else { return };
    if w.rehearsal {
        show_notice(app, "Probelauf beendet", "Jetzt wäre der Gong gekommen.", false);
        return;
    }
    app.schedule.handled_until = w.gong_at;
    // Läuft schon ein von Hand gestarteter Gong, zählt der als geplanter.
    let started = if app.player.playing { Ok(()) } else { start_playback(app) };
    match started {
        Ok(()) => {
            log::write("Gong abgespielt");
            app.phase = Phase::Playing;
            update_tray(app);
            if app.settings.lead_minutes > 0 {
                update_popup(app);
            }
        }
        Err(error) => {
            log::write(&format!("Wiedergabe fehlgeschlagen: {error}"));
            show_notice(app, "Fehler", &format!("Gong konnte nicht abgespielt werden: {error}"), true);
        }
    }
}

fn start_playback(app: &mut App) -> Result<(), String> {
    let file = files::sound_file(app);
    app.player.play(&file, app.windows.main)
}

/// „Jetzt abspielen“ bzw. „Stoppen“ aus dem Flyout.
pub fn play_or_stop(app: &mut App) {
    if app.player.playing {
        app.player.stop();
    } else if let Err(error) = start_playback(app) {
        log::write(&format!("Wiedergabe fehlgeschlagen: {error}"));
    }
}

/// Windows meldet: Wiedergabe beendet (oder gestoppt).
pub fn on_playback_finished(app: &mut App) {
    app.player.finished();
    if matches!(app.phase, Phase::Playing) {
        close_popup(app); // nach dem Gong sofort weg – die Zusammenkunft beginnt
    }
    if app.flyout.visible {
        window::redraw(app.windows.flyout);
    }
}

// ───────────────────────── Aussetzen ─────────────────────────

/// „Aussetzen“ bzw. „Doch läuten“. Während einer Vorwarnung betrifft es diesen Gong.
pub fn toggle_skip(app: &mut App) {
    if let Some(skip) = app.schedule.skipped.take() {
        app.schedule.handled_until = skip.previous_handled_until;
        log::write("Aussetzen zurückgenommen");
        reschedule(app);
        return;
    }
    let warning = match &app.phase {
        Phase::Warning(w) if !w.rehearsal => Some(w.gong_at),
        _ => None,
    };
    let Some(gong_at) = warning.or(app.schedule.next_gong()) else { return };
    app.schedule.skipped = Some(Skip { gong_at, previous_handled_until: app.schedule.handled_until });
    app.schedule.handled_until = gong_at;
    log::write(&format!("Gong {} ausgesetzt", format_day_time(gong_at)));
    if warning.is_some() {
        close_popup(app);
    } else {
        reschedule(app);
    }
}

// ───────────────────────── Hinweisfenster ─────────────────────────

/// Abschlussmeldung; schließt sich nach 5 s (Fehler: nach 60 s oder per Klick).
fn show_notice(app: &mut App, title: &str, message: &str, is_error: bool) {
    window::kill_timer(app.windows.main, Timer::Countdown.id());
    window::kill_timer(app.windows.main, Timer::Gong.id());
    app.phase = Phase::Notice(Notice { title: title.into(), message: message.into(), is_error });
    update_tray(app);
    update_popup(app);
    window::set_timer(app.windows.main, Timer::CloseNotice.id(), if is_error { 60_000 } else { 5_000 });
}

pub fn close_popup(app: &mut App) {
    for timer in [Timer::CloseNotice, Timer::Countdown, Timer::Gong, Timer::Animation] {
        window::kill_timer(app.windows.main, timer.id());
    }
    window::hide(app.windows.popup);
    app.popup.size = None;
    app.popup.animating = false;
    app.phase = Phase::Idle;
    reschedule(app);
}

/// Passt Größe, Position und Animation des Hinweisfensters an den Zustand an.
pub fn update_popup(app: &mut App) {
    let Some(mode) = popup::mode(app, now()) else { return };
    let size = popup::size(app, mode);
    if app.popup.size != Some(size) {
        ui::place_bottom_right(app.windows.popup, size, app.look.scale());
        app.popup.size = Some(size);
        app.popup.hover = None;
    }
    let animate = popup::is_animated(mode);
    if animate != app.popup.animating {
        if animate {
            window::set_timer(app.windows.main, Timer::Animation.id(), 33); // ~30 Bilder/s
        } else {
            window::kill_timer(app.windows.main, Timer::Animation.id());
        }
        app.popup.animating = animate;
    }
    window::redraw(app.windows.popup);
}

/// Klick ins Hinweisfenster (Position in Pixeln).
pub fn on_popup_click(app: &mut App, x: i32, y: i32) {
    let Some(mode) = popup::mode(app, now()) else { return };
    if mode == popup::Mode::Compact {
        // Klick auf die kleine Anzeige klappt sie wieder auf
        if let Phase::Warning(w) = &mut app.phase {
            w.expanded = true;
        }
        update_popup(app);
        return;
    }
    let scale = app.look.scale();
    match popup::button_at(app, mode, x as f32 / scale, y as f32 / scale) {
        Some(popup::Button::Acknowledge) => {
            if let Phase::Warning(w) = &mut app.phase {
                w.acknowledged = true;
                w.expanded = false;
            }
            update_popup(app);
        }
        Some(popup::Button::Skip) => toggle_skip(app),
        Some(popup::Button::CancelRehearsal | popup::Button::Close) => close_popup(app),
        Some(popup::Button::Stop) => app.player.stop(), // Abschlussmeldung folgt → on_playback_finished
        None => {}
    }
}

/// Maus über dem Hinweisfenster (Position in Pixeln).
pub fn on_popup_hover(app: &mut App, position: Option<(i32, i32)>) {
    let scale = app.look.scale();
    let hover = match (position, popup::mode(app, now())) {
        (Some((x, y)), Some(mode)) => popup::button_at(app, mode, x as f32 / scale, y as f32 / scale),
        _ => None,
    };
    if hover != app.popup.hover {
        app.popup.hover = hover;
        window::redraw(app.windows.popup);
    }
}

// ───────────────────────── Tray-Symbol ─────────────────────────

pub fn show_tray(app: &App) {
    app.tray.show(tray_icon(app), &tray_tooltip(app));
}

/// Symbol (klingelt während Vorwarnung und Gong) und Tooltip aktualisieren.
pub fn update_tray(app: &App) {
    app.tray.update(tray_icon(app), &tray_tooltip(app));
}

fn tray_icon(app: &App) -> crate::win::HICON {
    match app.phase {
        Phase::Warning(_) | Phase::Playing => app.tray_icons.ringing,
        _ => app.tray_icons.quiet,
    }
}

fn tray_tooltip(app: &App) -> String {
    match (app.schedule.next_gong(), app.settings.source) {
        (Some(t), _) => format!("dingDong · nächster Gong {}", format_day_time(t)),
        (None, Source::Unset) => "dingDong · noch nicht eingerichtet".into(),
        (None, _) => "dingDong · keine Zeiten".into(),
    }
}

/// Millisekunden seit Systemstart; treibt die Animationen.
pub fn animation_clock() -> u64 {
    system::uptime_ms()
}
