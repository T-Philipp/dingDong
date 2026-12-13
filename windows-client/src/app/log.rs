//! Kurzes Protokoll in %APPDATA%\dingDong\dingdong.log (wird ab 128 KB neu begonnen).

use crate::win::system;
use dingdong::clock::format_timestamp;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

const MAX_BYTES: u64 = 128 * 1024;

static LOG_FILE: OnceLock<PathBuf> = OnceLock::new();

pub fn init(file: &std::path::Path) {
    let _ = LOG_FILE.set(file.to_path_buf());
}

/// Schreibt eine Zeile mit Zeitstempel. Funktioniert aus jedem Thread.
pub fn write(message: &str) {
    let Some(file) = LOG_FILE.get() else { return };
    if std::fs::metadata(file).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = std::fs::remove_file(file);
    }
    let line = format!("[{}] {message}\r\n", format_timestamp(system::local_now()));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(line.as_bytes());
    }
}
