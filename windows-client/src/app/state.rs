//! Der gesamte Zustand der App an einer Stelle.

use crate::ui::flyout::{Action as FlyoutAction, View};
use crate::ui::popup::Button as PopupButton;
use crate::ui::theme::{Fonts, Palette};
use crate::win::audio::Player;
use crate::win::tray::Tray;
use crate::win::{HICON, HWND};
use dingdong::clock::Ticks;
use dingdong::schedule::{Occurrence, Timetable};
use dingdong::settings::Settings;
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::SystemTime;

pub struct App {
    pub windows: Windows,
    pub tray: Tray,
    pub tray_icons: TrayIcons,
    pub files: Files,
    pub settings: Settings,
    /// Änderungszeit der settings.ini beim letzten Lesen (erkennt Änderungen von Hand)
    pub settings_read_at: Option<SystemTime>,
    pub schedule: Schedule,
    pub phase: Phase,
    pub player: Player,
    pub popup: PopupState,
    pub flyout: FlyoutState,
    pub look: Look,
}

/// Was die App gerade tut. Genau ein Zustand gilt; unmögliche Kombinationen gibt es nicht.
pub enum Phase {
    /// Wartet auf den nächsten Termin.
    Idle,
    /// Vorwarnung läuft, das Hinweisfenster ist offen.
    Warning(Warning),
    /// Der Gong läuft (Hinweisfenster mit Stopp-Knopf, sofern Vorwarnung aktiv).
    Playing,
    /// Abschlussmeldung nach einem Probelauf oder bei einem Fehler; schließt sich selbst.
    Notice(Notice),
}

pub struct Warning {
    pub gong_at: Ticks,
    /// „Regler ist oben“ wurde geklickt.
    pub acknowledged: bool,
    /// Probelauf: kein echter Gong am Ende.
    pub rehearsal: bool,
    /// Kompaktanzeige wurde per Klick wieder aufgeklappt.
    pub expanded: bool,
}

pub struct Notice {
    pub title: String,
    pub message: String,
    pub is_error: bool,
}

pub struct Schedule {
    /// Zuletzt geladene Online-Liste (bei Quelle „online“)
    pub online: Timetable,
    /// Zeitpunkt des letzten erfolgreichen Abrufs (None = Zeiten nur aus dem Zwischenspeicher)
    pub fetched_at: Option<Ticks>,
    /// Der letzte Abruf ist fehlgeschlagen.
    pub fetch_failed: bool,
    /// Nächster Termin (Gong, Beginn, ggf. Anlass)
    pub next: Option<Occurrence>,
    /// Zuletzt gespielter, verpasster oder ausgesetzter Gong. Frühere Termine zählen nicht mehr.
    pub handled_until: Ticks,
    pub skipped: Option<Skip>,
}

impl Schedule {
    pub fn new(online: Timetable) -> Schedule {
        Schedule { online, fetched_at: None, fetch_failed: false, next: None, handled_until: 0, skipped: None }
    }

    pub fn next_gong(&self) -> Option<Ticks> {
        self.next.as_ref().map(|o| o.gong_at)
    }
}

/// Ein ausgesetzter Gong, den „Doch läuten“ zurücknehmen kann.
pub struct Skip {
    pub gong_at: Ticks,
    pub previous_handled_until: Ticks,
}

pub struct Windows {
    /// Unsichtbares Hauptfenster: Tray, Timer, Systemmeldungen
    pub main: HWND,
    pub popup: HWND,
    pub flyout: HWND,
}

/// Tray-Symbole für die aktuelle Größe und Taskleistenfarbe: ruhig und klingelnd.
pub struct TrayIcons {
    pub quiet: HICON,
    pub ringing: HICON,
}

/// Alle Dateien liegen unter %APPDATA%\dingDong, Zusatz-Sounds neben der EXE.
pub struct Files {
    /// Ordner „audio“ neben der EXE (zusätzliche Sounds)
    pub audio_dir: PathBuf,
    pub settings: PathBuf,
    pub times_cache: PathBuf,
    pub log: PathBuf,
    /// Eingebauter Gong, beim ersten Abspielen aus der EXE entpackt
    pub builtin_sound: PathBuf,
}

pub struct PopupState {
    /// Aktuelle Größe in DIP (None = versteckt)
    pub size: Option<(i32, i32)>,
    pub hover: Option<PopupButton>,
    pub animating: bool,
}

pub struct FlyoutState {
    pub visible: bool,
    /// Wann es zuletzt geschlossen wurde (verhindert sofortiges Wiederöffnen durch denselben Klick)
    pub hidden_at_ms: u64,
    pub view: View,
    pub hover: Option<FlyoutAction>,
    pub sound_list_open: bool,
    pub confirm_exit: bool,
    pub autostart: bool,
    /// Sounds im audio-Ordner (beim Öffnen eingelesen)
    pub sounds: Vec<String>,
    /// Entwurf in der Ansicht „Ausnahme hinzufügen“
    pub draft: Option<Draft>,
    /// Kurzer Hinweis in der Zeiten-Ansicht (z. B. „Keine Adresse in der Zwischenablage“)
    pub hint: Option<String>,
}

/// Ausnahme, die gerade im Flyout zusammengestellt wird.
pub struct Draft {
    /// Kommende Termine zur Auswahl (beim Öffnen berechnet)
    pub choices: Vec<Occurrence>,
    /// Gewählter Termin (Index in `choices`)
    pub chosen: usize,
    /// true = verschieben, false = fällt aus
    pub moved: bool,
    /// Neuer Beginn (Datum und Uhrzeit) beim Verschieben
    pub new_start: Ticks,
    /// Index in `ui::flyout::NOTES`
    pub note: usize,
}

impl FlyoutState {
    pub fn new() -> FlyoutState {
        FlyoutState {
            visible: false,
            hidden_at_ms: 0,
            view: View::Main,
            hover: None,
            sound_list_open: false,
            confirm_exit: false,
            autostart: false,
            sounds: Vec::new(),
            draft: None,
            hint: None,
        }
    }
}

pub struct Look {
    pub dark: bool,
    pub taskbar_dark: bool,
    pub dpi: u32,
    pub fonts: Fonts,
    pub palette: Palette,
}

impl Look {
    /// Faktor von DIP zu echten Pixeln.
    pub fn scale(&self) -> f32 {
        self.dpi as f32 / 96.0
    }
}

/// Timer des Hauptfensters.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Timer {
    /// Nächste Neuberechnung bzw. Beginn der Vorwarnung
    Schedule = 1,
    /// Sekündlich während der Vorwarnung
    Countdown,
    /// Exakter Gong-Zeitpunkt
    Gong,
    /// Abschlussmeldung schließen
    CloseNotice,
    /// Zeiten vom Server holen (alle 6 Stunden)
    RefreshTimes,
    /// PC-Uhr per NTP prüfen (täglich)
    CheckClock,
    /// ~30 Bilder/s, nur solange das Hinweisfenster animiert
    Animation,
    /// Flyout-Anzeige auffrischen, solange es offen ist
    FlyoutRefresh,
}

impl Timer {
    pub const ALL: [Timer; 8] = [
        Timer::Schedule,
        Timer::Countdown,
        Timer::Gong,
        Timer::CloseNotice,
        Timer::RefreshTimes,
        Timer::CheckClock,
        Timer::Animation,
        Timer::FlyoutRefresh,
    ];

    pub fn id(self) -> usize {
        self as usize
    }

    pub fn from_id(id: usize) -> Option<Timer> {
        Timer::ALL.into_iter().find(|t| t.id() == id)
    }
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn install(app: App) {
    APP.with(|cell| *cell.borrow_mut() = Some(app));
}

/// Zugriff auf den App-Zustand.
///
/// Windows stellt manche Meldungen verschachtelt zu (z. B. während ein Fenster
/// gerade angezeigt wird). Ist der Zustand in dem Moment schon in Benutzung,
/// liefert das `None` und die Meldung bekommt das Windows-Standardverhalten.
pub fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok().and_then(|mut app| app.as_mut().map(f)))
}
