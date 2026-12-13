//! Wiedergabe von MP3/WAV über MCI (in Windows eingebaut, kein Zusatzpaket).

use super::{HWND, from_wide, wide};
use std::path::Path;
use std::ptr::null_mut;
use windows_sys::Win32::Media::Multimedia::{mciGetErrorStringW, mciSendStringW};

/// Diese Meldung bekommt das Benachrichtigungsfenster, wenn die Wiedergabe endet.
pub use windows_sys::Win32::Media::MM_MCINOTIFY as FINISHED_MESSAGE;

#[derive(Default)]
pub struct Player {
    pub playing: bool,
}

impl Player {
    /// Spielt die Datei ab. Am Ende (oder nach `stop`) kommt [`FINISHED_MESSAGE`] bei `notify` an.
    pub fn play(&mut self, file: &Path, notify: HWND) -> Result<(), String> {
        command("close dingdong", null_mut()).ok();
        command(&format!("open \"{}\" type mpegvideo alias dingdong", file.display()), null_mut())?;
        if let Err(e) = command("play dingdong notify", notify) {
            command("close dingdong", null_mut()).ok();
            return Err(e);
        }
        self.playing = true;
        Ok(())
    }

    /// Bricht die Wiedergabe ab; die Abschlussmeldung folgt trotzdem.
    pub fn stop(&self) {
        command("stop dingdong", null_mut()).ok();
    }

    /// Nach der Abschlussmeldung aufrufen: Gerät freigeben.
    pub fn finished(&mut self) {
        command("close dingdong", null_mut()).ok();
        self.playing = false;
    }
}

fn command(text: &str, notify: HWND) -> Result<(), String> {
    let text = wide(text);
    let code = unsafe { mciSendStringW(text.as_ptr(), null_mut(), 0, notify) };
    if code == 0 { Ok(()) } else { Err(error_text(code)) }
}

fn error_text(code: u32) -> String {
    let mut buffer = [0u16; 256];
    if unsafe { mciGetErrorStringW(code, buffer.as_mut_ptr(), buffer.len() as u32) } != 0 {
        from_wide(&buffer)
    } else {
        format!("MCI-Fehler {code}")
    }
}
