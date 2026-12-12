//! dingDong – Tray-App, die vor den Zusammenkünften einen Gong abspielt.
//!
//! Aufbau: ein unsichtbares Hauptfenster (Tray, Timer, Systemereignisse) und ein
//! kleines Popup-Fenster für die Vorwarnung. Der Prozess schläft zwischen den
//! Terminen komplett; geweckt wird er höchstens stündlich zur Neuberechnung.
#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn, clippy::missing_safety_doc)]

mod ffi;
mod logic;

use ffi::*;
use logic::*;
use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::SystemTime;

const GONG_MP3: &[u8] = include_bytes!("../../pico/audio/gong.mp3");
const ICON_ICO: &[u8] = include_bytes!("../assets/bell.ico");

const WM_TRAY: u32 = WM_APP + 1;
const WM_FETCHED: u32 = WM_APP + 2;
const WM_NTP: u32 = WM_APP + 3;

const T_SCHED: usize = 1; // nächste Neuberechnung / Beginn der Vorwarnung
const T_TICK: usize = 2; // Countdown-Anzeige (nur während der Vorwarnung)
const T_GONG: usize = 3; // exakter Gong-Zeitpunkt
const T_CLOSE: usize = 4; // Popup nach dem Gong schließen
const T_REFRESH: usize = 5; // Zeiten vom Server holen
const T_NTP: usize = 6; // Uhrzeit prüfen

const B_ACK: u8 = 1;
const B_SKIP: u8 = 2;
const B_STOP: u8 = 3;
const B_CLOSE: u8 = 4;

const CMD_HEADER: usize = 1;
const CMD_PLAY: usize = 2;
const CMD_TEST: usize = 3;
const CMD_REFRESH: usize = 4;
const CMD_AUDIO_DIR: usize = 5;
const CMD_AUTOSTART: usize = 6;
const CMD_SETTINGS: usize = 7;
const CMD_EXIT: usize = 8;
const CMD_LEAD: usize = 20; // 20..=22
const CMD_SOUND: usize = 100; // 100 = eingebaut, 101.. = Dateien

const TEST_LEAD: i64 = 45 * TPS;
const URGENT: i64 = 30 * TPS;
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

static NTP_OFFSET: AtomicI64 = AtomicI64::new(0);
static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();
static GDIP_OK: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Warn,
    Playing,
    Done,
}

enum Action {
    Open(PathBuf),
    Exit,
}

struct Fonts {
    small: HFONT,
    body: HFONT,
    big: HFONT,
}

struct Pal {
    bg: u32,
    border: u32,
    text: u32,
    text2: u32,
    accent: u32,
    accent_hover: u32,
    on_accent: u32,
    warn: u32,
    success: u32,
    track: u32,
    btn: u32,
    btn_hover: u32,
}

struct App {
    hwnd: HWND,
    popup: HWND,
    icon: HICON,
    taskbar_msg: u32,
    data_dir: PathBuf,
    audio_dir: PathBuf,
    settings: Settings,
    settings_mtime: Option<SystemTime>,
    slots: Vec<Slot>,
    last_fetch: Option<i64>,
    next_gong: Option<i64>,
    phase: Phase,
    gong_at: i64,
    acked: bool,
    test: bool,
    force_full: bool,
    last_handled: i64,
    playing: bool,
    done_title: String,
    done_msg: String,
    done_err: bool,
    shown: Option<bool>, // None = versteckt, Some(true) = kompakt
    hover: u8,
    dpi: u32,
    dark: bool,
    fonts: Fonts,
    menu_sounds: Vec<String>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Zugriff auf den App-Zustand. Wird eine Fenstermeldung verschachtelt
/// zugestellt, während der Zustand schon in Benutzung ist, liefert das `None`
/// und die Meldung läuft über `DefWindowProcW`.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn ft_i64(ft: FILETIME) -> i64 {
    ((ft.dwHighDateTime as i64) << 32) | ft.dwLowDateTime as i64
}

/// Lokale Wanduhrzeit in Ticks, korrigiert um die per NTP gemessene Abweichung.
fn now_local() -> i64 {
    unsafe {
        let mut st = SYSTEMTIME::default();
        GetLocalTime(&mut st);
        let mut ft = FILETIME::default();
        SystemTimeToFileTime(&st, &mut ft);
        ft_i64(ft) + NTP_OFFSET.load(Ordering::Relaxed)
    }
}

fn log(msg: &str) {
    let Some(p) = LOG_PATH.get() else { return };
    let mut st = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut st) };
    let line = format!(
        "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}] {msg}\r\n",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    );
    if std::fs::metadata(p).is_ok_and(|m| m.len() > 128 * 1024) {
        let _ = std::fs::remove_file(p);
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = f.write_all(line.as_bytes());
    }
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

fn palette(dark: bool) -> Pal {
    if dark {
        Pal {
            bg: rgb(32, 32, 32),
            border: rgb(64, 64, 64),
            text: rgb(255, 255, 255),
            text2: rgb(200, 200, 200),
            accent: rgb(96, 205, 255),
            accent_hover: rgb(130, 215, 255),
            on_accent: rgb(0, 0, 0),
            warn: rgb(252, 225, 0),
            success: rgb(108, 203, 95),
            track: rgb(70, 70, 70),
            btn: rgb(52, 52, 52),
            btn_hover: rgb(64, 64, 64),
        }
    } else {
        Pal {
            bg: rgb(249, 249, 249),
            border: rgb(210, 210, 210),
            text: rgb(26, 26, 26),
            text2: rgb(96, 96, 96),
            accent: rgb(0, 95, 184),
            accent_hover: rgb(0, 84, 160),
            on_accent: rgb(255, 255, 255),
            warn: rgb(157, 93, 0),
            success: rgb(15, 123, 15),
            track: rgb(220, 220, 220),
            btn: rgb(232, 232, 232),
            btn_hover: rgb(220, 220, 220),
        }
    }
}

fn main() {
    unsafe {
        let _mutex = CreateMutexW(null(), 1, w("Local\\dingDong-tray").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let gdip_in = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: null(), SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
        let mut gdip_token = 0usize;
        GDIP_OK.store(GdiplusStartup(&mut gdip_token, &gdip_in, null_mut()) == 0, Ordering::Relaxed);

        let data_dir = PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("dingDong");
        let _ = std::fs::create_dir_all(&data_dir);
        let _ = LOG_PATH.set(data_dir.join("dingdong.log"));
        let audio_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("audio")))
            .unwrap_or_else(|| data_dir.join("audio"));

        let hinst = GetModuleHandleW(null());
        let main_cls = w("dingDongMain");
        let pop_cls = w("dingDongPopup");
        let mut wc: WNDCLASSEXW = zeroed();
        wc.cbSize = size_of::<WNDCLASSEXW>() as u32;
        wc.hInstance = hinst;
        wc.lpfnWndProc = Some(main_proc);
        wc.lpszClassName = main_cls.as_ptr();
        RegisterClassExW(&wc);
        wc.lpfnWndProc = Some(popup_proc);
        wc.lpszClassName = pop_cls.as_ptr();
        wc.style = CS_DROPSHADOW;
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassExW(&wc);

        let title = w("dingDong");
        // Unsichtbares Top-Level-Fenster (kein Message-Only-Fenster), damit es
        // Broadcasts wie Standby-Resume, Zeitänderung und TaskbarCreated bekommt.
        let hwnd = CreateWindowExW(0, main_cls.as_ptr(), title.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), hinst, null());
        let popup = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            pop_cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0, 0, 10, 10,
            null_mut(), null_mut(), hinst, null(),
        );
        let corner = DWMWCP_ROUND;
        DwmSetWindowAttribute(popup, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const u32 as _, 4);

        let dark = system_dark();
        apply_theme(popup, dark);
        let dpi = GetDpiForSystem().max(96);
        let icon_px = GetSystemMetrics(SM_CXSMICON).max(16);
        let mut icon = ico_pick(ICON_ICO, icon_px as u32)
            .map(|b| CreateIconFromResourceEx(b.as_ptr(), b.len() as u32, 1, 0x0003_0000, icon_px, icon_px, 0))
            .unwrap_or(null_mut());
        if icon.is_null() {
            icon = LoadIconW(null_mut(), IDI_APPLICATION);
        }

        let settings_path = data_dir.join("settings.ini");
        if !settings_path.exists() {
            let _ = std::fs::write(&settings_path, serialize_settings(&Settings::default()));
        }
        let settings = std::fs::read_to_string(&settings_path).map(|s| parse_settings(&s)).unwrap_or_default();
        let settings_mtime = std::fs::metadata(&settings_path).and_then(|m| m.modified()).ok();
        let slots = std::fs::read_to_string(data_dir.join("zeiten.json")).map(|s| parse_times(&s)).unwrap_or_default();

        let app = App {
            hwnd,
            popup,
            icon,
            taskbar_msg: RegisterWindowMessageW(w("TaskbarCreated").as_ptr()),
            data_dir,
            audio_dir,
            settings,
            settings_mtime,
            slots,
            last_fetch: None,
            next_gong: None,
            phase: Phase::Idle,
            gong_at: 0,
            acked: false,
            test: false,
            force_full: false,
            last_handled: 0,
            playing: false,
            done_title: String::new(),
            done_msg: String::new(),
            done_err: false,
            shown: None,
            hover: 0,
            dpi,
            dark,
            fonts: make_fonts(dpi),
            menu_sounds: Vec::new(),
        };
        APP.with(|c| *c.borrow_mut() = Some(app));

        with(|a| {
            tray(a, NIM_ADD);
            reschedule(a);
            spawn_fetch(a);
        });
        spawn_ntp(hwnd);
        if std::env::args().any(|a| a == "--test") {
            // Probelauf direkt beim Start, z. B. zum Vorführen im Saal
            with(|a| start_warn(a, now_local() + TEST_LEAD, true));
        }
        SetTimer(hwnd, T_REFRESH, 6 * 3600 * 1000, null());
        SetTimer(hwnd, T_NTP, 24 * 3600 * 1000, null());
        log("Gestartet");

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// ───────────────────────── Hauptfenster ─────────────────────────

unsafe extern "system" fn main_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TRAY => {
            let ev = (lp as u32) & 0xFFFF;
            if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP {
                show_menu(h);
            }
            0
        }
        WM_TIMER => {
            with(|a| on_timer(a, wp));
            0
        }
        MM_MCINOTIFY => {
            with(|a| on_play_end(a));
            0
        }
        WM_FETCHED => {
            with(|a| on_fetched(a, wp != 0));
            0
        }
        WM_NTP | WM_TIMECHANGE => {
            with(|a| on_clock_changed(a));
            0
        }
        WM_POWERBROADCAST => {
            if wp == PBT_APMRESUMEAUTOMATIC || wp == PBT_APMRESUMESUSPEND {
                with(|a| {
                    log("Aus Standby aufgewacht");
                    on_clock_changed(a);
                    spawn_fetch(a);
                });
            }
            1
        }
        WM_SETTINGCHANGE => {
            if lp != 0 && wide_eq(lp as *const u16, "ImmersiveColorSet") {
                with(|a| {
                    a.dark = system_dark();
                    apply_theme(a.popup, a.dark);
                    InvalidateRect(a.popup, null(), 0);
                });
            }
            DefWindowProcW(h, m, wp, lp)
        }
        WM_DESTROY => {
            tray_delete(h);
            mci("close dd", null_mut());
            PostQuitMessage(0);
            0
        }
        _ => {
            if m >= 0xC000 && with(|a| a.taskbar_msg) == Some(m) {
                // Explorer neu gestartet: Tray-Icon wieder anmelden
                with(|a| tray(a, NIM_ADD));
                return 0;
            }
            DefWindowProcW(h, m, wp, lp)
        }
    }
}

unsafe fn on_timer(a: &mut App, id: usize) {
    match id {
        T_SCHED => {
            reload_settings_if_changed(a);
            reschedule(a);
        }
        T_TICK => tick(a),
        T_GONG => {
            KillTimer(a.hwnd, T_GONG);
            if a.phase == Phase::Warn {
                if now_local() + 20 * 10_000 < a.gong_at {
                    arm_gong(a); // Timer kam zu früh (z. B. nach NTP-Korrektur)
                } else {
                    do_gong(a);
                }
            }
        }
        T_CLOSE => close_popup(a),
        T_REFRESH => {
            reload_settings_if_changed(a);
            spawn_fetch(a);
        }
        T_NTP => spawn_ntp(a.hwnd),
        _ => {}
    }
}

// ───────────────────────── Ablaufsteuerung ─────────────────────────

/// Berechnet den nächsten Termin und stellt den Wecker – höchstens eine Stunde
/// im Voraus, damit Standby, Zeitumstellung oder Uhrkorrekturen nie stören.
unsafe fn reschedule(a: &mut App) {
    KillTimer(a.hwnd, T_SCHED);
    let now = now_local();
    a.next_gong = next_occurrence(&a.slots, now, a.last_handled);
    tray(a, NIM_MODIFY);
    if a.phase != Phase::Idle {
        return;
    }
    let Some(t) = a.next_gong else { return };
    let warn_at = t - a.settings.lead_min as i64 * 60 * TPS;
    if now >= warn_at {
        start_warn(a, t, false);
        return;
    }
    let ms = ((warn_at - now) / 10_000).clamp(50, 3_600_000);
    SetTimer(a.hwnd, T_SCHED, ms as u32, null());
}

unsafe fn start_warn(a: &mut App, t: i64, test: bool) {
    a.phase = Phase::Warn;
    a.gong_at = t;
    a.acked = false;
    a.test = test;
    a.force_full = false;
    if a.settings.lead_min == 0 && !test {
        do_gong(a);
        return;
    }
    log(if test { "Testlauf gestartet" } else { "Vorwarnung angezeigt" });
    SetTimer(a.hwnd, T_TICK, 1000, null());
    arm_gong(a);
    layout_popup(a);
}

unsafe fn arm_gong(a: &mut App) {
    let ms = ((a.gong_at - now_local()) / 10_000).clamp(1, i32::MAX as i64);
    SetTimer(a.hwnd, T_GONG, ms as u32, null());
}

unsafe fn tick(a: &mut App) {
    if a.phase == Phase::Warn && now_local() > a.gong_at + 3 * TPS {
        // Gong-Zeitpunkt ist verstrichen, ohne dass der Timer kam (Standby o. Ä.)
        log("Gong verpasst");
        a.last_handled = a.gong_at;
        close_popup(a);
        return;
    }
    layout_popup(a);
}

unsafe fn do_gong(a: &mut App) {
    KillTimer(a.hwnd, T_TICK);
    KillTimer(a.hwnd, T_GONG);
    if a.test {
        finish(a, "Test beendet", "Jetzt wäre der Gong gekommen.", false);
        return;
    }
    a.last_handled = a.gong_at;
    // Läuft schon ein manuell gestarteter Gong, zählt der als geplanter Gong.
    // Neu starten würde eine verspätete MCI-Meldung der alten Wiedergabe auslösen.
    let started = if a.playing { Ok(()) } else { play(a) };
    match started {
        Ok(()) => {
            log("Gong abgespielt");
            a.phase = Phase::Playing;
            if a.settings.lead_min > 0 {
                layout_popup(a);
            }
        }
        Err(e) => {
            log(&format!("Wiedergabe fehlgeschlagen: {e}"));
            finish(a, "Fehler", &format!("Gong konnte nicht abgespielt werden: {e}"), true);
        }
    }
}

unsafe fn on_play_end(a: &mut App) {
    mci("close dd", null_mut());
    a.playing = false;
    if a.phase == Phase::Playing {
        if a.settings.lead_min == 0 {
            a.phase = Phase::Idle;
            reschedule(a);
        } else {
            finish(a, "Gong gespielt", "Der PC-Regler kann jetzt wieder runter.", false);
        }
    }
}

unsafe fn finish(a: &mut App, title: &str, msg: &str, err: bool) {
    KillTimer(a.hwnd, T_TICK);
    KillTimer(a.hwnd, T_GONG);
    a.phase = Phase::Done;
    a.done_title = title.into();
    a.done_msg = msg.into();
    a.done_err = err;
    layout_popup(a);
    SetTimer(a.hwnd, T_CLOSE, if err { 60_000 } else { 10_000 }, null());
}

unsafe fn close_popup(a: &mut App) {
    for t in [T_CLOSE, T_TICK, T_GONG] {
        KillTimer(a.hwnd, t);
    }
    ShowWindow(a.popup, SW_HIDE);
    a.shown = None;
    a.phase = Phase::Idle;
    reschedule(a);
}

unsafe fn on_clock_changed(a: &mut App) {
    match a.phase {
        Phase::Idle => reschedule(a),
        Phase::Warn if now_local() > a.gong_at + 3 * TPS => {
            log("Gong verpasst (Standby oder Zeitsprung)");
            if !a.test {
                a.last_handled = a.gong_at;
            }
            close_popup(a);
        }
        Phase::Warn => arm_gong(a),
        _ => {}
    }
}

unsafe fn on_fetched(a: &mut App, ok: bool) {
    if ok {
        if let Ok(s) = std::fs::read_to_string(a.data_dir.join("zeiten.json")) {
            a.slots = parse_times(&s);
        }
        a.last_fetch = Some(now_local());
    }
    reschedule(a);
}

// ───────────────────────── Audio ─────────────────────────

unsafe fn mci(cmd: &str, cb: HWND) -> u32 {
    mciSendStringW(w(cmd).as_ptr(), null_mut(), 0, cb)
}

unsafe fn mci_error(code: u32) -> String {
    let mut buf = [0u16; 256];
    if mciGetErrorStringW(code, buf.as_mut_ptr(), 256) != 0 {
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        return String::from_utf16_lossy(&buf[..n]);
    }
    format!("MCI-Fehler {code}")
}

unsafe fn play(a: &mut App) -> Result<(), String> {
    let path = sound_path(a);
    mci("close dd", null_mut());
    let e = mci(&format!("open \"{}\" type mpegvideo alias dd", path.display()), null_mut());
    if e != 0 {
        return Err(mci_error(e));
    }
    let e = mci("play dd notify", a.hwnd);
    if e != 0 {
        mci("close dd", null_mut());
        return Err(mci_error(e));
    }
    a.playing = true;
    Ok(())
}

fn sound_path(a: &App) -> PathBuf {
    if !a.settings.sound.is_empty() {
        let p = a.audio_dir.join(&a.settings.sound);
        if p.is_file() {
            return p;
        }
    }
    let p = a.data_dir.join("gong.mp3");
    if std::fs::metadata(&p).map(|m| m.len() != GONG_MP3.len() as u64).unwrap_or(true) {
        let _ = std::fs::write(&p, GONG_MP3);
    }
    p
}

fn list_sounds(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| {
            let l = n.to_ascii_lowercase();
            l.ends_with(".mp3") || l.ends_with(".wav")
        })
        .collect();
    v.sort_by_key(|n| n.to_lowercase());
    v
}

// ───────────────────────── Netzwerk ─────────────────────────

fn spawn_fetch(a: &App) {
    let url = a.settings.url.clone();
    let cache = a.data_dir.join("zeiten.json");
    let h = a.hwnd as isize;
    std::thread::spawn(move || {
        let ok = match http_get(&url) {
            Ok(body) if !parse_times(&body).is_empty() => std::fs::write(&cache, body).is_ok(),
            Ok(_) => {
                log(&format!("{url}: keine gültigen Zeiten enthalten"));
                false
            }
            Err(e) => {
                log(&format!("Zeiten abrufen fehlgeschlagen ({url}): {e}"));
                false
            }
        };
        unsafe { PostMessageW(h as HWND, WM_FETCHED, ok as usize, 0) };
    });
}

struct Inet(HINTERNET);
impl Drop for Inet {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

fn http_get(url: &str) -> Result<String, String> {
    let (secure, host, port, path) = split_url(url).ok_or("ungültige URL")?;
    unsafe {
        let fail = |what: &str| format!("{what} fehlgeschlagen (Fehler {})", GetLastError());
        let s = Inet(WinHttpOpen(w("dingDong/2").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0));
        if s.0.is_null() {
            return Err(fail("WinHttpOpen"));
        }
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 10_000);
        let c = Inet(WinHttpConnect(s.0, w(&host).as_ptr(), port, 0));
        if c.0.is_null() {
            return Err(fail("Verbindung"));
        }
        let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
        let r = Inet(WinHttpOpenRequest(c.0, w("GET").as_ptr(), w(&path).as_ptr(), null(), null(), null(), flags));
        if r.0.is_null() {
            return Err(fail("Anfrage"));
        }
        if WinHttpSendRequest(r.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(r.0, null_mut()) == 0 {
            return Err(fail("Abruf"));
        }
        let (mut status, mut len) = (0u32, 4u32);
        WinHttpQueryHeaders(
            r.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status as *mut u32 as _,
            &mut len,
            null_mut(),
        );
        if status != 200 {
            return Err(format!("HTTP {status}"));
        }
        let mut body = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let mut n = 0u32;
            if WinHttpReadData(r.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n) == 0 {
                return Err(fail("Lesen"));
            }
            if n == 0 {
                break;
            }
            body.extend_from_slice(&buf[..n as usize]);
            if body.len() > 64 * 1024 {
                return Err("Antwort zu groß".into());
            }
        }
        String::from_utf8(body).map_err(|_| "keine gültige UTF-8-Antwort".into())
    }
}

fn spawn_ntp(h: HWND) {
    let h = h as isize;
    std::thread::spawn(move || {
        for host in ["pool.ntp.org", "time.windows.com", "time.google.com"] {
            if let Some(off) = ntp_offset(host) {
                if off.abs() < 30 * DAY {
                    let old = NTP_OFFSET.swap(off, Ordering::Relaxed);
                    if (off - old).abs() > TPS {
                        log(&format!("PC-Uhr weicht um {:.1} s ab, wird ausgeglichen", off as f64 / TPS as f64));
                    }
                    unsafe { PostMessageW(h as HWND, WM_NTP, 0, 0) };
                }
                return;
            }
        }
        log("NTP nicht erreichbar, nutze PC-Uhr");
    });
}

/// Abweichung NTP-Zeit minus Systemzeit in Ticks.
fn ntp_offset(host: &str) -> Option<i64> {
    use std::net::UdpSocket;
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.set_read_timeout(Some(std::time::Duration::from_secs(3))).ok()?;
    s.connect((host, 123)).ok()?;
    let mut p = [0u8; 48];
    p[0] = 0x1B; // Version 3, Client
    s.send(&p).ok()?;
    if s.recv(&mut p).ok()? < 48 {
        return None;
    }
    let secs = u32::from_be_bytes([p[40], p[41], p[42], p[43]]) as i64;
    let frac = u32::from_be_bytes([p[44], p[45], p[46], p[47]]) as i64;
    // 1601-01-01 → 1900-01-01 sind 9 435 484 800 Sekunden
    let ntp = (secs + 9_435_484_800) * TPS + ((frac * TPS) >> 32);
    let mut ft = FILETIME::default();
    unsafe { GetSystemTimeAsFileTime(&mut ft) };
    Some(ntp - ft_i64(ft))
}

// ───────────────────────── Einstellungen & System ─────────────────────────

fn settings_path(a: &App) -> PathBuf {
    a.data_dir.join("settings.ini")
}

fn save_settings(a: &mut App) {
    let p = settings_path(a);
    let _ = std::fs::write(&p, serialize_settings(&a.settings));
    a.settings_mtime = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
}

unsafe fn reload_settings_if_changed(a: &mut App) {
    let p = settings_path(a);
    let mt = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
    if mt.is_none() || mt == a.settings_mtime {
        return;
    }
    let Ok(txt) = std::fs::read_to_string(&p) else { return };
    let new = parse_settings(&txt);
    let url_changed = new.url != a.settings.url;
    let lead_changed = new.lead_min != a.settings.lead_min;
    a.settings = new;
    a.settings_mtime = mt;
    log("Einstellungen neu geladen");
    if url_changed {
        a.last_fetch = None;
        spawn_fetch(a);
    }
    if lead_changed && a.phase == Phase::Idle {
        reschedule(a);
    }
}

unsafe fn autostart_enabled() -> bool {
    let mut len = 0u32;
    RegGetValueW(hkcu(), w(RUN_KEY).as_ptr(), w("dingDong").as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut len) == 0
}

unsafe fn set_autostart(on: bool) {
    if on {
        let Ok(exe) = std::env::current_exe() else { return };
        let val = w(&format!("\"{}\"", exe.display()));
        RegSetKeyValueW(hkcu(), w(RUN_KEY).as_ptr(), w("dingDong").as_ptr(), REG_SZ, val.as_ptr() as _, (val.len() * 2) as u32);
    } else {
        RegDeleteKeyValueW(hkcu(), w(RUN_KEY).as_ptr(), w("dingDong").as_ptr());
    }
}

unsafe fn system_dark() -> bool {
    let (mut v, mut len) = (1u32, 4u32);
    let key = w("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    RegGetValueW(hkcu(), key.as_ptr(), w("AppsUseLightTheme").as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut u32 as _, &mut len) == 0
        && v == 0
}

/// Dunkle/helle Kontextmenüs (undokumentierte, seit Windows 10 1903 stabile
/// uxtheme-Ordinals 135/136) und Rahmenfarbe des Popups (Windows 11).
unsafe fn apply_theme(popup: HWND, dark: bool) {
    let ux = LoadLibraryW(w("uxtheme.dll").as_ptr());
    if !ux.is_null() {
        if let Some(f) = GetProcAddress(ux, 135usize as *const u8) {
            let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            set_mode(if dark { 2 } else { 3 }); // ForceDark / ForceLight
        }
        if let Some(f) = GetProcAddress(ux, 136usize as *const u8) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(f);
            flush();
        }
    }
    let border = palette(dark).border;
    DwmSetWindowAttribute(popup, DWMWA_BORDER_COLOR, &border as *const u32 as _, 4);
}

unsafe fn wide_eq(p: *const u16, s: &str) -> bool {
    let mut i = 0;
    for c in s.encode_utf16() {
        if *p.add(i) != c {
            return false;
        }
        i += 1;
    }
    *p.add(i) == 0
}

// ───────────────────────── Tray & Menü ─────────────────────────

unsafe fn tray(a: &App, msg: u32) {
    let mut d: NOTIFYICONDATAW = zeroed();
    d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = a.hwnd;
    d.uID = 1;
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = a.icon;
    let tip = match a.next_gong {
        Some(t) => format!("dingDong · nächster Gong {}", fmt_day_hm(t)),
        None => "dingDong · keine Zeiten".into(),
    };
    for (i, c) in tip.encode_utf16().take(127).enumerate() {
        d.szTip[i] = c;
    }
    Shell_NotifyIconW(msg, &mut d);
}

unsafe fn tray_delete(h: HWND) {
    let mut d: NOTIFYICONDATAW = zeroed();
    d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = h;
    d.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &mut d);
}

unsafe fn add(m: HMENU, flags: u32, id: usize, text: &str) {
    AppendMenuW(m, flags, id, w(text).as_ptr());
}

unsafe fn sep(m: HMENU) {
    AppendMenuW(m, MF_SEPARATOR, 0, null());
}

fn checked(on: bool) -> u32 {
    if on { MF_CHECKED } else { 0 }
}

unsafe fn build_menu(a: &mut App) -> HMENU {
    let m = CreatePopupMenu();
    let header = match a.next_gong {
        Some(t) => format!("Nächster Gong: {} · {}", fmt_day_hm(t), fmt_until(t - now_local())),
        None => "Keine Zeiten geladen".into(),
    };
    add(m, MF_STRING, CMD_HEADER, &header);
    SetMenuDefaultItem(m, CMD_HEADER as u32, 0);
    sep(m);
    add(m, MF_STRING, CMD_PLAY, if a.playing { "Gong stoppen" } else { "Gong jetzt abspielen" });
    let idle = if a.phase == Phase::Idle { MF_STRING } else { MF_GRAYED };
    add(m, idle, CMD_TEST, "Vorwarnung testen (ohne Gong)");
    sep(m);

    let z = CreatePopupMenu();
    if a.slots.is_empty() {
        add(z, MF_GRAYED, 0, "Keine Zeiten");
    }
    for s in &a.slots {
        add(z, MF_GRAYED, 0, &fmt_slot(s));
    }
    sep(z);
    let status = match a.last_fetch {
        Some(t) => format!("Aktualisiert um {}", fmt_hm(t)),
        None if !a.slots.is_empty() => "Aus dem Zwischenspeicher".into(),
        None => "Server nicht erreichbar".into(),
    };
    add(z, MF_GRAYED, 0, &status);
    add(z, MF_STRING, CMD_REFRESH, "Jetzt aktualisieren");
    AppendMenuW(m, MF_POPUP, z as usize, w("Zeiten").as_ptr());

    let s = CreatePopupMenu();
    a.menu_sounds = list_sounds(&a.audio_dir);
    let current = if a.menu_sounds.contains(&a.settings.sound) { a.settings.sound.clone() } else { String::new() };
    add(s, MF_STRING | checked(current.is_empty()), CMD_SOUND, "Eingebauter Gong");
    for (i, n) in a.menu_sounds.iter().enumerate() {
        add(s, MF_STRING | checked(*n == current), CMD_SOUND + 1 + i, n);
    }
    sep(s);
    add(s, MF_STRING, CMD_AUDIO_DIR, "Sound-Ordner öffnen");
    AppendMenuW(m, MF_POPUP, s as usize, w("Sound").as_ptr());

    let v = CreatePopupMenu();
    for (lead, label) in [(1u32, "1 Minute vorher"), (2, "2 Minuten vorher"), (0, "Keine Vorwarnung")] {
        add(v, MF_STRING | checked(a.settings.lead_min == lead), CMD_LEAD + lead as usize, label);
    }
    AppendMenuW(m, MF_POPUP, v as usize, w("Vorwarnung").as_ptr());

    add(m, MF_STRING | checked(autostart_enabled()), CMD_AUTOSTART, "Mit Windows starten");
    add(m, MF_STRING, CMD_SETTINGS, "Einstellungen bearbeiten…");
    sep(m);
    add(m, MF_STRING, CMD_EXIT, "Beenden");
    m
}

unsafe fn show_menu(h: HWND) {
    let Some(menu) = with(|a| {
        reload_settings_if_changed(a);
        build_menu(a)
    }) else {
        return;
    };
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    SetForegroundWindow(h);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, pt.x, pt.y, 0, h, null());
    PostMessageW(h, WM_NULL, 0, 0);
    DestroyMenu(menu);
    if cmd <= 0 {
        return;
    }
    // Aktionen, die Meldungen pumpen könnten, außerhalb des Zustandszugriffs ausführen
    match with(|a| on_command(a, cmd as usize)).flatten() {
        Some(Action::Open(p)) => {
            ShellExecuteW(h, w("open").as_ptr(), w(&p.to_string_lossy()).as_ptr(), null(), null(), SW_SHOWNORMAL);
        }
        Some(Action::Exit) => {
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
        None => {}
    }
}

unsafe fn on_command(a: &mut App, cmd: usize) -> Option<Action> {
    match cmd {
        CMD_PLAY => {
            if a.playing {
                mci("stop dd", null_mut());
            } else if let Err(e) = play(a) {
                log(&format!("Wiedergabe fehlgeschlagen: {e}"));
            }
        }
        CMD_TEST if a.phase == Phase::Idle => start_warn(a, now_local() + TEST_LEAD, true),
        CMD_REFRESH => spawn_fetch(a),
        CMD_AUDIO_DIR => {
            let _ = std::fs::create_dir_all(&a.audio_dir);
            return Some(Action::Open(a.audio_dir.clone()));
        }
        CMD_AUTOSTART => set_autostart(!autostart_enabled()),
        CMD_SETTINGS => {
            if !settings_path(a).exists() {
                save_settings(a);
            }
            return Some(Action::Open(settings_path(a)));
        }
        CMD_EXIT => return Some(Action::Exit),
        c if (CMD_LEAD..=CMD_LEAD + 2).contains(&c) => {
            a.settings.lead_min = (c - CMD_LEAD) as u32;
            save_settings(a);
            if a.phase == Phase::Idle {
                reschedule(a);
            }
        }
        CMD_SOUND => {
            a.settings.sound.clear();
            save_settings(a);
        }
        c if c > CMD_SOUND && c <= CMD_SOUND + a.menu_sounds.len() => {
            a.settings.sound = a.menu_sounds[c - CMD_SOUND - 1].clone();
            save_settings(a);
        }
        _ => {}
    }
    None
}

// ───────────────────────── Popup ─────────────────────────

fn sc(a: &App, v: i32) -> i32 {
    v * a.dpi as i32 / 96
}

/// Zeigt das Popup in voller oder kompakter Form unten rechts auf dem Hauptmonitor.
unsafe fn layout_popup(a: &mut App) {
    let mini = a.phase == Phase::Warn && a.acked && !a.force_full && a.gong_at - now_local() > URGENT;
    if a.shown != Some(mini) {
        let (cw, ch) = if mini { (sc(a, 220), sc(a, 40)) } else { (sc(a, 340), sc(a, 198)) };
        let mut wa = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut RECT as _, 0);
        let m = sc(a, 12);
        SetWindowPos(a.popup, HWND_TOPMOST, wa.right - cw - m, wa.bottom - ch - m, cw, ch, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        a.shown = Some(mini);
        a.hover = 0;
    }
    InvalidateRect(a.popup, null(), 0);
}

fn buttons(a: &App) -> Vec<(u8, &'static str, bool)> {
    match a.phase {
        Phase::Warn if !a.acked => vec![
            (B_ACK, "Regler ist oben", true),
            (B_SKIP, if a.test { "Test abbrechen" } else { "Diesmal aussetzen" }, false),
        ],
        Phase::Playing => vec![(B_STOP, "Stoppen", false)],
        Phase::Done => vec![(B_CLOSE, "Schließen", false)],
        _ => vec![],
    }
}

fn button_rects(a: &App) -> Vec<(RECT, u8, &'static str, bool)> {
    let b = buttons(a);
    if b.is_empty() || a.shown != Some(false) {
        return vec![];
    }
    let (pad, gap, top, bottom) = (sc(a, 16), sc(a, 8), sc(a, 150), sc(a, 182));
    let n = b.len() as i32;
    let bw = (sc(a, 340) - 2 * pad - gap * (n - 1)) / n;
    b.into_iter()
        .enumerate()
        .map(|(i, (id, label, primary))| {
            let x = pad + i as i32 * (bw + gap);
            (RECT { left: x, top, right: x + bw, bottom }, id, label, primary)
        })
        .collect()
}

fn hit(a: &App, x: i32, y: i32) -> u8 {
    button_rects(a)
        .into_iter()
        .find(|(r, ..)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
        .map_or(0, |(_, id, ..)| id)
}

unsafe fn on_click(a: &mut App, x: i32, y: i32) {
    if a.shown == Some(true) {
        a.force_full = true; // Klick auf die kompakte Anzeige klappt sie wieder auf
        layout_popup(a);
        return;
    }
    match hit(a, x, y) {
        B_ACK => {
            a.acked = true;
            a.force_full = false;
            layout_popup(a);
        }
        B_SKIP => {
            if !a.test {
                a.last_handled = a.gong_at;
                log("Gong ausgesetzt");
            }
            close_popup(a);
        }
        B_STOP => {
            mci("stop dd", null_mut()); // MM_MCINOTIFY folgt → on_play_end
        }
        B_CLOSE => close_popup(a),
        _ => {}
    }
}

fn xy(lp: LPARAM) -> (i32, i32) {
    ((lp & 0xFFFF) as u16 as i16 as i32, ((lp >> 16) & 0xFFFF) as u16 as i16 as i32)
}

unsafe extern "system" fn popup_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE, // nie den Fokus stehlen
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(h, &mut ps);
            with(|a| paint(a, hdc, h));
            EndPaint(h, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            with(|a| {
                let id = hit(a, x, y);
                if id != a.hover {
                    a.hover = id;
                    InvalidateRect(h, null(), 0);
                }
            });
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            0
        }
        WM_MOUSELEAVE => {
            with(|a| {
                if a.hover != 0 {
                    a.hover = 0;
                    InvalidateRect(h, null(), 0);
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            with(|a| on_click(a, x, y));
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

unsafe fn make_fonts(dpi: u32) -> Fonts {
    let text = pick_face(&["Segoe UI Variable Text", "Segoe UI"]);
    let display = pick_face(&["Segoe UI Variable Display", "Segoe UI"]);
    let f = |px: i32, weight: i32, face: &str| {
        CreateFontW(-(px * dpi as i32 / 96), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, w(face).as_ptr())
    };
    Fonts { small: f(12, 400, &text), body: f(14, 400, &text), big: f(40, 400, &display) }
}

/// Erste installierte Schrift aus der Liste (Segoe UI Variable gibt es erst ab Windows 11).
unsafe fn pick_face(candidates: &[&str]) -> String {
    let dc = GetDC(null_mut());
    let mut found = None;
    for name in candidates {
        let f = CreateFontW(-12, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, 0, 0, 0, 0, w(name).as_ptr());
        let old = SelectObject(dc, f);
        let mut buf = [0u16; 64];
        let n = GetTextFaceW(dc, 64, buf.as_mut_ptr()).clamp(1, 64) as usize - 1;
        SelectObject(dc, old);
        DeleteObject(f);
        if String::from_utf16_lossy(&buf[..n]).eq_ignore_ascii_case(name) {
            found = Some(name.to_string());
            break;
        }
    }
    ReleaseDC(null_mut(), dc);
    found.unwrap_or_else(|| "Segoe UI".into())
}

unsafe fn text(dc: HDC, s: &str, r: RECT, font: HFONT, color: u32, flags: u32) {
    SelectObject(dc, font);
    SetTextColor(dc, color);
    let ws: Vec<u16> = s.encode_utf16().collect();
    let mut rr = r;
    DrawTextW(dc, ws.as_ptr(), ws.len() as i32, &mut rr, flags | DT_NOPREFIX);
}

unsafe fn fill(dc: HDC, r: RECT, color: u32) {
    let b = CreateSolidBrush(color);
    FillRect(dc, &r, b);
    DeleteObject(b);
}

fn argb(c: u32) -> u32 {
    0xFF00_0000 | (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF)
}

/// Gefülltes, kantengeglättetes Rechteck mit runden Ecken (`radius` = Eckenradius)
/// oder Kreis. Ohne GDI+ fällt es auf ungeglättetes GDI zurück.
unsafe fn shape(dc: HDC, r: RECT, color: u32, radius: i32, round: bool) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
    if GDIP_OK.load(Ordering::Relaxed) {
        let mut g: GpHandle = null_mut();
        if GdipCreateFromHDC(dc, &mut g) == 0 {
            GdipSetSmoothingMode(g, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(g, PIXEL_OFFSET_HALF);
            let mut b: GpHandle = null_mut();
            GdipCreateSolidFill(argb(color), &mut b);
            if round {
                let d = (radius * 2).min(w).min(h).max(1);
                let mut p: GpHandle = null_mut();
                GdipCreatePath(0, &mut p);
                GdipAddPathArcI(p, r.left, r.top, d, d, 180.0, 90.0);
                GdipAddPathArcI(p, r.right - d, r.top, d, d, 270.0, 90.0);
                GdipAddPathArcI(p, r.right - d, r.bottom - d, d, d, 0.0, 90.0);
                GdipAddPathArcI(p, r.left, r.bottom - d, d, d, 90.0, 90.0);
                GdipClosePathFigure(p);
                GdipFillPath(g, b, p);
                GdipDeletePath(p);
            } else {
                GdipFillEllipseI(g, b, r.left, r.top, w, h);
            }
            GdipDeleteBrush(b);
            GdipDeleteGraphics(g);
            return;
        }
    }
    let b = CreateSolidBrush(color);
    let ob = SelectObject(dc, b);
    let op = SelectObject(dc, GetStockObject(NULL_PEN));
    if round {
        RoundRect(dc, r.left, r.top, r.right + 1, r.bottom + 1, radius * 2, radius * 2);
    } else {
        Ellipse(dc, r.left, r.top, r.right + 1, r.bottom + 1);
    }
    SelectObject(dc, ob);
    SelectObject(dc, op);
    DeleteObject(b);
}

unsafe fn paint(a: &App, hdc: HDC, h: HWND) {
    let mut rc = RECT::default();
    GetClientRect(h, &mut rc);
    let (wd, ht) = (rc.right, rc.bottom);
    if wd <= 0 || ht <= 0 {
        return;
    }
    // Doppelpuffer gegen Flackern beim sekündlichen Neuzeichnen
    let dc = CreateCompatibleDC(hdc);
    let bmp = CreateCompatibleBitmap(hdc, wd, ht);
    let old = SelectObject(dc, bmp);
    SetBkMode(dc, TRANSPARENT);
    let c = palette(a.dark);
    fill(dc, rc, c.bg);
    let border = CreateSolidBrush(c.border);
    FrameRect(dc, &rc, border);
    DeleteObject(border);

    let rem = (a.gong_at - now_local()).max(0);
    if a.shown == Some(true) {
        let (r, cx, cy) = (sc(a, 5), sc(a, 18), ht / 2);
        shape(dc, RECT { left: cx - r, top: cy - r, right: cx + r, bottom: cy + r }, c.success, 0, false);
        let label = format!("Bereit · Gong in {}", fmt_countdown(rem));
        text(dc, &label, RECT { left: sc(a, 32), top: 0, right: wd - sc(a, 10), bottom: ht }, a.fonts.body, c.text, DT_SINGLELINE | DT_VCENTER);
    } else {
        let pad = sc(a, 16);
        let urgent = a.phase == Phase::Warn && !a.acked && rem <= URGENT;
        let header = if a.test { "dingDong · Testlauf ohne Gong".to_string() } else { format!("dingDong · Gong um {}", fmt_hm(a.gong_at)) };
        let row = |top: i32, bottom: i32| RECT { left: pad, top: sc(a, top), right: wd - pad, bottom: sc(a, bottom) };
        let ico = sc(a, 16);
        DrawIconEx(dc, pad, sc(a, 14), a.icon, ico, ico, 0, null_mut(), DI_NORMAL);
        let hr = RECT { left: pad + ico + sc(a, 8), top: sc(a, 12), right: wd - pad, bottom: sc(a, 32) };
        text(dc, &header, hr, a.fonts.small, c.text2, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);

        let (big, big_color) = match a.phase {
            Phase::Warn => (fmt_countdown(rem), if urgent { c.warn } else { c.text }),
            Phase::Playing => ("Gong läuft".into(), c.text),
            Phase::Done => (a.done_title.clone(), if a.done_err { c.warn } else { c.text }),
            Phase::Idle => (String::new(), c.text),
        };
        text(dc, &big, row(34, 88), a.fonts.big, big_color, DT_SINGLELINE | DT_END_ELLIPSIS);

        let (msg, msg_color) = match a.phase {
            Phase::Warn if a.acked => ("Regler ist oben. Gleich geht es los.".to_string(), c.text2),
            Phase::Warn if urgent => ("Noch nicht bestätigt: bitte den PC-Regler am Verstärker hochdrehen!".into(), c.warn),
            Phase::Warn => ("Bitte jetzt den PC-Regler am Verstärker hochdrehen.".into(), c.text),
            Phase::Playing => ("Danach kann der PC-Regler wieder runter.".into(), c.text2),
            Phase::Done => (a.done_msg.clone(), c.text2),
            Phase::Idle => (String::new(), c.text2),
        };
        text(dc, &msg, row(90, 130), a.fonts.body, msg_color, DT_WORDBREAK | DT_END_ELLIPSIS);

        if a.phase == Phase::Warn {
            let total = if a.test { TEST_LEAD } else { a.settings.lead_min.max(1) as i64 * 60 * TPS };
            let bar = RECT { left: pad, top: sc(a, 136), right: wd - pad, bottom: sc(a, 136) + sc(a, 4).max(3) };
            shape(dc, bar, c.track, sc(a, 2), true);
            let fw = ((bar.right - bar.left) as f64 * (rem as f64 / total as f64).clamp(0.0, 1.0)) as i32;
            if fw > 0 {
                shape(dc, RECT { right: bar.left + fw, ..bar }, if urgent { c.warn } else { c.accent }, sc(a, 2), true);
            }
        }

        for (r, id, label, primary) in button_rects(a) {
            let hov = a.hover == id;
            let (bg, fg, font) = if primary {
                (if hov { c.accent_hover } else { c.accent }, c.on_accent, a.fonts.body)
            } else {
                (if hov { c.btn_hover } else { c.btn }, c.text, a.fonts.body)
            };
            shape(dc, r, bg, sc(a, 4), true);
            text(dc, label, r, font, fg, DT_SINGLELINE | DT_CENTER | DT_VCENTER);
        }
    }

    BitBlt(hdc, 0, 0, wd, ht, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
}
