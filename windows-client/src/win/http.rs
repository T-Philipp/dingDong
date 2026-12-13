//! HTTP-Abruf über WinHTTP (in Windows eingebaut, nutzt auch Proxy-Einstellungen).

use super::wide;
use dingdong::url::HttpUrl;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::*;

/// Antworten über dieser Größe werden abgelehnt (die Zeiten-JSON hat wenige hundert Bytes).
const MAX_BYTES: usize = 64 * 1024;

/// Lädt `url` per GET und liefert den Text der Antwort (nur bei HTTP 200).
pub fn get(url: &str) -> Result<String, String> {
    let url = HttpUrl::parse(url).ok_or("ungültige URL")?;
    let session = Handle::open(unsafe {
        WinHttpOpen(wide("dingDong/2").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0)
    })?;
    unsafe { WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 10_000) };
    let connection = Handle::open(unsafe { WinHttpConnect(session.0, wide(&url.host).as_ptr(), url.port, 0) })?;
    let flags = if url.secure { WINHTTP_FLAG_SECURE } else { 0 };
    let request = Handle::open(unsafe {
        WinHttpOpenRequest(connection.0, wide("GET").as_ptr(), wide(&url.path).as_ptr(), null(), null(), null(), flags)
    })?;
    unsafe {
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return Err(failure("Abruf"));
        }
    }
    let status = status_code(&request);
    if status != 200 {
        return Err(format!("HTTP {status}"));
    }
    String::from_utf8(read_body(&request)?).map_err(|_| "Antwort ist kein UTF-8".into())
}

fn status_code(request: &Handle) -> u32 {
    let (mut status, mut size) = (0u32, 4u32);
    let level = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
    unsafe { WinHttpQueryHeaders(request.0, level, null(), (&raw mut status).cast(), &mut size, null_mut()) };
    status
}

fn read_body(request: &Handle) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let mut read = 0u32;
        if unsafe { WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read) } == 0 {
            return Err(failure("Lesen"));
        }
        if read == 0 {
            return Ok(body);
        }
        body.extend_from_slice(&chunk[..read as usize]);
        if body.len() > MAX_BYTES {
            return Err("Antwort zu groß".into());
        }
    }
}

fn failure(step: &str) -> String {
    format!("{step} fehlgeschlagen (Fehler {})", unsafe { GetLastError() })
}

/// WinHTTP-Handle, das sich beim Verlassen des Gültigkeitsbereichs selbst schließt.
struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn open(raw: *mut core::ffi::c_void) -> Result<Handle, String> {
        if raw.is_null() { Err(failure("Verbindung")) } else { Ok(Handle(raw)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}
