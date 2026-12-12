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
// Tray-Icons: [dunkle Taskleiste, helle Taskleiste] × [normal, klingelnd]
const TRAY_ICONS: [&[u8]; 4] = [
    include_bytes!("../assets/tray-dark.ico"),
    include_bytes!("../assets/tray-light.ico"),
    include_bytes!("../assets/tray-ring-dark.ico"),
    include_bytes!("../assets/tray-ring-light.ico"),
];

const WM_TRAY: u32 = WM_APP + 1;
const WM_FETCHED: u32 = WM_APP + 2;
const WM_NTP: u32 = WM_APP + 3;

const T_SCHED: usize = 1; // nächste Neuberechnung / Beginn der Vorwarnung
const T_TICK: usize = 2; // Countdown-Anzeige (nur während der Vorwarnung)
const T_GONG: usize = 3; // exakter Gong-Zeitpunkt
const T_CLOSE: usize = 4; // Popup nach dem Gong schließen
const T_REFRESH: usize = 5; // Zeiten vom Server holen
const T_NTP: usize = 6; // Uhrzeit prüfen
const T_ANIM: usize = 7; // Animation des Hinweisfensters (nur sichtbar)
const T_FLY: usize = 8; // Flyout-Anzeige auffrischen (nur sichtbar)

const B_ACK: u8 = 1;
const B_SKIP: u8 = 2;
const B_STOP: u8 = 3;
const B_CLOSE: u8 = 4;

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
    title: HFONT,
    count: HFONT,
    big: HFONT,
    icon: HFONT,
    icon_s: HFONT,
    icon_l: HFONT,
}

#[derive(Clone, Copy)]
enum Fnt {
    Small,
    Body,
    Title,
    Count,
    Big,
    Icon,
    IconS,
    IconL,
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
    card: u32,
    danger: u32,
    danger_bg: u32,
    danger_hover: u32,
    on_danger: u32,
}

struct App {
    hwnd: HWND,
    popup: HWND,
    fly: HWND,
    icons: [HICON; 4],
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
    shown: Option<(i32, i32)>, // Größe des Hinweisfensters in DIP, None = versteckt
    hover: u8,
    anim: bool,
    skipped: Option<i64>,
    skip_prev: i64,
    fly_visible: bool,
    fly_hidden_at: u64,
    fly_view: View,
    fly_hover: u16,
    sound_open: bool,
    confirm_exit: bool,
    autostart: bool,
    dpi: u32,
    dark: bool,
    taskbar_dark: bool,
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
            border: rgb(58, 58, 58),
            text: rgb(255, 255, 255),
            text2: rgb(200, 200, 200),
            accent: rgb(96, 205, 255),
            accent_hover: rgb(130, 215, 255),
            on_accent: rgb(0, 0, 0),
            warn: rgb(252, 225, 0),
            success: rgb(108, 203, 95),
            track: rgb(70, 70, 70),
            btn: rgb(45, 45, 45),
            btn_hover: rgb(58, 58, 58),
            card: rgb(43, 43, 43),
            danger: rgb(255, 153, 164),
            danger_bg: rgb(196, 43, 28),
            danger_hover: rgb(214, 62, 46),
            on_danger: rgb(255, 255, 255),
        }
    } else {
        Pal {
            bg: rgb(243, 243, 243),
            border: rgb(214, 214, 214),
            text: rgb(26, 26, 26),
            text2: rgb(96, 96, 96),
            accent: rgb(0, 95, 184),
            accent_hover: rgb(0, 84, 160),
            on_accent: rgb(255, 255, 255),
            warn: rgb(157, 93, 0),
            success: rgb(15, 123, 15),
            track: rgb(220, 220, 220),
            btn: rgb(251, 251, 251),
            btn_hover: rgb(236, 236, 236),
            card: rgb(255, 255, 255),
            danger: rgb(196, 43, 28),
            danger_bg: rgb(196, 43, 28),
            danger_hover: rgb(176, 36, 22),
            on_danger: rgb(255, 255, 255),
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
        let fly_cls = w("dingDongFlyout");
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
        wc.lpfnWndProc = Some(fly_proc);
        wc.lpszClassName = fly_cls.as_ptr();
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
        let fly = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            fly_cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0, 0, 10, 10,
            null_mut(), null_mut(), hinst, null(),
        );
        let corner = DWMWCP_ROUND;
        for h in [popup, fly] {
            DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const u32 as _, 4);
        }

        let dark = system_dark();
        apply_theme(&[popup, fly], dark);
        let dpi = GetDpiForSystem().max(96);
        let icon_px = GetSystemMetrics(SM_CXSMICON).max(16);
        let icons = TRAY_ICONS.map(|ico| load_icon(ico, icon_px));

        let settings_path = data_dir.join("settings.ini");
        let first_run = !settings_path.exists();
        if first_run {
            let _ = std::fs::write(&settings_path, serialize_settings(&Settings::default()));
        }
        let settings = std::fs::read_to_string(&settings_path).map(|s| parse_settings(&s)).unwrap_or_default();
        let settings_mtime = std::fs::metadata(&settings_path).and_then(|m| m.modified()).ok();
        let slots = std::fs::read_to_string(data_dir.join("zeiten.json")).map(|s| parse_times(&s)).unwrap_or_default();

        let app = App {
            hwnd,
            popup,
            fly,
            icons,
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
            anim: false,
            skipped: None,
            skip_prev: 0,
            fly_visible: false,
            fly_hidden_at: 0,
            fly_view: View::Main,
            fly_hover: 0,
            sound_open: false,
            confirm_exit: false,
            autostart: false,
            dpi,
            dark,
            taskbar_dark: taskbar_dark(),
            fonts: make_fonts(dpi),
            menu_sounds: Vec::new(),
        };
        APP.with(|c| *c.borrow_mut() = Some(app));

        if first_run {
            set_autostart(true); // beim ersten Start automatisch, abschaltbar in der Einrichtung
            log("Erster Start: Autostart eingerichtet");
        }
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
                with(|a| {
                    if a.fly_visible {
                        hide_flyout(a);
                    } else if GetTickCount64().saturating_sub(a.fly_hidden_at) > 400 {
                        // (Kurz nach dem Schließen durch genau diesen Klick nicht gleich wieder öffnen)
                        show_flyout(a);
                    }
                });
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
                    a.taskbar_dark = taskbar_dark();
                    apply_theme(&[a.popup, a.fly], a.dark);
                    tray(a, NIM_MODIFY);
                    InvalidateRect(a.popup, null(), 0);
                    InvalidateRect(a.fly, null(), 0);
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
        T_ANIM => {
            InvalidateRect(a.popup, null(), 0);
        }
        T_FLY => {
            InvalidateRect(a.fly, null(), 0);
        }
        _ => {}
    }
}

// ───────────────────────── Ablaufsteuerung ─────────────────────────

/// Berechnet den nächsten Termin und stellt den Wecker – höchstens eine Stunde
/// im Voraus, damit Standby, Zeitumstellung oder Uhrkorrekturen nie stören.
unsafe fn reschedule(a: &mut App) {
    KillTimer(a.hwnd, T_SCHED);
    let now = now_local();
    if a.skipped.is_some_and(|s| now > s) {
        a.skipped = None;
    }
    a.next_gong = next_occurrence(&a.slots, now, a.last_handled);
    tray(a, NIM_MODIFY);
    if a.fly_visible {
        InvalidateRect(a.fly, null(), 0);
    }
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
    log(if test { "Probelauf gestartet" } else { "Vorwarnung angezeigt" });
    tray(a, NIM_MODIFY);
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
        finish(a, "Probelauf beendet", "Jetzt wäre der Gong gekommen.", false);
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
            tray(a, NIM_MODIFY);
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
        close_popup(a); // nach dem Gong sofort weg – die Zusammenkunft beginnt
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
    SetTimer(a.hwnd, T_CLOSE, if err { 60_000 } else { 5_000 }, null());
}

unsafe fn close_popup(a: &mut App) {
    for t in [T_CLOSE, T_TICK, T_GONG, T_ANIM] {
        KillTimer(a.hwnd, t);
    }
    ShowWindow(a.popup, SW_HIDE);
    a.shown = None;
    a.anim = false;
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

unsafe fn taskbar_dark() -> bool {
    let (mut v, mut len) = (1u32, 4u32);
    let key = w("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    RegGetValueW(hkcu(), key.as_ptr(), w("SystemUsesLightTheme").as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut u32 as _, &mut len) == 0
        && v == 0
}

/// Rahmenfarbe der eigenen Fenster (Windows 11, wird unter Windows 10 ignoriert).
unsafe fn apply_theme(windows: &[HWND], dark: bool) {
    let border = palette(dark).border;
    for &h in windows {
        DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &border as *const u32 as _, 4);
    }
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

// ───────────────────────── Tray ─────────────────────────

unsafe fn tray(a: &App, msg: u32) {
    let mut d: NOTIFYICONDATAW = zeroed();
    d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = a.hwnd;
    d.uID = 1;
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    let ringing = matches!(a.phase, Phase::Warn | Phase::Playing);
    d.hIcon = a.icons[ringing as usize * 2 + (!a.taskbar_dark) as usize];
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

unsafe fn load_icon(ico: &[u8], px: i32) -> HICON {
    ico_pick(ico, px as u32)
        .map(|b| CreateIconFromResourceEx(b.as_ptr(), b.len() as u32, 1, 0x0003_0000, px, px, 0))
        .filter(|h| !h.is_null())
        .unwrap_or_else(|| LoadIconW(null_mut(), IDI_APPLICATION))
}

// ───────────────────────── Aussetzen ─────────────────────────

/// "Nächsten aussetzen" bzw. zurücknehmen. Läuft gerade eine Vorwarnung, betrifft es diesen Gong.
unsafe fn toggle_skip(a: &mut App) {
    if a.skipped.is_some() {
        a.last_handled = a.skip_prev;
        a.skipped = None;
        log("Aussetzen zurückgenommen");
        reschedule(a);
        return;
    }
    let target = if a.phase == Phase::Warn && !a.test { Some(a.gong_at) } else { a.next_gong };
    let Some(t) = target else { return };
    a.skip_prev = a.last_handled;
    a.last_handled = t;
    a.skipped = Some(t);
    log(&format!("Gong {} ausgesetzt", fmt_day_hm(t)));
    if a.phase == Phase::Warn && !a.test {
        close_popup(a);
    } else {
        reschedule(a);
    }
}

// ───────────────────────── Zeichnen ─────────────────────────

/// Zeichenfläche in geräteunabhängigen Pixeln (96 dpi), skaliert auf die echte Auflösung.
/// Formen laufen über GDI+ (kantengeglättet), Text über GDI (ClearType).
struct Cv<'a> {
    dc: HDC,
    k: f32,
    fonts: &'a Fonts,
}

impl Cv<'_> {
    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.k).round() as i32
    }
    fn r(&self, r: RECT) -> RECT {
        RECT { left: self.s(r.left), top: self.s(r.top), right: self.s(r.right), bottom: self.s(r.bottom) }
    }
    unsafe fn gfx(&self, f: impl FnOnce(GpHandle)) {
        if !GDIP_OK.load(Ordering::Relaxed) {
            return;
        }
        let mut g: GpHandle = null_mut();
        if GdipCreateFromHDC(self.dc, &mut g) == 0 {
            GdipSetSmoothingMode(g, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(g, PIXEL_OFFSET_HALF);
            f(g);
            GdipDeleteGraphics(g);
        }
    }
    /// Gefülltes Rechteck mit runden Ecken (Radius in DIP).
    unsafe fn rect(&self, r: RECT, color: u32, radius: i32) {
        let r = self.r(r);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || h <= 0 {
            return;
        }
        if radius == 0 || !GDIP_OK.load(Ordering::Relaxed) {
            let b = CreateSolidBrush(color);
            FillRect(self.dc, &r, b);
            DeleteObject(b);
            return;
        }
        let d = (self.s(radius) * 2).min(w).min(h).max(1);
        self.gfx(|g| {
            let mut b: GpHandle = null_mut();
            GdipCreateSolidFill(argb(color, 255), &mut b);
            let mut p: GpHandle = null_mut();
            GdipCreatePath(0, &mut p);
            GdipAddPathArcI(p, r.left, r.top, d, d, 180.0, 90.0);
            GdipAddPathArcI(p, r.right - d, r.top, d, d, 270.0, 90.0);
            GdipAddPathArcI(p, r.right - d, r.bottom - d, d, d, 0.0, 90.0);
            GdipAddPathArcI(p, r.left, r.bottom - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(p);
            GdipFillPath(g, b, p);
            GdipDeletePath(p);
            GdipDeleteBrush(b);
        });
    }
    unsafe fn circle(&self, cx: f32, cy: f32, rad: f32, color: u32) {
        let k = self.k;
        self.gfx(|g| {
            let mut b: GpHandle = null_mut();
            GdipCreateSolidFill(argb(color, 255), &mut b);
            let d = (rad * 2.0 * k).round() as i32;
            GdipFillEllipseI(g, b, ((cx - rad) * k).round() as i32, ((cy - rad) * k).round() as i32, d, d);
            GdipDeleteBrush(b);
        });
    }
    /// Kreisbogen (Winkel im Uhrzeigersinn ab 3 Uhr), 360° = ganzer Ring.
    #[allow(clippy::too_many_arguments)]
    unsafe fn arc(&self, cx: f32, cy: f32, rad: f32, width: f32, color: u32, alpha: u8, start: f32, sweep: f32) {
        if sweep.abs() < 0.5 {
            return;
        }
        let k = self.k;
        self.gfx(|g| {
            let mut pen: GpHandle = null_mut();
            GdipCreatePen1(argb(color, alpha), width * k, UNIT_PIXEL, &mut pen);
            GdipSetPenStartCap(pen, LINE_CAP_ROUND);
            GdipSetPenEndCap(pen, LINE_CAP_ROUND);
            let (x, y, d) = ((cx - rad) * k, (cy - rad) * k, rad * 2.0 * k);
            if sweep >= 359.5 {
                GdipDrawEllipse(g, pen, x, y, d, d);
            } else {
                GdipDrawArc(g, pen, x, y, d, d, start, sweep);
            }
            GdipDeletePen(pen);
        });
    }
    unsafe fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: u32) {
        let k = self.k;
        self.gfx(|g| {
            let mut pen: GpHandle = null_mut();
            GdipCreatePen1(argb(color, 255), width * k, UNIT_PIXEL, &mut pen);
            GdipSetPenStartCap(pen, LINE_CAP_ROUND);
            GdipSetPenEndCap(pen, LINE_CAP_ROUND);
            GdipDrawLine(g, pen, x1 * k, y1 * k, x2 * k, y2 * k);
            GdipDeletePen(pen);
        });
    }
    unsafe fn text(&self, r: RECT, s: &str, font: Fnt, color: u32, flags: u32) {
        SelectObject(self.dc, self.fonts.get(font));
        SetTextColor(self.dc, color);
        let ws: Vec<u16> = s.encode_utf16().collect();
        let mut rr = self.r(r);
        DrawTextW(self.dc, ws.as_ptr(), ws.len() as i32, &mut rr, flags | DT_NOPREFIX);
    }
}

fn argb(c: u32, alpha: u8) -> u32 {
    (alpha as u32) << 24 | (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF)
}

fn rc(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT { left: l, top: t, right: r, bottom: b }
}

const CENTER: u32 = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
const LEFT: u32 = DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;

// Symbole aus "Segoe Fluent Icons" (Windows 11) bzw. "Segoe MDL2 Assets" (Windows 10)
const G_BELL: &str = "\u{EA8F}";
const G_PLAY: &str = "\u{E768}";
const G_STOP: &str = "\u{E71A}";
const G_SKIP: &str = "\u{E893}";
const G_UNDO: &str = "\u{E7A7}";
const G_GEAR: &str = "\u{E713}";
const G_BACK: &str = "\u{E72B}";
const G_POWER: &str = "\u{E7E8}";
const G_CHECK: &str = "\u{E73E}";
const G_WARN: &str = "\u{E7BA}";
const G_DOWN: &str = "\u{E70D}";
const G_UP: &str = "\u{E70E}";
const G_VOLUME: &str = "\u{E767}";
const G_EYE: &str = "\u{E7B3}";
const G_REFRESH: &str = "\u{E72C}";
const G_FILE: &str = "\u{E8A5}";
const G_FOLDER: &str = "\u{E838}";
const G_LOG: &str = "\u{E9F9}";

unsafe fn make_fonts(dpi: u32) -> Fonts {
    let text = pick_face(&["Segoe UI Variable Text", "Segoe UI"]);
    let display = pick_face(&["Segoe UI Variable Display", "Segoe UI"]);
    let icons = pick_face(&["Segoe Fluent Icons", "Segoe MDL2 Assets"]);
    let f = |px: i32, weight: i32, face: &str| {
        CreateFontW(-(px * dpi as i32 / 96), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, w(face).as_ptr())
    };
    Fonts {
        small: f(12, 400, &text),
        body: f(14, 400, &text),
        title: f(16, 600, &text),
        count: f(22, 400, &display),
        big: f(28, 400, &display),
        icon: f(16, 400, &icons),
        icon_s: f(12, 400, &icons),
        icon_l: f(26, 400, &icons),
    }
}

impl Fonts {
    fn get(&self, f: Fnt) -> HFONT {
        match f {
            Fnt::Small => self.small,
            Fnt::Body => self.body,
            Fnt::Title => self.title,
            Fnt::Count => self.count,
            Fnt::Big => self.big,
            Fnt::Icon => self.icon,
            Fnt::IconS => self.icon_s,
            Fnt::IconL => self.icon_l,
        }
    }
}

/// Erste installierte Schrift aus der Liste.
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
    found.unwrap_or_else(|| candidates.last().copied().unwrap_or("Segoe UI").into())
}

/// Doppelt gepuffertes Zeichnen eines Fensters.
unsafe fn buffered(h: HWND, hdc: HDC, draw: impl FnOnce(HDC, i32, i32)) {
    let mut cr = RECT::default();
    GetClientRect(h, &mut cr);
    if cr.right <= 0 || cr.bottom <= 0 {
        return;
    }
    let dc = CreateCompatibleDC(hdc);
    let bmp = CreateCompatibleBitmap(hdc, cr.right, cr.bottom);
    let old = SelectObject(dc, bmp);
    SetBkMode(dc, TRANSPARENT);
    draw(dc, cr.right, cr.bottom);
    BitBlt(hdc, 0, 0, cr.right, cr.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
}

unsafe fn frame(dc: HDC, w: i32, h: i32, bg: u32, border: u32) {
    let all = rc(0, 0, w, h);
    let b = CreateSolidBrush(bg);
    FillRect(dc, &all, b);
    DeleteObject(b);
    let b = CreateSolidBrush(border);
    FrameRect(dc, &all, b);
    DeleteObject(b);
}

fn xy(lp: LPARAM) -> (i32, i32) {
    ((lp & 0xFFFF) as u16 as i16 as i32, ((lp >> 16) & 0xFFFF) as u16 as i16 as i32)
}

fn inside(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn k(a: &App) -> f32 {
    a.dpi as f32 / 96.0
}

/// Bildschirmrechteck unten rechts im Arbeitsbereich des Hauptmonitors.
unsafe fn place(hwnd: HWND, a: &App, w_dip: i32, h_dip: i32, show: bool) {
    let (w, h) = ((w_dip as f32 * k(a)) as i32, (h_dip as f32 * k(a)) as i32);
    let mut wa = RECT::default();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut RECT as _, 0);
    let m = (12.0 * k(a)) as i32;
    let flags = if show { SWP_NOACTIVATE | SWP_SHOWWINDOW } else { SWP_NOACTIVATE };
    SetWindowPos(hwnd, HWND_TOPMOST, wa.right - w - m, wa.bottom - h - m, w, h, flags);
}

// ───────────────────────── Hinweisfenster ─────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum PMode {
    Mini,
    Warn,
    Urgent,
    Ready,
    Playing,
    Done,
}

fn popup_mode(a: &App) -> PMode {
    match a.phase {
        Phase::Warn => {
            let rem = a.gong_at - now_local();
            if a.acked {
                if rem > URGENT && !a.force_full { PMode::Mini } else { PMode::Ready }
            } else if rem <= URGENT {
                PMode::Urgent
            } else {
                PMode::Warn
            }
        }
        Phase::Playing => PMode::Playing,
        Phase::Done | Phase::Idle => PMode::Done,
    }
}

fn popup_buttons(a: &App, m: PMode) -> Vec<(u8, &'static str, bool)> {
    match m {
        PMode::Warn | PMode::Urgent => {
            vec![(B_ACK, "Regler ist oben", true), (B_SKIP, if a.test { "Abbrechen" } else { "Aussetzen" }, false)]
        }
        PMode::Playing => vec![(B_STOP, "Stoppen", false)],
        PMode::Done if a.done_err => vec![(B_CLOSE, "Schließen", false)],
        _ => vec![],
    }
}

fn popup_size(a: &App, m: PMode) -> (i32, i32) {
    match m {
        PMode::Mini => (240, 44),
        _ if popup_buttons(a, m).is_empty() => (360, 120),
        _ => (360, 164),
    }
}

/// Button-Rechtecke in DIP.
fn popup_button_rects(a: &App, m: PMode) -> Vec<(RECT, u8, &'static str, bool)> {
    let b = popup_buttons(a, m);
    let n = b.len() as i32;
    if n == 0 {
        return vec![];
    }
    let bw = (360 - 32 - 8 * (n - 1)) / n;
    b.into_iter()
        .enumerate()
        .map(|(i, (id, l, p))| {
            let x = 16 + i as i32 * (bw + 8);
            (rc(x, 116, x + bw, 148), id, l, p)
        })
        .collect()
}

/// Größe, Position und Animation an den aktuellen Zustand anpassen.
unsafe fn layout_popup(a: &mut App) {
    let m = popup_mode(a);
    let size = popup_size(a, m);
    if a.shown != Some(size) {
        place(a.popup, a, size.0, size.1, true);
        a.shown = Some(size);
        a.hover = 0;
    }
    let anim = matches!(m, PMode::Warn | PMode::Urgent | PMode::Playing);
    if anim != a.anim {
        if anim {
            SetTimer(a.hwnd, T_ANIM, 33, null());
        } else {
            KillTimer(a.hwnd, T_ANIM);
        }
        a.anim = anim;
    }
    InvalidateRect(a.popup, null(), 0);
}

fn popup_hit(a: &App, x: i32, y: i32) -> u8 {
    let m = popup_mode(a);
    let kk = k(a);
    popup_button_rects(a, m)
        .into_iter()
        .find(|(r, ..)| inside(&rc((r.left as f32 * kk) as i32, (r.top as f32 * kk) as i32, (r.right as f32 * kk) as i32, (r.bottom as f32 * kk) as i32), x, y))
        .map_or(0, |(_, id, ..)| id)
}

unsafe fn popup_click(a: &mut App, x: i32, y: i32) {
    if popup_mode(a) == PMode::Mini {
        a.force_full = true; // Klick auf die kompakte Anzeige klappt sie auf
        layout_popup(a);
        return;
    }
    match popup_hit(a, x, y) {
        B_ACK => {
            a.acked = true;
            a.force_full = false;
            layout_popup(a);
        }
        B_SKIP if a.test => close_popup(a),
        B_SKIP => toggle_skip(a),
        B_STOP => {
            mci("stop dd", null_mut()); // MM_MCINOTIFY folgt → on_play_end
        }
        B_CLOSE => close_popup(a),
        _ => {}
    }
}

unsafe extern "system" fn popup_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE, // nie den Fokus stehlen
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(h, &mut ps);
            with(|a| buffered(h, hdc, |dc, w, hh| paint_popup(a, dc, w, hh)));
            EndPaint(h, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            with(|a| {
                let id = popup_hit(a, x, y);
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
                a.hover = 0;
                InvalidateRect(h, null(), 0);
            });
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            with(|a| popup_click(a, x, y));
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

unsafe fn paint_popup(a: &App, dc: HDC, w: i32, h: i32) {
    let c = palette(a.dark);
    frame(dc, w, h, c.bg, c.border);
    let cv = Cv { dc, k: k(a), fonts: &a.fonts };
    let m = popup_mode(a);
    let rem = (a.gong_at - now_local()).max(0);
    let total = if a.test { TEST_LEAD } else { a.settings.lead_min.max(1) as i64 * 60 * TPS };
    let frac = (rem as f64 / total as f64).clamp(0.0, 1.0) as f32;
    let ms = GetTickCount64();
    let wd = (w as f32 / cv.k).round() as i32; // Breite in DIP

    if m == PMode::Mini {
        cv.arc(22.0, 22.0, 12.0, 3.0, c.track, 255, 0.0, 360.0);
        cv.arc(22.0, 22.0, 12.0, 3.0, c.success, 255, -90.0, 360.0 * frac);
        cv.text(rc(10, 10, 34, 34), G_CHECK, Fnt::IconS, c.success, CENTER);
        cv.text(rc(44, 0, wd - 12, 44), &format!("Bereit · Gong in {}", fmt_countdown(rem)), Fnt::Body, c.text, LEFT);
        return;
    }

    // Ring
    let ring = match m {
        PMode::Urgent => c.warn,
        PMode::Ready => c.success,
        PMode::Done if a.done_err => c.warn,
        PMode::Done => c.success,
        _ => c.accent,
    };
    cv.arc(60.0, 60.0, 38.0, 6.0, c.track, 255, 0.0, 360.0);
    let sweep = if matches!(m, PMode::Playing | PMode::Done) { 360.0 } else { 360.0 * frac };
    cv.arc(60.0, 60.0, 38.0, 6.0, ring, 255, -90.0, sweep);
    if m == PMode::Playing {
        for i in 0..2u64 {
            let p = ((ms + i * 700) % 1400) as f32 / 1400.0;
            cv.arc(60.0, 60.0, 26.0 * (0.6 + 0.9 * p), 2.0, c.accent, ((1.0 - p) * 230.0) as u8, 0.0, 360.0);
        }
    }
    let center = rc(16, 16, 104, 104);
    match m {
        PMode::Playing => cv.text(center, G_VOLUME, Fnt::IconL, c.accent, CENTER),
        PMode::Done => cv.text(center, if a.done_err { G_WARN } else { G_CHECK }, Fnt::IconL, ring, CENTER),
        _ => cv.text(center, &fmt_countdown(rem), Fnt::Count, if m == PMode::Urgent { c.warn } else { c.text }, CENTER),
    }

    // Text
    let knob = matches!(m, PMode::Warn | PMode::Urgent);
    let right = if knob { 292 } else { wd - 16 };
    let (title, sub, sub_col) = match m {
        PMode::Warn if a.test => ("Probelauf: gleich käme der Gong".to_string(), "Zeit, den PC-Regler am Verstärker aufzudrehen.".to_string(), c.text2),
        PMode::Warn => ("Gleich kommt der Gong".into(), "Zeit, den PC-Regler am Verstärker aufzudrehen.".into(), c.text2),
        PMode::Urgent => ("Schon aufgedreht?".into(), "Gleich kommt der Gong. Denk bitte an den PC-Regler.".into(), c.warn),
        PMode::Ready => ("Regler ist oben".into(), if a.test { "Probelauf läuft, es kommt kein Gong.".into() } else { "Gleich geht es los.".into() }, c.text2),
        PMode::Playing => ("Gong läuft".into(), sound_name(a), c.text2),
        PMode::Done | PMode::Mini => (a.done_title.clone(), a.done_msg.clone(), c.text2),
    };
    cv.text(rc(120, 24, right, 48), &title, Fnt::Title, c.text, LEFT);
    cv.text(rc(120, 52, right, 100), &sub, Fnt::Body, sub_col, DT_WORDBREAK | DT_END_ELLIPSIS);

    // Drehregler: zeigt, was zu tun ist (0 % → 40 %)
    if knob {
        let col = if m == PMode::Urgent { c.warn } else { c.accent };
        let period = if m == PMode::Urgent { 1200 } else { 2400 };
        let angle = knob_angle((ms % period) as f64 / period as f64) as f32;
        let (cx, cy) = (324.0, 44.0);
        cv.arc(cx, cy, 20.0, 3.0, c.track, 255, 135.0, 270.0);
        cv.arc(cx, cy, 20.0, 3.0, col, 255, 135.0, angle + 135.0);
        cv.circle(cx, cy, 14.0, c.btn);
        let th = (angle - 90.0).to_radians();
        cv.line(cx, cy, cx + 10.0 * th.cos(), cy + 10.0 * th.sin(), 3.0, col);
        cv.text(rc(300, 66, 348, 82), "PC", Fnt::Small, c.text2, CENTER);
    }

    for (r, id, label, primary) in popup_button_rects(a, m) {
        let hov = a.hover == id;
        let (bg, fg) = if primary {
            (if hov { c.accent_hover } else { c.accent }, c.on_accent)
        } else {
            (if hov { c.btn_hover } else { c.btn }, c.text)
        };
        cv.rect(r, bg, 4);
        cv.text(r, label, Fnt::Body, fg, CENTER);
    }
}

fn sound_name(a: &App) -> String {
    if !a.settings.sound.is_empty() && a.audio_dir.join(&a.settings.sound).is_file() {
        a.settings.sound.clone()
    } else {
        "Eingebauter Gong".into()
    }
}

// ───────────────────────── Flyout ─────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum View {
    Main,
    Setup,
}

#[derive(Clone, Copy)]
enum Col {
    Text,
    Text2,
    Accent,
    OnAccent,
    Card,
    Btn,
    Border,
    Warn,
    Success,
    Danger,
    DangerBg,
    OnDanger,
}

/// Bauteile des Flyouts in DIP. Dieselbe Liste dient zum Zeichnen und für Klicks.
enum Fx {
    Rect(RECT, Col, i32),
    Text(RECT, String, Fnt, Col, u32),
    /// Klickfläche mit Grundfarbe (None = durchsichtig) und Hover-Hervorhebung
    Hit(RECT, u16, Option<Col>),
    Toggle(RECT, bool),
}

const H_PLAY: u16 = 1;
const H_SKIP: u16 = 2;
const H_GEAR: u16 = 3;
const H_BACK: u16 = 4;
const H_LEAD: u16 = 10; // 10..=12
const H_SOUND: u16 = 20;
const H_AUTOSTART: u16 = 30;
const H_TEST: u16 = 40;
const H_REFRESH: u16 = 41;
const H_INI: u16 = 42;
const H_DIR: u16 = 43;
const H_LOG: u16 = 44;
const H_EXIT: u16 = 50;
const H_EXIT_YES: u16 = 51;
const H_EXIT_NO: u16 = 52;
const H_SOUND_ITEM: u16 = 100; // 100 = eingebaut, 101.. = Dateien

const FW: i32 = 320;
const P: i32 = 12;

fn col(c: &Pal, x: Col) -> u32 {
    match x {
        Col::Text => c.text,
        Col::Text2 => c.text2,
        Col::Accent => c.accent,
        Col::OnAccent => c.on_accent,
        Col::Card => c.card,
        Col::Btn => c.btn,
        Col::Border => c.border,
        Col::Warn => c.warn,
        Col::Success => c.success,
        Col::Danger => c.danger,
        Col::DangerBg => c.danger_bg,
        Col::OnDanger => c.on_danger,
    }
}

fn hover_col(c: &Pal, x: Option<Col>) -> u32 {
    match x {
        Some(Col::Accent) => c.accent_hover,
        Some(Col::DangerBg) => c.danger_hover,
        _ => c.btn_hover,
    }
}

/// Glyphe + Beschriftung in einer Zeile.
fn label(v: &mut Vec<Fx>, r: RECT, glyph: &str, text: &str, color: Col) {
    v.push(Fx::Text(rc(r.left, r.top, r.left + 20, r.bottom), glyph.into(), Fnt::Icon, color, CENTER));
    v.push(Fx::Text(rc(r.left + 26, r.top, r.right, r.bottom), text.into(), Fnt::Body, color, LEFT));
}

fn fly_layout(a: &App) -> (Vec<Fx>, i32) {
    let mut v = Vec::new();
    let now = now_local();
    if a.fly_view == View::Main {
        // Karte "Nächster Gong"
        v.push(Fx::Rect(rc(P, P, FW - P, P + 124), Col::Card, 6));
        v.push(Fx::Text(rc(P + 14, P + 10, P + 30, P + 28), G_BELL.into(), Fnt::IconS, Col::Text2, CENTER));
        v.push(Fx::Text(rc(P + 34, P + 10, FW - P - 14, P + 28), "Nächster Gong".into(), Fnt::Small, Col::Text2, LEFT));
        let (big, sub) = match a.next_gong {
            Some(t) => {
                let lead = match a.settings.lead_min {
                    0 => "ohne Vorwarnung".to_string(),
                    n => format!("{n} Min Vorwarnung"),
                };
                (fmt_day_hm(t), format!("{} · {lead}", fmt_until_long(t - now)))
            }
            None if a.slots.is_empty() => ("Keine Zeiten".into(), "Bitte Internetverbindung prüfen".into()),
            None => ("–".into(), String::new()),
        };
        v.push(Fx::Text(rc(P + 14, P + 28, FW - P - 14, P + 66), big, Fnt::Big, Col::Text, LEFT));
        v.push(Fx::Text(rc(P + 14, P + 66, FW - P - 14, P + 84), sub, Fnt::Small, Col::Text2, LEFT));
        if let Some(s) = a.skipped {
            v.push(Fx::Text(rc(P + 14, P + 92, FW - P - 14, P + 112), format!("{} ausgesetzt", fmt_day_hm(s)), Fnt::Small, Col::Warn, LEFT));
        } else {
            let mut x = P + 14;
            for s in a.slots.iter().take(4) {
                v.push(Fx::Rect(rc(x, P + 92, x + 70, P + 112), Col::Btn, 10));
                v.push(Fx::Text(rc(x, P + 92, x + 70, P + 112), fmt_slot(s), Fnt::Small, Col::Text, CENTER));
                x += 76;
            }
        }
        // Aktionen
        let half = (FW - 2 * P - 8) / 2;
        let b1 = rc(P, 146, P + half, 184);
        let b2 = rc(FW - P - half, 146, FW - P, 184);
        v.push(Fx::Hit(b1, H_PLAY, Some(Col::Btn)));
        if a.playing {
            label(&mut v, rc(b1.left + 10, b1.top, b1.right - 6, b1.bottom), G_STOP, "Stoppen", Col::Text);
        } else {
            label(&mut v, rc(b1.left + 10, b1.top, b1.right - 6, b1.bottom), G_PLAY, "Jetzt abspielen", Col::Text);
        }
        v.push(Fx::Hit(b2, H_SKIP, Some(Col::Btn)));
        if a.skipped.is_some() {
            label(&mut v, rc(b2.left + 10, b2.top, b2.right - 6, b2.bottom), G_UNDO, "Doch läuten", Col::Text);
        } else {
            label(&mut v, rc(b2.left + 10, b2.top, b2.right - 6, b2.bottom), G_SKIP, "Nächsten aussetzen", Col::Text);
        }
        // Status + Zahnrad
        v.push(Fx::Rect(rc(P, 196, FW - P, 197), Col::Border, 0));
        let (g, t, cl) = if a.slots.is_empty() {
            (G_WARN, "Keine Zeiten geladen".to_string(), Col::Danger)
        } else if let Some(f) = a.last_fetch {
            (G_CHECK, format!("Zeiten aktuell ({})", fmt_hm(f)), Col::Success)
        } else {
            (G_WARN, "Offline · gespeicherte Zeiten".to_string(), Col::Warn)
        };
        v.push(Fx::Text(rc(P + 4, 204, P + 20, 236), g.into(), Fnt::IconS, cl, CENTER));
        v.push(Fx::Text(rc(P + 26, 204, FW - P - 40, 236), t, Fnt::Small, Col::Text2, LEFT));
        v.push(Fx::Hit(rc(FW - P - 32, 204, FW - P, 236), H_GEAR, None));
        v.push(Fx::Text(rc(FW - P - 32, 204, FW - P, 236), G_GEAR.into(), Fnt::Icon, Col::Text, CENTER));
        return (v, 248);
    }

    // Einrichtung
    let mut y = P;
    v.push(Fx::Hit(rc(P, y, P + 32, y + 32), H_BACK, None));
    v.push(Fx::Text(rc(P, y, P + 32, y + 32), G_BACK.into(), Fnt::Icon, Col::Text, CENTER));
    v.push(Fx::Text(rc(P + 40, y, FW - P, y + 32), "Einrichtung".into(), Fnt::Title, Col::Text, LEFT));
    y += 44;

    v.push(Fx::Text(rc(P + 4, y, 140, y + 32), "Vorwarnung".into(), Fnt::Body, Col::Text, LEFT));
    for (i, (lead, txt)) in [(1u32, "1 Min"), (2, "2 Min"), (0, "Aus")].into_iter().enumerate() {
        let x = FW - P - 3 * 56 + i as i32 * 56;
        let r = rc(x + 2, y + 2, x + 54, y + 30);
        let sel = a.settings.lead_min == lead;
        v.push(Fx::Hit(r, H_LEAD + lead as u16, Some(if sel { Col::Accent } else { Col::Btn })));
        v.push(Fx::Text(r, txt.into(), Fnt::Body, if sel { Col::OnAccent } else { Col::Text }, CENTER));
    }
    y += 40;

    v.push(Fx::Text(rc(P + 4, y, 120, y + 32), "Sound".into(), Fnt::Body, Col::Text, LEFT));
    let dd = rc(FW - P - 170, y + 2, FW - P, y + 30);
    v.push(Fx::Hit(dd, H_SOUND, Some(Col::Btn)));
    v.push(Fx::Text(rc(dd.left + 10, dd.top, dd.right - 28, dd.bottom), sound_name(a), Fnt::Body, Col::Text, LEFT));
    v.push(Fx::Text(rc(dd.right - 28, dd.top, dd.right - 4, dd.bottom), (if a.sound_open { G_UP } else { G_DOWN }).into(), Fnt::IconS, Col::Text2, CENTER));
    y += 40;
    if a.sound_open {
        let current = if a.menu_sounds.contains(&a.settings.sound) { a.settings.sound.clone() } else { String::new() };
        let items: Vec<(u16, String, bool)> = std::iter::once((H_SOUND_ITEM, "Eingebauter Gong".to_string(), current.is_empty()))
            .chain(a.menu_sounds.iter().enumerate().map(|(i, n)| (H_SOUND_ITEM + 1 + i as u16, n.clone(), *n == current)))
            .take(12)
            .collect();
        let h = items.len() as i32 * 30 + 8;
        v.push(Fx::Rect(rc(P, y - 4, FW - P, y - 4 + h), Col::Card, 6));
        for (i, (id, name, sel)) in items.into_iter().enumerate() {
            let r = rc(P + 4, y + i as i32 * 30, FW - P - 4, y + i as i32 * 30 + 30);
            v.push(Fx::Hit(r, id, None));
            if sel {
                v.push(Fx::Text(rc(r.left + 6, r.top, r.left + 26, r.bottom), G_CHECK.into(), Fnt::IconS, Col::Accent, CENTER));
            }
            v.push(Fx::Text(rc(r.left + 32, r.top, r.right - 8, r.bottom), name, Fnt::Body, Col::Text, LEFT));
        }
        y += h + 4;
    }

    let row = rc(P, y, FW - P, y + 32);
    v.push(Fx::Hit(row, H_AUTOSTART, None));
    v.push(Fx::Text(rc(P + 4, y, FW - P - 60, y + 32), "Mit Windows starten".into(), Fnt::Body, Col::Text, LEFT));
    v.push(Fx::Toggle(rc(FW - P - 48, y + 6, FW - P - 8, y + 26), a.autostart));
    y += 40;

    v.push(Fx::Rect(rc(P, y, FW - P, y + 1), Col::Border, 0));
    y += 6;
    for (id, g, t) in [
        (H_TEST, G_EYE, "Probelauf starten (ohne Gong)"),
        (H_REFRESH, G_REFRESH, "Zeiten jetzt aktualisieren"),
        (H_INI, G_FILE, "settings.ini öffnen"),
        (H_DIR, G_FOLDER, "Sound-Ordner öffnen"),
        (H_LOG, G_LOG, "Log öffnen"),
    ] {
        let r = rc(P, y, FW - P, y + 32);
        v.push(Fx::Hit(r, id, None));
        label(&mut v, rc(P + 6, y, FW - P - 6, y + 32), g, t, Col::Text);
        y += 32;
    }
    y += 6;
    v.push(Fx::Rect(rc(P, y, FW - P, y + 1), Col::Border, 0));
    y += 8;

    if a.confirm_exit {
        v.push(Fx::Text(rc(P + 4, y, FW - P, y + 22), "Wirklich beenden? Dann kommt kein Gong mehr.".into(), Fnt::Small, Col::Danger, LEFT));
        y += 26;
        let half = (FW - 2 * P - 8) / 2;
        let yes = rc(P, y, P + half, y + 32);
        let no = rc(FW - P - half, y, FW - P, y + 32);
        v.push(Fx::Hit(yes, H_EXIT_YES, Some(Col::DangerBg)));
        v.push(Fx::Text(yes, "Beenden".into(), Fnt::Body, Col::OnDanger, CENTER));
        v.push(Fx::Hit(no, H_EXIT_NO, Some(Col::Btn)));
        v.push(Fx::Text(no, "Abbrechen".into(), Fnt::Body, Col::Text, CENTER));
        y += 32;
    } else {
        v.push(Fx::Text(rc(P + 4, y, 180, y + 32), format!("dingDong {}", env!("CARGO_PKG_VERSION")), Fnt::Small, Col::Text2, LEFT));
        let r = rc(FW - P - 112, y, FW - P, y + 32);
        v.push(Fx::Hit(r, H_EXIT, None));
        label(&mut v, rc(r.left + 10, y, r.right - 4, y + 32), G_POWER, "Beenden", Col::Danger);
        y += 32;
    }
    (v, y + P)
}

unsafe fn show_flyout(a: &mut App) {
    reload_settings_if_changed(a);
    a.menu_sounds = list_sounds(&a.audio_dir);
    a.autostart = autostart_enabled();
    a.fly_view = View::Main;
    a.sound_open = false;
    a.confirm_exit = false;
    a.fly_hover = 0;
    a.fly_visible = true;
    fly_place(a);
    SetForegroundWindow(a.fly);
    SetTimer(a.hwnd, T_FLY, 5000, null());
}

unsafe fn hide_flyout(a: &mut App) {
    if !a.fly_visible {
        return;
    }
    a.fly_visible = false;
    a.fly_hidden_at = GetTickCount64();
    KillTimer(a.hwnd, T_FLY);
    ShowWindow(a.fly, SW_HIDE);
}

unsafe fn fly_place(a: &mut App) {
    let (_, h) = fly_layout(a);
    place(a.fly, a, FW, h, true);
    InvalidateRect(a.fly, null(), 0);
}

fn fly_hit(a: &App, x: i32, y: i32) -> u16 {
    let kk = k(a);
    let (v, _) = fly_layout(a);
    v.iter()
        .rev()
        .find_map(|e| match e {
            Fx::Hit(r, id, _) => {
                let s = rc((r.left as f32 * kk) as i32, (r.top as f32 * kk) as i32, (r.right as f32 * kk) as i32, (r.bottom as f32 * kk) as i32);
                inside(&s, x, y).then_some(*id)
            }
            _ => None,
        })
        .unwrap_or(0)
}

unsafe fn fly_click(a: &mut App, x: i32, y: i32) -> Option<Action> {
    let id = fly_hit(a, x, y);
    match id {
        H_PLAY => {
            if a.playing {
                mci("stop dd", null_mut());
            } else if let Err(e) = play(a) {
                log(&format!("Wiedergabe fehlgeschlagen: {e}"));
            }
        }
        H_SKIP => toggle_skip(a),
        H_GEAR => {
            a.fly_view = View::Setup;
            a.fly_hover = 0;
        }
        H_BACK => {
            a.fly_view = View::Main;
            a.sound_open = false;
            a.confirm_exit = false;
            a.fly_hover = 0;
        }
        H_SOUND => a.sound_open = !a.sound_open,
        H_AUTOSTART => {
            set_autostart(!a.autostart);
            a.autostart = autostart_enabled();
        }
        H_TEST => {
            hide_flyout(a);
            if a.phase == Phase::Idle {
                start_warn(a, now_local() + TEST_LEAD, true);
            }
            return None;
        }
        H_REFRESH => spawn_fetch(a),
        H_INI => {
            hide_flyout(a);
            if !settings_path(a).exists() {
                save_settings(a);
            }
            return Some(Action::Open(settings_path(a)));
        }
        H_DIR => {
            hide_flyout(a);
            let _ = std::fs::create_dir_all(&a.audio_dir);
            return Some(Action::Open(a.audio_dir.clone()));
        }
        H_LOG => {
            hide_flyout(a);
            log("Log geöffnet");
            return LOG_PATH.get().map(|p| Action::Open(p.clone()));
        }
        H_EXIT => a.confirm_exit = true,
        H_EXIT_NO => a.confirm_exit = false,
        H_EXIT_YES => return Some(Action::Exit),
        i if (H_LEAD..=H_LEAD + 2).contains(&i) => {
            a.settings.lead_min = (i - H_LEAD) as u32;
            save_settings(a);
            if a.phase == Phase::Idle {
                reschedule(a);
            }
        }
        H_SOUND_ITEM => {
            a.settings.sound.clear();
            a.sound_open = false;
            save_settings(a);
        }
        i if i > H_SOUND_ITEM && ((i - H_SOUND_ITEM - 1) as usize) < a.menu_sounds.len() => {
            a.settings.sound = a.menu_sounds[(i - H_SOUND_ITEM - 1) as usize].clone();
            a.sound_open = false;
            save_settings(a);
        }
        _ => return None,
    }
    if a.fly_visible {
        fly_place(a);
    }
    None
}

unsafe fn run_action(h: HWND, act: Option<Action>) {
    match act {
        Some(Action::Open(p)) => {
            ShellExecuteW(h, w("open").as_ptr(), w(&p.to_string_lossy()).as_ptr(), null(), null(), SW_SHOWNORMAL);
        }
        Some(Action::Exit) => {
            with(|a| PostMessageW(a.hwnd, WM_CLOSE, 0, 0));
        }
        None => {}
    }
}

unsafe extern "system" fn fly_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(h, &mut ps);
            with(|a| buffered(h, hdc, |dc, w, hh| paint_flyout(a, dc, w, hh)));
            EndPaint(h, &ps);
            0
        }
        WM_ACTIVATE => {
            if wp & 0xFFFF == 0 {
                with(|a| hide_flyout(a)); // Klick daneben schließt das Flyout
            }
            0
        }
        WM_KEYDOWN if wp == VK_ESCAPE => {
            with(|a| {
                if a.fly_view == View::Setup {
                    a.fly_view = View::Main;
                    a.sound_open = false;
                    a.confirm_exit = false;
                    fly_place(a);
                } else {
                    hide_flyout(a);
                }
            });
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            with(|a| {
                let id = fly_hit(a, x, y);
                if id != a.fly_hover {
                    a.fly_hover = id;
                    InvalidateRect(h, null(), 0);
                }
            });
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            0
        }
        WM_MOUSELEAVE => {
            with(|a| {
                a.fly_hover = 0;
                InvalidateRect(h, null(), 0);
            });
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            let act = with(|a| fly_click(a, x, y)).flatten();
            run_action(h, act);
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

unsafe fn paint_flyout(a: &App, dc: HDC, w: i32, h: i32) {
    let c = palette(a.dark);
    frame(dc, w, h, c.bg, c.border);
    let cv = Cv { dc, k: k(a), fonts: &a.fonts };
    let (v, _) = fly_layout(a);
    for e in &v {
        match e {
            Fx::Rect(r, cl, rad) => cv.rect(*r, col(&c, *cl), *rad),
            Fx::Text(r, s, f, cl, flags) => cv.text(*r, s, *f, col(&c, *cl), *flags),
            Fx::Hit(r, id, base) => {
                if a.fly_hover == *id {
                    cv.rect(*r, hover_col(&c, *base), 5);
                } else if let Some(b) = base {
                    cv.rect(*r, col(&c, *b), 5);
                }
            }
            Fx::Toggle(r, on) => {
                let rad = (r.bottom - r.top) / 2;
                let cy = (r.top + r.bottom) as f32 / 2.0;
                if *on {
                    cv.rect(*r, c.accent, rad);
                    cv.circle(r.right as f32 - 10.0, cy, 6.0, c.on_accent);
                } else {
                    cv.rect(*r, c.track, rad);
                    cv.circle(r.left as f32 + 10.0, cy, 6.0, c.text2);
                }
            }
        }
    }
}
