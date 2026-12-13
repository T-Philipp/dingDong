//! Hinweisfenster vor dem Gong: Countdown-Ring, Drehregler, Knöpfe.

use super::theme::{FontRole, glyph};
use crate::app::state::{App, Phase};
use crate::win::gfx::{Align, Canvas, Rect, Stroke};
use dingdong::clock::{MINUTE, SECOND, Ticks, format_countdown};
use dingdong::motion;

/// Dauer des Probelaufs.
pub const REHEARSAL_LEAD: Ticks = 45 * SECOND;
/// Ab dieser Restzeit erinnert das Fenster gelb, falls noch nicht bestätigt.
pub const URGENT: Ticks = 30 * SECOND;

/// Was das Fenster gerade zeigt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Bestätigt, mehr als 30 s Zeit: kleine „Bereit“-Anzeige
    Compact,
    /// Vorwarnung, Regler noch nicht bestätigt
    Warning,
    /// Letzte 30 s, Regler noch nicht bestätigt: „Schon aufgedreht?“
    Reminder,
    /// Bestätigt, letzte 30 s (oder aufgeklappt)
    Ready,
    Playing,
    Notice,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Acknowledge,
    Skip,
    CancelRehearsal,
    Stop,
    Close,
}

pub fn mode(app: &App, now: Ticks) -> Option<Mode> {
    Some(match &app.phase {
        Phase::Idle => return None,
        Phase::Playing => Mode::Playing,
        Phase::Notice(_) => Mode::Notice,
        Phase::Warning(w) => {
            let remaining = w.gong_at - now;
            match (w.acknowledged, remaining > URGENT) {
                (true, true) if !w.expanded => Mode::Compact,
                (true, _) => Mode::Ready,
                (false, true) => Mode::Warning,
                (false, false) => Mode::Reminder,
            }
        }
    })
}

/// Fenstergröße in DIP.
pub fn size(app: &App, mode: Mode) -> (i32, i32) {
    match mode {
        Mode::Compact => (240, 44),
        _ if buttons(app, mode).is_empty() => (WIDTH, 120),
        _ => (WIDTH, 164),
    }
}

/// Animiert das Fenster in diesem Zustand (Drehregler, Schallwellen)?
pub fn is_animated(mode: Mode) -> bool {
    matches!(mode, Mode::Warning | Mode::Reminder | Mode::Playing)
}

/// Welcher Knopf liegt an der Stelle (in DIP)?
pub fn button_at(app: &App, mode: Mode, x: f32, y: f32) -> Option<Button> {
    button_rects(app, mode).into_iter().find(|b| b.rect.contains(x, y)).map(|b| b.button)
}

const WIDTH: i32 = 380;
/// Mittelpunkt des Drehreglers (rechts oben)
const KNOB: (f32, f32) = (WIDTH as f32 - 36.0, 44.0);

struct PlacedButton {
    rect: Rect,
    button: Button,
    label: &'static str,
    primary: bool,
}

fn buttons(app: &App, mode: Mode) -> Vec<(Button, &'static str, bool)> {
    let rehearsal = matches!(&app.phase, Phase::Warning(w) if w.rehearsal);
    match mode {
        Mode::Warning | Mode::Reminder if rehearsal => {
            vec![(Button::Acknowledge, "Regler ist oben", true), (Button::CancelRehearsal, "Abbrechen", false)]
        }
        Mode::Warning | Mode::Reminder => vec![(Button::Acknowledge, "Regler ist oben", true), (Button::Skip, "Aussetzen", false)],
        Mode::Playing => vec![(Button::Stop, "Stoppen", false)],
        Mode::Notice if matches!(&app.phase, Phase::Notice(n) if n.is_error) => vec![(Button::Close, "Schließen", false)],
        _ => vec![],
    }
}

/// Knöpfe nebeneinander am unteren Rand, gleich breit.
fn button_rects(app: &App, mode: Mode) -> Vec<PlacedButton> {
    let list = buttons(app, mode);
    let (gap, margin) = (8, 16);
    let width = (WIDTH - 2 * margin - gap * (list.len() as i32 - 1)) / list.len().max(1) as i32;
    list.into_iter()
        .enumerate()
        .map(|(i, (button, label, primary))| {
            let left = margin + i as i32 * (width + gap);
            PlacedButton { rect: Rect::new(left, 116, left + width, 148), button, label, primary }
        })
        .collect()
}

/// Zeichnet das Fenster. `now` = aktuelle Zeit, `uptime_ms` treibt die Animationen.
pub fn draw(app: &App, canvas: &Canvas, now: Ticks, uptime_ms: u64) {
    let Some(mode) = mode(app, now) else { return };
    let p = &app.look.palette;
    let font = |role| app.look.fonts.get(role);
    canvas.background(p.background, p.border);

    let (gong_at, rehearsal) = match &app.phase {
        Phase::Warning(w) => (w.gong_at, w.rehearsal),
        _ => (now, false),
    };
    let remaining = (gong_at - now).max(0);
    let total = if rehearsal { REHEARSAL_LEAD } else { app.settings.lead_minutes.max(1) as Ticks * MINUTE };
    let progress = (remaining as f32 / total as f32).clamp(0.0, 1.0);

    if mode == Mode::Compact {
        canvas.arc(22.0, 22.0, 12.0, Stroke::new(p.track, 3.0), 0.0, 360.0);
        canvas.arc(22.0, 22.0, 12.0, Stroke::new(p.success, 3.0), -90.0, 360.0 * progress);
        canvas.text(Rect::new(10, 10, 34, 34), glyph::CHECK, font(FontRole::IconSmall), p.success, Align::Center);
        let label = format!("Bereit · Gong in {}", format_countdown(remaining));
        canvas.text(Rect::new(44, 0, canvas.width - 12, 44), &label, font(FontRole::Body), p.text, Align::Left);
        return;
    }

    // Ring links mit Countdown bzw. Symbol in der Mitte
    let (notice_title, notice_message, notice_error) = match &app.phase {
        Phase::Notice(n) => (n.title.as_str(), n.message.as_str(), n.is_error),
        _ => ("", "", false),
    };
    let ring_color = match mode {
        Mode::Reminder => p.warning,
        Mode::Ready => p.success,
        Mode::Notice if notice_error => p.warning,
        Mode::Notice => p.success,
        _ => p.accent,
    };
    let (cx, cy, radius) = (60.0, 60.0, 38.0);
    canvas.arc(cx, cy, radius, Stroke::new(p.track, 6.0), 0.0, 360.0);
    let sweep = if matches!(mode, Mode::Playing | Mode::Notice) { 360.0 } else { 360.0 * progress };
    canvas.arc(cx, cy, radius, Stroke::new(ring_color, 6.0), -90.0, sweep);
    if mode == Mode::Playing {
        for offset in [0, 700] {
            let (grow, fade) = motion::wave(motion::phase(uptime_ms + offset, 1400));
            let stroke = Stroke { color: p.accent, alpha: (fade * 230.0) as u8, width: 2.0 };
            canvas.arc(cx, cy, 26.0 * grow as f32, stroke, 0.0, 360.0);
        }
    }
    let center = Rect::new(16, 16, 104, 104);
    match mode {
        Mode::Playing => canvas.text(center, glyph::VOLUME, font(FontRole::IconLarge), p.accent, Align::Center),
        Mode::Notice => {
            let symbol = if notice_error { glyph::WARNING } else { glyph::CHECK };
            canvas.text(center, symbol, font(FontRole::IconLarge), ring_color, Align::Center);
        }
        _ => {
            let color = if mode == Mode::Reminder { p.warning } else { p.text };
            canvas.text(center, &format_countdown(remaining), font(FontRole::Countdown), color, Align::Center);
        }
    }

    // Überschrift und Text (Sound-Name nur beim Gong nachschlagen, nicht bei jedem Animationsbild)
    let sound = if mode == Mode::Playing { crate::app::files::sound_label(app) } else { String::new() };
    let (title, message, message_color) = match mode {
        Mode::Warning if rehearsal => ("Probelauf", "Zeit, den PC-Regler am Verstärker aufzudrehen.", p.text_muted),
        Mode::Warning => ("Gleich kommt der Gong", "Zeit, den PC-Regler am Verstärker aufzudrehen.", p.text_muted),
        Mode::Reminder => ("Schon aufgedreht?", "Denk bitte an den PC-Regler.", p.warning),
        Mode::Ready if rehearsal => ("Regler ist oben", "Probelauf läuft, es kommt kein Gong.", p.text_muted),
        Mode::Ready => ("Regler ist oben", "Gleich geht es los.", p.text_muted),
        Mode::Playing => ("Gong läuft", sound.as_str(), p.text_muted),
        Mode::Notice | Mode::Compact => (notice_title, notice_message, p.text_muted),
    };
    let shows_knob = matches!(mode, Mode::Warning | Mode::Reminder);
    let text_right = if shows_knob { WIDTH - 62 } else { canvas.width - 16 };
    canvas.text(Rect::new(120, 24, text_right, 48), title, font(FontRole::Title), p.text, Align::Left);
    canvas.text(Rect::new(120, 52, text_right, 100), message, font(FontRole::Body), message_color, Align::Wrap);

    if shows_knob {
        draw_knob(app, canvas, mode == Mode::Reminder, uptime_ms);
    }

    for b in button_rects(app, mode) {
        let hovered = app.popup.hover == Some(b.button);
        let (fill, text_color) = match (b.primary, hovered) {
            (true, false) => (p.accent, p.on_accent),
            (true, true) => (p.accent_hover, p.on_accent),
            (false, false) => (p.button, p.text),
            (false, true) => (p.button_hover, p.text),
        };
        canvas.fill(b.rect, fill, 4);
        canvas.text(b.rect, b.label, font(FontRole::Body), text_color, Align::Center);
    }
}

/// Drehregler rechts oben, der zeigt, was zu tun ist: von 0 % auf 40 % drehen.
fn draw_knob(app: &App, canvas: &Canvas, urgent: bool, uptime_ms: u64) {
    let p = &app.look.palette;
    let color = if urgent { p.warning } else { p.accent };
    let period = if urgent { 1200 } else { 2400 };
    let angle = motion::knob_angle(motion::phase(uptime_ms, period)) as f32;
    let (cx, cy) = KNOB;
    // Skala: 270° mit Lücke unten; eingefärbt bis zur aktuellen Stellung
    canvas.arc(cx, cy, 20.0, Stroke::new(p.track, 3.0), 135.0, 270.0);
    canvas.arc(cx, cy, 20.0, Stroke::new(color, 3.0), 135.0, angle + 135.0);
    canvas.circle(cx, cy, 14.0, p.button);
    let direction = (angle - 90.0).to_radians();
    let tip = (cx + 10.0 * direction.cos(), cy + 10.0 * direction.sin());
    canvas.line((cx, cy), tip, Stroke::new(color, 3.0));
    let label_left = cx as i32 - 24;
    canvas.text(Rect::new(label_left, 66, label_left + 48, 82), "PC", app.look.fonts.get(FontRole::Small), p.text_muted, Align::Center);
}
