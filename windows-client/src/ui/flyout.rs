//! Flyout beim Klick aufs Tray-Symbol: Hauptansicht und Einrichtung.
//!
//! Der Aufbau wird als Liste von Elementen beschrieben (`layout`). Dieselbe Liste
//! dient zum Zeichnen (`draw`) und zum Erkennen von Klicks (`action_at`).

use super::theme::{FontRole, Palette, glyph};
use crate::app::files::sound_label;
use crate::app::state::App;
use crate::win::gfx::{Align, Canvas, Color, Rect};
use dingdong::clock::{Ticks, format_day_time, format_time, format_until};

pub const WIDTH: i32 = 320;
const PAD: i32 = 12;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Main,
    Setup,
}

/// Alles, was man im Flyout anklicken kann.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    PlayOrStop,
    ToggleSkip,
    OpenSetup,
    Back,
    SetLead(u32),
    ToggleSoundList,
    /// 0 = eingebauter Gong, 1… = Datei aus dem audio-Ordner
    PickSound(usize),
    ToggleAutostart,
    StartRehearsal,
    RefreshTimes,
    OpenSettingsFile,
    OpenSoundFolder,
    OpenLog,
    AskExit,
    ConfirmExit,
    CancelExit,
}

/// Farbe nach Bedeutung; die echte Farbe kommt aus der Palette.
#[derive(Clone, Copy)]
enum Ink {
    Text,
    Muted,
    Accent,
    OnAccent,
    Card,
    Button,
    Border,
    Warning,
    Success,
    Danger,
    DangerFill,
    OnDanger,
}

impl Ink {
    fn color(self, p: &Palette) -> Color {
        match self {
            Ink::Text => p.text,
            Ink::Muted => p.text_muted,
            Ink::Accent => p.accent,
            Ink::OnAccent => p.on_accent,
            Ink::Card => p.card,
            Ink::Button => p.button,
            Ink::Border => p.border,
            Ink::Warning => p.warning,
            Ink::Success => p.success,
            Ink::Danger => p.danger,
            Ink::DangerFill => p.danger_fill,
            Ink::OnDanger => p.on_danger,
        }
    }

    fn hover_color(self, p: &Palette) -> Color {
        match self {
            Ink::Accent => p.accent_hover,
            Ink::DangerFill => p.danger_fill_hover,
            _ => p.button_hover,
        }
    }
}

enum Element {
    Fill(Rect, Ink, i32),
    Text(Rect, String, FontRole, Ink, Align),
    /// Klickfläche; `None` = durchsichtig, nur beim Überfahren hervorgehoben
    Clickable(Rect, Action, Option<Ink>),
    Switch(Rect, bool),
}

/// Baut die Elementliste von oben nach unten auf. `y` ist die aktuelle Zeile.
struct Builder {
    elements: Vec<Element>,
    y: i32,
}

impl Builder {
    fn fill(&mut self, r: Rect, ink: Ink, radius: i32) {
        self.elements.push(Element::Fill(r, ink, radius));
    }
    fn text(&mut self, r: Rect, text: impl Into<String>, font: FontRole, ink: Ink, align: Align) {
        self.elements.push(Element::Text(r, text.into(), font, ink, align));
    }
    fn clickable(&mut self, r: Rect, action: Action, base: Option<Ink>) {
        self.elements.push(Element::Clickable(r, action, base));
    }
    /// Symbol + Beschriftung nebeneinander.
    fn icon_label(&mut self, r: Rect, icon: &str, label: &str, ink: Ink) {
        self.text(Rect::new(r.left, r.top, r.left + 20, r.bottom), icon, FontRole::Icon, ink, Align::Center);
        self.text(Rect::new(r.left + 26, r.top, r.right, r.bottom), label, FontRole::Body, ink, Align::Left);
    }
    /// Volle Breite innerhalb des Randes, ab aktueller Zeile.
    fn row(&self, height: i32) -> Rect {
        Rect::new(PAD, self.y, WIDTH - PAD, self.y + height)
    }
    fn separator(&mut self) {
        let r = Rect::new(PAD, self.y, WIDTH - PAD, self.y + 1);
        self.fill(r, Ink::Border, 0);
        self.y += 7;
    }
    /// Zwei gleich breite Knöpfe nebeneinander.
    fn button_pair(&mut self, height: i32, left: (&str, &str, Action, Ink, Ink), right: (&str, &str, Action, Ink, Ink)) {
        let half = (WIDTH - 2 * PAD - 8) / 2;
        let rects = [
            Rect::new(PAD, self.y, PAD + half, self.y + height),
            Rect::new(WIDTH - PAD - half, self.y, WIDTH - PAD, self.y + height),
        ];
        for (r, (icon, label, action, fill, ink)) in rects.into_iter().zip([left, right]) {
            self.clickable(r, action, Some(fill));
            if icon.is_empty() {
                self.text(r, label, FontRole::Body, ink, Align::Center);
            } else {
                self.icon_label(Rect::new(r.left + 10, r.top, r.right - 6, r.bottom), icon, label, ink);
            }
        }
        self.y += height;
    }
    /// Einstellungszeile: Beschriftung links, Bedienelement rechts (Breite `control_width`).
    fn setting_row(&mut self, label: &str, control_width: i32) -> Rect {
        let row = self.row(32);
        self.text(Rect::new(row.left + 4, row.top, row.right - control_width, row.bottom), label, FontRole::Body, Ink::Text, Align::Left);
        Rect::new(row.right - control_width, row.top + 2, row.right, row.bottom - 2)
    }
    /// Zeile mit Symbol, die als Ganzes anklickbar ist (Einrichtungsliste).
    fn link(&mut self, icon: &str, label: &str, action: Action) {
        let row = self.row(32);
        self.clickable(row, action, None);
        self.icon_label(Rect::new(row.left + 6, row.top, row.right - 6, row.bottom), icon, label, Ink::Text);
        self.y += 32;
    }
}

pub struct Layout {
    elements: Vec<Element>,
    /// Gesamthöhe in DIP
    pub height: i32,
}

pub fn layout(app: &App, now: Ticks) -> Layout {
    let mut b = Builder { elements: Vec::new(), y: PAD };
    match app.flyout.view {
        View::Main => main_view(app, now, &mut b),
        View::Setup => setup_view(app, &mut b),
    }
    Layout { height: b.y + PAD, elements: b.elements }
}

/// Hauptansicht für alle: nächster Gong, Abspielen, Aussetzen, Status.
fn main_view(app: &App, now: Ticks, b: &mut Builder) {
    // Karte „Nächster Gong“
    let card = b.row(124);
    b.fill(card, Ink::Card, 6);
    let inner = |top, bottom| Rect::new(card.left + 14, card.top + top, card.right - 14, card.top + bottom);
    b.text(Rect::new(card.left + 14, card.top + 10, card.left + 30, card.top + 28), glyph::BELL, FontRole::IconSmall, Ink::Muted, Align::Center);
    b.text(Rect::new(card.left + 34, card.top + 10, card.right - 14, card.top + 28), "Nächster Gong", FontRole::Small, Ink::Muted, Align::Left);
    let schedule = &app.schedule;
    let (headline, details) = match schedule.next_gong {
        Some(t) => {
            let lead = match app.settings.lead_minutes {
                0 => "ohne Vorwarnung".to_string(),
                n => format!("{n} Min Vorwarnung"),
            };
            (format_day_time(t), format!("{} · {lead}", format_until(t - now)))
        }
        None if schedule.slots.is_empty() => ("Keine Zeiten".into(), "Bitte Internetverbindung prüfen".into()),
        None => ("–".into(), String::new()),
    };
    b.text(inner(28, 66), headline, FontRole::Headline, Ink::Text, Align::Left);
    b.text(inner(66, 84), details, FontRole::Small, Ink::Muted, Align::Left);
    if let Some(skip) = &schedule.skipped {
        b.text(inner(92, 112), format!("{} ausgesetzt", format_day_time(skip.gong_at)), FontRole::Small, Ink::Warning, Align::Left);
    } else {
        for (i, slot) in schedule.slots.iter().take(4).enumerate() {
            let left = card.left + 14 + i as i32 * 76;
            let chip = Rect::new(left, card.top + 92, left + 70, card.top + 112);
            b.fill(chip, Ink::Button, 10);
            b.text(chip, slot.label(), FontRole::Small, Ink::Text, Align::Center);
        }
    }
    b.y = card.bottom + 10;

    // Aktionen
    let play = if app.player.playing { (glyph::STOP, "Stoppen") } else { (glyph::PLAY, "Jetzt abspielen") };
    let skip = if schedule.skipped.is_some() { (glyph::UNDO, "Doch läuten") } else { (glyph::SKIP, "Aussetzen") };
    b.button_pair(
        38,
        (play.0, play.1, Action::PlayOrStop, Ink::Button, Ink::Text),
        (skip.0, skip.1, Action::ToggleSkip, Ink::Button, Ink::Text),
    );
    b.y += 12;
    b.separator();

    // Status links, Zahnrad rechts
    let row = b.row(32);
    let (icon, status, ink) = if schedule.slots.is_empty() {
        (glyph::WARNING, "Keine Zeiten geladen".to_string(), Ink::Danger)
    } else if let Some(fetched) = schedule.fetched_at {
        (glyph::CHECK, format!("Zeiten aktuell ({})", format_time(fetched)), Ink::Success)
    } else {
        (glyph::WARNING, "Offline · gespeicherte Zeiten".to_string(), Ink::Warning)
    };
    b.text(Rect::new(row.left + 4, row.top, row.left + 20, row.bottom), icon, FontRole::IconSmall, ink, Align::Center);
    b.text(Rect::new(row.left + 26, row.top, row.right - 40, row.bottom), status, FontRole::Small, Ink::Muted, Align::Left);
    let gear = Rect::new(row.right - 32, row.top, row.right, row.bottom);
    b.clickable(gear, Action::OpenSetup, None);
    b.text(gear, glyph::SETTINGS, FontRole::Icon, Ink::Text, Align::Center);
    b.y += 32;
}

/// Einrichtung hinter dem Zahnrad: nur einmalig für den Einrichter wichtig.
fn setup_view(app: &App, b: &mut Builder) {
    // Kopfzeile mit Zurück-Pfeil
    let back = Rect::new(PAD, b.y, PAD + 32, b.y + 32);
    b.clickable(back, Action::Back, None);
    b.text(back, glyph::BACK, FontRole::Icon, Ink::Text, Align::Center);
    b.text(Rect::new(PAD + 40, b.y, WIDTH - PAD, b.y + 32), "Einrichtung", FontRole::Title, Ink::Text, Align::Left);
    b.y += 44;

    // Vorwarnung: drei Segmente
    let control = b.setting_row("Vorwarnung", 168);
    for (i, (minutes, label)) in [(1, "1 Min"), (2, "2 Min"), (0, "Aus")].into_iter().enumerate() {
        let left = control.left + i as i32 * 56;
        let segment = Rect::new(left + 2, control.top, left + 54, control.bottom);
        let selected = app.settings.lead_minutes == minutes;
        b.clickable(segment, Action::SetLead(minutes), Some(if selected { Ink::Accent } else { Ink::Button }));
        b.text(segment, label, FontRole::Body, if selected { Ink::OnAccent } else { Ink::Text }, Align::Center);
    }
    b.y += 40;

    // Sound: Auswahlfeld, klappt eine Liste auf
    let dropdown = b.setting_row("Sound", 170);
    b.clickable(dropdown, Action::ToggleSoundList, Some(Ink::Button));
    b.text(Rect::new(dropdown.left + 10, dropdown.top, dropdown.right - 28, dropdown.bottom), sound_label(app), FontRole::Body, Ink::Text, Align::Left);
    let chevron = if app.flyout.sound_list_open { glyph::CHEVRON_UP } else { glyph::CHEVRON_DOWN };
    b.text(Rect::new(dropdown.right - 28, dropdown.top, dropdown.right - 4, dropdown.bottom), chevron, FontRole::IconSmall, Ink::Muted, Align::Center);
    b.y += 40;
    if app.flyout.sound_list_open {
        sound_list(app, b);
    }

    // Autostart: ganze Zeile anklickbar
    let row = b.row(32);
    b.clickable(row, Action::ToggleAutostart, None);
    b.text(Rect::new(row.left + 4, row.top, row.right - 60, row.bottom), "Mit Windows starten", FontRole::Body, Ink::Text, Align::Left);
    b.elements.push(Element::Switch(Rect::new(row.right - 48, row.top + 6, row.right - 8, row.top + 26), app.flyout.autostart));
    b.y += 40;

    b.separator();
    b.link(glyph::EYE, "Probelauf starten (ohne Gong)", Action::StartRehearsal);
    b.link(glyph::REFRESH, "Zeiten jetzt aktualisieren", Action::RefreshTimes);
    b.link(glyph::FILE, "settings.ini öffnen", Action::OpenSettingsFile);
    b.link(glyph::FOLDER, "Sound-Ordner öffnen", Action::OpenSoundFolder);
    b.link(glyph::LOG, "Log öffnen", Action::OpenLog);
    b.y += 6;
    b.separator();

    // Fußzeile: Version und Beenden (mit Rückfrage)
    if app.flyout.confirm_exit {
        let warning = b.row(22);
        b.text(warning, "Wirklich beenden? Dann kommt kein Gong mehr.", FontRole::Small, Ink::Danger, Align::Left);
        b.y += 26;
        b.button_pair(
            32,
            ("", "Beenden", Action::ConfirmExit, Ink::DangerFill, Ink::OnDanger),
            ("", "Abbrechen", Action::CancelExit, Ink::Button, Ink::Text),
        );
    } else {
        let row = b.row(32);
        b.text(Rect::new(row.left + 4, row.top, 180, row.bottom), format!("dingDong {}", env!("CARGO_PKG_VERSION")), FontRole::Small, Ink::Muted, Align::Left);
        let exit = Rect::new(row.right - 112, row.top, row.right, row.bottom);
        b.clickable(exit, Action::AskExit, None);
        b.icon_label(Rect::new(exit.left + 10, exit.top, exit.right - 4, exit.bottom), glyph::POWER, "Beenden", Ink::Danger);
        b.y += 32;
    }
}

/// Aufgeklappte Sound-Liste: eingebauter Gong plus Dateien aus dem audio-Ordner.
fn sound_list(app: &App, b: &mut Builder) {
    let current = app.settings.sound.as_str();
    let builtin_selected = !app.flyout.sounds.iter().any(|s| s == current);
    let entries = std::iter::once(("Eingebauter Gong", builtin_selected))
        .chain(app.flyout.sounds.iter().map(|name| (name.as_str(), name == current)))
        .take(12);
    let count = entries.clone().count() as i32;
    let list = Rect::new(PAD, b.y - 4, WIDTH - PAD, b.y + count * 30 + 4);
    b.fill(list, Ink::Card, 6);
    for (index, (name, selected)) in entries.enumerate() {
        let row = Rect::new(PAD + 4, b.y, WIDTH - PAD - 4, b.y + 30);
        b.clickable(row, Action::PickSound(index), None);
        if selected {
            b.text(Rect::new(row.left + 6, row.top, row.left + 26, row.bottom), glyph::CHECK, FontRole::IconSmall, Ink::Accent, Align::Center);
        }
        b.text(Rect::new(row.left + 32, row.top, row.right - 8, row.bottom), name, FontRole::Body, Ink::Text, Align::Left);
        b.y += 30;
    }
    b.y += 12;
}

/// Welche Aktion liegt an der Stelle (in DIP)? Spätere Elemente liegen oben.
pub fn action_at(app: &App, now: Ticks, x: f32, y: f32) -> Option<Action> {
    layout(app, now).elements.iter().rev().find_map(|e| match e {
        Element::Clickable(r, action, _) if r.contains(x, y) => Some(*action),
        _ => None,
    })
}

pub fn draw(app: &App, canvas: &Canvas, now: Ticks) {
    let p = &app.look.palette;
    canvas.background(p.background, p.border);
    for element in layout(app, now).elements {
        match element {
            Element::Fill(r, ink, radius) => canvas.fill(r, ink.color(p), radius),
            Element::Text(r, text, font, ink, align) => canvas.text(r, &text, app.look.fonts.get(font), ink.color(p), align),
            Element::Clickable(r, action, base) => {
                if app.flyout.hover == Some(action) {
                    canvas.fill(r, base.unwrap_or(Ink::Button).hover_color(p), 5);
                } else if let Some(base) = base {
                    canvas.fill(r, base.color(p), 5);
                }
            }
            Element::Switch(r, on) => {
                let (track, knob_color, knob_x) = if on {
                    (p.accent, p.on_accent, r.right as f32 - 10.0)
                } else {
                    (p.track, p.text_muted, r.left as f32 + 10.0)
                };
                canvas.fill(r, track, r.height() / 2);
                canvas.circle(knob_x, (r.top + r.bottom) as f32 / 2.0, 6.0, knob_color);
            }
        }
    }
}
