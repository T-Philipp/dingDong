//! Dateien: Einstellungen, Zwischenspeicher der Zeiten, Sounds.

use super::state::{App, Files};
use super::{gong, log, sync};
use dingdong::schedule::{Slot, parse_times};
use dingdong::settings::Settings;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Eingebauter Standard-Gong (aus dem Repo-Ordner audio/).
const BUILTIN_SOUND: &[u8] = include_bytes!("../../../audio/Schulgong-freundlich.mp3");

impl Files {
    /// Daten unter %APPDATA%\dingDong, Zusatz-Sounds im Ordner „audio“ neben der EXE.
    pub fn locate() -> Files {
        let data_dir = std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| ".".into()).join("dingDong");
        let _ = std::fs::create_dir_all(&data_dir);
        let audio_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("audio")))
            .unwrap_or_else(|| data_dir.join("audio"));
        Files {
            settings: data_dir.join("settings.ini"),
            times_cache: data_dir.join("zeiten.json"),
            log: data_dir.join("dingdong.log"),
            builtin_sound: data_dir.join("eingebauter-gong.mp3"),
            audio_dir,
        }
    }
}

/// Liest die Einstellungen; legt die Datei mit Standardwerten an, falls sie fehlt.
pub fn load_settings(files: &Files) -> (Settings, Option<SystemTime>) {
    if !files.settings.exists() {
        let _ = std::fs::write(&files.settings, Settings::default().to_ini());
    }
    let settings = std::fs::read_to_string(&files.settings).map(|text| Settings::parse(&text)).unwrap_or_default();
    (settings, modified_at(&files.settings))
}

pub fn save_settings(app: &mut App) {
    let _ = std::fs::write(&app.files.settings, app.settings.to_ini());
    app.settings_read_at = modified_at(&app.files.settings);
}

/// Übernimmt Änderungen, die jemand von Hand in der settings.ini gemacht hat.
pub fn reload_settings_if_changed(app: &mut App) {
    let modified = modified_at(&app.files.settings);
    if modified.is_none() || modified == app.settings_read_at {
        return;
    }
    let (settings, read_at) = load_settings(&app.files);
    let url_changed = settings.url != app.settings.url;
    let lead_changed = settings.lead_minutes != app.settings.lead_minutes;
    app.settings = settings;
    app.settings_read_at = read_at;
    log::write("Einstellungen neu geladen");
    if url_changed {
        app.schedule.fetched_at = None;
        sync::fetch_times(app);
    }
    if lead_changed {
        gong::reschedule(app);
    }
}

fn modified_at(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Zuletzt erfolgreich geladene Zeiten (damit es auch ohne Internet funktioniert).
pub fn read_cached_times(files: &Files) -> Vec<Slot> {
    std::fs::read_to_string(&files.times_cache).map(|json| parse_times(&json)).unwrap_or_default()
}

/// Ausgewählter Sound aus dem audio-Ordner, sonst der eingebaute Gong.
pub fn sound_file(app: &App) -> PathBuf {
    if let Some(file) = selected_sound(app) {
        return file;
    }
    let builtin = &app.files.builtin_sound;
    let up_to_date = std::fs::metadata(builtin).is_ok_and(|m| m.len() == BUILTIN_SOUND.len() as u64);
    if !up_to_date {
        let _ = std::fs::write(builtin, BUILTIN_SOUND);
    }
    builtin.clone()
}

/// Anzeigename des aktuellen Sounds.
pub fn sound_label(app: &App) -> String {
    match selected_sound(app) {
        Some(_) => app.settings.sound.clone(),
        None => "Eingebauter Gong".into(),
    }
}

fn selected_sound(app: &App) -> Option<PathBuf> {
    let name = &app.settings.sound;
    let file = app.files.audio_dir.join(name);
    (!name.is_empty() && file.is_file()).then_some(file)
}

/// MP3- und WAV-Dateien im audio-Ordner, alphabetisch.
pub fn list_sounds(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| {
            let lower = name.to_lowercase();
            lower.ends_with(".mp3") || lower.ends_with(".wav")
        })
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}
