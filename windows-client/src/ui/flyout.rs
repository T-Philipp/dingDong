//! Flyout beim Klick aufs Tray-Symbol.
//!
//! Ansichten: Hauptansicht für alle, dahinter die Einrichtung mit den Zeiten
//! und dem Formular für Ausnahmen. Beim ersten Start fragt „Willkommen“, woher
//! die Zeiten kommen.
//!
//! Der Aufbau wird als Liste von Elementen beschrieben (`layout`). Dieselbe Liste
//! dient zum Zeichnen (`draw`) und zum Erkennen von Klicks (`action_at`).

use super::theme::{FontRole, Palette, glyph};
use crate::app::files::sound_label;
use crate::app::gong::timetable;
use crate::app::state::{App, Draft};
use crate::win::gfx::{Align, Canvas, Color, Rect};
use dingdong::clock::{DAY, Ticks, format_date, format_day_time, format_time, format_until, start_of_day};
use dingdong::schedule::{Change, Dated, format_seconds};
use dingdong::settings::{MAX_ENTRIES, Source};

pub const WIDTH: i32 = 320;
const PAD: i32 = 12;

/// Anlässe zur Auswahl bei Ausnahmen (leer = ohne Anlass).
pub const NOTES: [(&str, &str); 3] = [("Dienstwoche", "Dienstwoche"), ("Kongress", "Kongress"), ("", "Ohne")];

/// Seite der Zeiten-Baukasten-Webseite (JSON für die Online-Liste zusammenklicken).
pub const BUILDER_URL: &str = "https://dingdong.tavra.de/baukasten/";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Welcome,
    Main,
    Setup,
    Times,
    AddChange,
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
    // Zeiten
    OpenTimes,
    ChooseSource(Source),
    SetGongMinutes(u32),
    /// Termin `i`: Wochentag ±1
    MeetingDay(usize, i32),
    /// Termin `i`: Beginn ±5 Minuten
    MeetingTime(usize, i32),
    RemoveMeeting(usize),
    AddMeeting,
    PasteUrl,
    OpenBuilder,
    RemoveChange(usize),
    NewChange,
    // Formular „Ausnahme“
    ChooseOccurrence(usize),
    SetMoved(bool),
    DraftDay(i32),
    DraftTime(i32),
    SetNote(usize),
    SaveChange,
}

impl Action {
    /// Mausrad über einem Zahlenfeld: dieselbe Aktion in Drehrichtung (+1 = hoch).
    pub fn wheel(self, direction: i32) -> Option<Action> {
        match self {
            Action::MeetingDay(i, _) => Some(Action::MeetingDay(i, direction)),
            Action::MeetingTime(i, _) => Some(Action::MeetingTime(i, direction)),
            Action::DraftDay(_) => Some(Action::DraftDay(direction)),
            Action::DraftTime(_) => Some(Action::DraftTime(direction)),
            _ => None,
        }
    }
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
    /// Unsichtbare Fläche, auf der das Mausrad die Aktion auslöst (Zahlenfelder)
    Wheel(Rect, Action),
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
    /// Kopfzeile mit Zurück-Pfeil.
    fn header(&mut self, title: &str) {
        let back = Rect::new(PAD, self.y, PAD + 32, self.y + 32);
        self.clickable(back, Action::Back, None);
        self.text(back, glyph::BACK, FontRole::Icon, Ink::Text, Align::Center);
        self.text(Rect::new(PAD + 40, self.y, WIDTH - PAD, self.y + 32), title, FontRole::Title, Ink::Text, Align::Left);
        self.y += 44;
    }
    /// Kleine graue Zwischenüberschrift.
    fn section(&mut self, label: &str) {
        let r = self.row(20);
        self.text(Rect::new(r.left + 4, r.top, r.right, r.bottom), label, FontRole::Small, Ink::Muted, Align::Left);
        self.y += 24;
    }
    /// Graue Zeile, z. B. „Keine Ausnahmen“.
    fn muted_line(&mut self, text: &str) {
        let r = self.row(24);
        self.text(Rect::new(r.left + 4, r.top, r.right, r.bottom), text, FontRole::Body, Ink::Muted, Align::Left);
        self.y += 28;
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
    /// Gleich breite Segmente in `area`; das gewählte ist farbig.
    fn segments(&mut self, area: Rect, items: &[(&str, Action, bool)]) {
        let width = (area.right - area.left) / items.len() as i32;
        for (i, (label, action, selected)) in items.iter().enumerate() {
            let left = area.left + i as i32 * width;
            let segment = Rect::new(left + 2, area.top, left + width - 2, area.bottom);
            self.clickable(segment, *action, Some(if *selected { Ink::Accent } else { Ink::Button }));
            self.text(segment, *label, FontRole::Body, if *selected { Ink::OnAccent } else { Ink::Text }, Align::Center);
        }
    }
    /// Zahlenfeld mit Knöpfen links und rechts; reagiert auch aufs Mausrad.
    /// `step(-1)` und `step(1)` liefern die Aktionen der Knöpfe.
    fn stepper(&mut self, area: Rect, label: &str, icons: (&str, &str), step: impl Fn(i32) -> Action) {
        let button = 26;
        let minus = Rect::new(area.left, area.top, area.left + button, area.bottom);
        let plus = Rect::new(area.right - button, area.top, area.right, area.bottom);
        self.elements.push(Element::Wheel(area, step(1)));
        self.fill(Rect::new(minus.right, area.top, plus.left, area.bottom), Ink::Card, 4);
        self.clickable(minus, step(-1), Some(Ink::Button));
        self.text(minus, icons.0, FontRole::IconSmall, Ink::Text, Align::Center);
        self.clickable(plus, step(1), Some(Ink::Button));
        self.text(plus, icons.1, FontRole::IconSmall, Ink::Text, Align::Center);
        self.text(Rect::new(minus.right, area.top, plus.left, area.bottom), label, FontRole::Body, Ink::Text, Align::Center);
    }
    /// Zeile mit Symbol, die als Ganzes anklickbar ist (Einrichtungsliste).
    fn link(&mut self, icon: &str, label: &str, action: Action) {
        let row = self.row(32);
        self.clickable(row, action, None);
        self.icon_label(Rect::new(row.left + 6, row.top, row.right - 6, row.bottom), icon, label, Ink::Text);
        self.y += 32;
    }
    /// Großer Auswahlknopf mit Symbol, Titel und Erklärung (Willkommen).
    fn choice(&mut self, icon: &str, title: &str, detail: &str, action: Action) {
        let card = self.row(78);
        self.clickable(card, action, Some(Ink::Card));
        self.text(Rect::new(card.left + 10, card.top, card.left + 42, card.bottom), icon, FontRole::IconLarge, Ink::Accent, Align::Center);
        self.text(Rect::new(card.left + 52, card.top + 10, card.right - 10, card.top + 32), title, FontRole::Title, Ink::Text, Align::Left);
        self.text(Rect::new(card.left + 52, card.top + 32, card.right - 10, card.bottom - 6), detail, FontRole::Small, Ink::Muted, Align::Wrap);
        self.y += 86;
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
        View::Welcome => welcome_view(&mut b),
        View::Main => main_view(app, now, &mut b),
        View::Setup => setup_view(app, &mut b),
        View::Times => times_view(app, now, &mut b),
        View::AddChange => match &app.flyout.draft {
            Some(draft) => change_view(draft, &mut b),
            None => times_view(app, now, &mut b),
        },
    }
    Layout { height: b.y + PAD, elements: b.elements }
}

/// Erster Start: Woher kommen die Zeiten?
fn welcome_view(b: &mut Builder) {
    let r = b.row(32);
    b.text(Rect::new(r.left + 4, r.top, r.left + 28, r.bottom), glyph::BELL, FontRole::Icon, Ink::Accent, Align::Center);
    b.text(Rect::new(r.left + 34, r.top, r.right, r.bottom), "Willkommen bei dingDong", FontRole::Title, Ink::Text, Align::Left);
    b.y += 36;
    let r = b.row(40);
    b.text(Rect::new(r.left + 4, r.top, r.right - 4, r.bottom), "Woher sollen die Zeiten eurer Zusammenkünfte kommen?", FontRole::Body, Ink::Muted, Align::Wrap);
    b.y += 48;
    b.choice(glyph::EDIT, "Hier am PC eintragen", "Am einfachsten. Ändern geht dann nur an diesem PC.", Action::ChooseSource(Source::Local));
    b.choice(glyph::GLOBE, "Online-Liste verwenden", "Zeiten von zu Hause ändern, z. B. mit einem GitHub-Gist.", Action::ChooseSource(Source::Online));
    b.y -= 8;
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
    let table = timetable(app);
    let (headline, details) = match &schedule.next {
        Some(next) => (format_day_time(next.gong_at), format!("{} · Beginn {}", format_until(next.gong_at - now), format_time(next.start_at))),
        None => match app.settings.source {
            Source::Unset => ("Nicht eingerichtet".into(), "Zeiten über das Zahnrad festlegen".into()),
            Source::Local => ("Keine Termine".into(), "Termine über das Zahnrad eintragen".into()),
            Source::Online if table.is_empty() => ("Keine Zeiten".into(), "Bitte Internetverbindung prüfen".into()),
            Source::Online => ("–".into(), String::new()),
        },
    };
    b.text(inner(28, 66), headline, FontRole::Headline, Ink::Text, Align::Left);
    b.text(inner(66, 84), details, FontRole::Small, Ink::Muted, Align::Left);
    let note = schedule.next.as_ref().and_then(|n| n.note.as_deref());
    if let Some(skip) = &schedule.skipped {
        b.text(inner(92, 112), format!("{} ausgesetzt", format_day_time(skip.gong_at)), FontRole::Small, Ink::Warning, Align::Left);
    } else if let Some(note) = note {
        b.text(Rect::new(card.left + 14, card.top + 92, card.left + 30, card.top + 112), glyph::CALENDAR, FontRole::IconSmall, Ink::Accent, Align::Center);
        b.text(Rect::new(card.left + 36, card.top + 92, card.right - 14, card.top + 112), format!("Geänderter Termin · {note}"), FontRole::Small, Ink::Accent, Align::Left);
    } else {
        for (i, meeting) in table.weekly.iter().take(3).enumerate() {
            let left = card.left + 14 + i as i32 * 88;
            let chip = Rect::new(left, card.top + 92, left + 82, card.top + 112);
            b.fill(chip, Ink::Button, 10);
            b.text(chip, meeting.label(), FontRole::Small, Ink::Text, Align::Center);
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
    let (icon, status, ink) = match app.settings.source {
        Source::Unset => (glyph::WARNING, "Noch nicht eingerichtet".to_string(), Ink::Warning),
        Source::Local if table.is_empty() => (glyph::WARNING, "Keine Termine eingetragen".to_string(), Ink::Warning),
        Source::Local => (glyph::CHECK, "Zeiten am PC eingetragen".to_string(), Ink::Success),
        Source::Online if table.is_empty() => (glyph::WARNING, "Keine Zeiten geladen".to_string(), Ink::Danger),
        Source::Online => match schedule.fetched_at {
            Some(fetched) if !schedule.fetch_failed => (glyph::CHECK, format!("Online-Liste aktuell ({})", format_time(fetched)), Ink::Success),
            _ => (glyph::WARNING, "Offline · gespeicherte Zeiten".to_string(), Ink::Warning),
        },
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
    b.header("Einrichtung");

    // Zeiten: eigene Ansicht
    let row = b.row(32);
    b.clickable(row, Action::OpenTimes, None);
    b.icon_label(Rect::new(row.left + 6, row.top, row.right - 90, row.bottom), glyph::CALENDAR, "Zeiten und Ausnahmen", Ink::Text);
    let source = match app.settings.source {
        Source::Unset => "offen",
        Source::Local => "hier am PC",
        Source::Online => "online",
    };
    b.text(Rect::new(row.right - 100, row.top, row.right - 30, row.bottom), source, FontRole::Small, Ink::Muted, Align::Left);
    b.text(Rect::new(row.right - 28, row.top, row.right - 4, row.bottom), glyph::CHEVRON_RIGHT, FontRole::IconSmall, Ink::Muted, Align::Center);
    b.y += 40;

    // Vorwarnung: drei Segmente
    let control = b.setting_row("Vorwarnung", 168);
    let lead = app.settings.lead_minutes;
    b.segments(control, &[("1 Min", Action::SetLead(1), lead == 1), ("2 Min", Action::SetLead(2), lead == 2), ("Aus", Action::SetLead(0), lead == 0)]);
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

/// Zeiten: Quelle, wöchentliche Termine bzw. Online-Adresse, Gong-Vorlauf, Ausnahmen.
fn times_view(app: &App, now: Ticks, b: &mut Builder) {
    b.header("Zeiten");
    let s = &app.settings;

    let control = b.setting_row("Quelle", 168);
    b.segments(
        control,
        &[
            ("Hier am PC", Action::ChooseSource(Source::Local), s.source == Source::Local),
            ("Online", Action::ChooseSource(Source::Online), s.source == Source::Online),
        ],
    );
    b.y += 40;
    let control = b.setting_row("Gong vor Beginn", 168);
    let g = s.gong_minutes;
    b.segments(
        control,
        &[("1 Min", Action::SetGongMinutes(1), g == 1), ("2 Min", Action::SetGongMinutes(2), g == 2), ("3 Min", Action::SetGongMinutes(3), g == 3)],
    );
    b.y += 42;
    b.separator();

    match s.source {
        Source::Local | Source::Unset => meetings_section(app, b),
        Source::Online => online_section(app, b),
    }
    b.y += 4;
    b.separator();
    changes_section(app, now, b);
}

/// Wöchentliche Termine mit Zahlenfeldern für Tag und Beginn.
fn meetings_section(app: &App, b: &mut Builder) {
    b.section("Jede Woche (Beginn der Zusammenkunft)");
    let offset = app.settings.gong_minutes * 60;
    for (i, meeting) in app.settings.meetings.iter().enumerate() {
        let r = b.row(30);
        let day = Rect::new(r.left, r.top, r.left + 84, r.bottom);
        b.stepper(day, dingdong::settings::weekday_label(meeting.weekday), (glyph::CHEVRON_LEFT, glyph::CHEVRON_RIGHT), |d| Action::MeetingDay(i, d));
        let time = Rect::new(day.right + 8, r.top, day.right + 112, r.bottom);
        b.stepper(time, &format_seconds(meeting.start), (glyph::REMOVE, glyph::ADD), |d| Action::MeetingTime(i, d));
        let gong = format!("Gong {}", format_seconds((meeting.start + 86_400 - offset) % 86_400));
        b.text(Rect::new(time.right + 8, r.top, r.right - 32, r.bottom), gong, FontRole::Small, Ink::Muted, Align::Left);
        let delete = Rect::new(r.right - 30, r.top, r.right, r.bottom);
        b.clickable(delete, Action::RemoveMeeting(i), None);
        b.text(delete, glyph::DELETE, FontRole::IconSmall, Ink::Muted, Align::Center);
        b.y += 36;
    }
    if app.settings.meetings.is_empty() {
        b.muted_line("Noch keine Termine");
    }
    if app.settings.meetings.len() < MAX_ENTRIES {
        b.link(glyph::ADD, "Termin hinzufügen", Action::AddMeeting);
    }
}

/// Adresse der Online-Liste und ihr Stand.
fn online_section(app: &App, b: &mut Builder) {
    b.section("Adresse der Online-Liste");
    let card = b.row(32);
    b.fill(card, Ink::Card, 4);
    let url = &app.settings.url;
    let (text, ink) = if url.is_empty() { ("Noch keine Adresse eingefügt", Ink::Muted) } else { (url.as_str(), Ink::Text) };
    b.text(Rect::new(card.left + 10, card.top, card.right - 10, card.bottom), text, FontRole::Small, ink, Align::Left);
    b.y += 38;

    let schedule = &app.schedule;
    let (icon, status, ink) = if let Some(hint) = &app.flyout.hint {
        (glyph::WARNING, hint.clone(), Ink::Warning)
    } else if url.is_empty() {
        (glyph::WARNING, "Adresse kopieren und hier einfügen".to_string(), Ink::Muted)
    } else if schedule.fetch_failed || schedule.fetched_at.is_none() {
        let what = if schedule.online.is_empty() { "Noch nicht geladen" } else { "Nicht erreichbar · gespeicherte Zeiten" };
        (glyph::WARNING, what.to_string(), Ink::Warning)
    } else {
        let count = schedule.online.weekly.len();
        let fetched = schedule.fetched_at.map(format_time).unwrap_or_default();
        let meetings = if count == 1 { "Termin" } else { "Termine" };
        (glyph::CHECK, format!("Geladen {fetched} · {count} {meetings} pro Woche"), Ink::Success)
    };
    let row = b.row(24);
    b.text(Rect::new(row.left + 4, row.top, row.left + 20, row.bottom), icon, FontRole::IconSmall, ink, Align::Center);
    b.text(Rect::new(row.left + 26, row.top, row.right, row.bottom), status, FontRole::Small, Ink::Muted, Align::Left);
    b.y += 28;
    b.link(glyph::PASTE, "Adresse aus Zwischenablage einfügen", Action::PasteUrl);
    if !url.is_empty() {
        b.link(glyph::REFRESH, "Jetzt neu laden", Action::RefreshTimes);
    }
    b.link(glyph::GLOBE, "Zeiten-Baukasten öffnen", Action::OpenBuilder);
}

/// Ausnahmen vom PC (löschbar) und aus der Online-Liste (nur Anzeige).
fn changes_section(app: &App, now: Ticks, b: &mut Builder) {
    b.section("Ausnahmen");
    let today = start_of_day(now) / DAY;
    let online: &[Change] = if app.settings.source == Source::Online { &app.schedule.online.changes } else { &[] };
    let local = app.settings.changes.iter().enumerate().map(|(i, c)| (c, Some(i)));
    let remote = online.iter().filter(|c| c.last_day() >= today).map(|c| (c, None));
    let mut any = false;
    for (change, index) in local.chain(remote).take(8) {
        any = true;
        let r = b.row(40);
        b.text(Rect::new(r.left + 4, r.top, r.right - 34, r.top + 22), change_label(change), FontRole::Body, Ink::Text, Align::Left);
        let detail = match (change.note.is_empty(), index) {
            (true, Some(_)) => "am PC eingetragen".to_string(),
            (true, None) => "aus der Online-Liste".to_string(),
            (false, Some(_)) => change.note.clone(),
            (false, None) => format!("{} · aus der Online-Liste", change.note),
        };
        b.text(Rect::new(r.left + 4, r.top + 20, r.right - 34, r.bottom), detail, FontRole::Small, Ink::Muted, Align::Left);
        if let Some(i) = index {
            let delete = Rect::new(r.right - 30, r.top + 5, r.right, r.bottom - 5);
            b.clickable(delete, Action::RemoveChange(i), None);
            b.text(delete, glyph::DELETE, FontRole::IconSmall, Ink::Muted, Align::Center);
        }
        b.y += 44;
    }
    if !any {
        b.muted_line("Keine Ausnahmen");
    }
    if app.settings.changes.len() < MAX_ENTRIES {
        b.link(glyph::ADD, "Ausnahme hinzufügen", Action::NewChange);
    }
}

/// „Do 22.04. 19:00 → Di 20.04. 19:00“, „So 28.12. 10:00 fällt aus“, „Zusätzlich Di 20.04. 19:00“.
pub fn change_label(c: &Change) -> String {
    let label = |d: &Dated| format!("{} {}", format_date(d.day * DAY), format_seconds(d.start));
    match (&c.skip, &c.add) {
        (Some(s), Some(a)) => format!("{} → {}", label(s), label(a)),
        (Some(s), None) => format!("{} fällt aus", label(s)),
        (None, Some(a)) => format!("Zusätzlich {}", label(a)),
        (None, None) => String::new(),
    }
}

/// Formular „Ausnahme hinzufügen“.
fn change_view(draft: &Draft, b: &mut Builder) {
    b.header("Ausnahme");
    b.section("Welcher Termin ist betroffen?");
    if draft.choices.is_empty() {
        b.muted_line("Keine kommenden Termine");
    }
    let list_top = b.y;
    for (i, choice) in draft.choices.iter().enumerate() {
        let row = b.row(28);
        b.clickable(row, Action::ChooseOccurrence(i), None);
        if i == draft.chosen {
            b.text(Rect::new(row.left + 4, row.top, row.left + 24, row.bottom), glyph::CHECK, FontRole::IconSmall, Ink::Accent, Align::Center);
        }
        let label = format!("{} {}", format_date(choice.start_at), format_time(choice.start_at));
        b.text(Rect::new(row.left + 30, row.top, row.right - 100, row.bottom), label, FontRole::Body, Ink::Text, Align::Left);
        if let Some(note) = &choice.note {
            b.text(Rect::new(row.right - 110, row.top, row.right - 6, row.bottom), note.as_str(), FontRole::Small, Ink::Muted, Align::Left);
        }
        b.y += 28;
    }
    if !draft.choices.is_empty() {
        let list = Rect::new(PAD, list_top - 2, WIDTH - PAD, b.y + 2);
        b.elements.insert(0, Element::Fill(list, Ink::Card, 6));
    }
    b.y += 12;

    let row = b.row(32);
    b.segments(row, &[("Verschieben", Action::SetMoved(true), draft.moved), ("Fällt aus", Action::SetMoved(false), !draft.moved)]);
    b.y += 42;
    if draft.moved {
        let control = b.setting_row("Neuer Tag", 150);
        b.stepper(control, &format_date(draft.new_start), (glyph::CHEVRON_LEFT, glyph::CHEVRON_RIGHT), Action::DraftDay);
        b.y += 38;
        let control = b.setting_row("Beginn", 150);
        b.stepper(control, &format_time(draft.new_start), (glyph::REMOVE, glyph::ADD), Action::DraftTime);
        b.y += 40;
    }

    b.section("Anlass");
    let row = b.row(32);
    let notes: Vec<(&str, Action, bool)> = NOTES.iter().enumerate().map(|(i, (_, label))| (*label, Action::SetNote(i), draft.note == i)).collect();
    b.segments(row, &notes);
    b.y += 44;

    b.button_pair(
        34,
        ("", "Speichern", Action::SaveChange, Ink::Accent, Ink::OnAccent),
        ("", "Abbrechen", Action::Back, Ink::Button, Ink::Text),
    );
}

/// Welche Aktion liegt an der Stelle (in DIP)? Spätere Elemente liegen oben.
pub fn action_at(app: &App, now: Ticks, x: f32, y: f32) -> Option<Action> {
    layout(app, now).elements.iter().rev().find_map(|e| match e {
        Element::Clickable(r, action, _) if r.contains(x, y) => Some(*action),
        _ => None,
    })
}

/// Aktion fürs Mausrad an der Stelle (Zahlenfelder), in Drehrichtung.
pub fn wheel_action_at(app: &App, now: Ticks, x: f32, y: f32, direction: i32) -> Option<Action> {
    layout(app, now).elements.iter().rev().find_map(|e| match e {
        Element::Wheel(r, action) if r.contains(x, y) => action.wheel(direction),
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
            Element::Wheel(..) => {}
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
