//! Der gesamte Zustand der App an einer Stelle.

use crate::ui::flyout::{Action as FlyoutAction, View};
use crate::ui::popup::Button as PopupButton;
use crate::ui::theme::{Fonts, Palette};
use crate::win::audio::Player;
use crate::win::tray::Tray;
use crate::win::{HICON, HWND};
use dingdong::clock::Ticks;
use dingdong::schedule::Slot;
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
    pub slots: Vec<Slot>,
    /// Zeitpunkt des letzten erfolgreichen Abrufs (None = Zeiten nur aus dem Zwischenspeicher)
    pub fetched_at: Option<Ticks>,
    pub next_gong: Option<Ticks>,
    /// Zuletzt gespielter, verpasster oder ausgesetzter Gong. Frühere Termine zählen nicht mehr.
    pub handled_until: Ticks,
    pub skipped: Option<Skip>,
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

/// Tray-Symbole: [dunkle Taskleiste, helle Taskleiste] × [normal, klingelnd].
pub struct TrayIcons {
    pub normal: [HICON; 2],
    pub ringing: [HICON; 2],
}

impl TrayIcons {
    pub fn pick(&self, ringing: bool, dark_taskbar: bool) -> HICON {
        let set = if ringing { &self.ringing } else { &self.normal };
        set[if dark_taskbar { 0 } else { 1 }]
    }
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
