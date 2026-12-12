//! Handgeschriebene Bindings für genau die Windows-APIs, die dingDong braucht.
//! Keine Crates: alles hier ist Bestandteil von Windows selbst.
#![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms, dead_code)]

use core::ffi::c_void;

pub type HANDLE = *mut c_void;
pub type HWND = HANDLE;
pub type HINSTANCE = HANDLE;
pub type HICON = HANDLE;
pub type HCURSOR = HANDLE;
pub type HMENU = HANDLE;
pub type HDC = HANDLE;
pub type HGDIOBJ = HANDLE;
pub type HBRUSH = HANDLE;
pub type HFONT = HANDLE;
pub type HBITMAP = HANDLE;
pub type HKEY = HANDLE;
pub type HINTERNET = HANDLE;
pub type BOOL = i32;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type WNDPROC = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;
pub type FARPROC = Option<unsafe extern "system" fn() -> isize>;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: u32,
    pub pt: POINT,
    pub lPrivate: u32,
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: u32,
    pub style: u32,
    pub lpfnWndProc: Option<WNDPROC>,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: HICON,
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SYSTEMTIME {
    pub wYear: u16,
    pub wMonth: u16,
    pub wDayOfWeek: u16,
    pub wDay: u16,
    pub wHour: u16,
    pub wMinute: u16,
    pub wSecond: u16,
    pub wMilliseconds: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FILETIME {
    pub dwLowDateTime: u32,
    pub dwHighDateTime: u32,
}

#[repr(C)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cbSize: u32,
    pub hWnd: HWND,
    pub uID: u32,
    pub uFlags: u32,
    pub uCallbackMessage: u32,
    pub hIcon: HICON,
    pub szTip: [u16; 128],
    pub dwState: u32,
    pub dwStateMask: u32,
    pub szInfo: [u16; 256],
    pub uVersion: u32,
    pub szInfoTitle: [u16; 64],
    pub dwInfoFlags: u32,
    pub guidItem: GUID,
    pub hBalloonIcon: HICON,
}

#[repr(C)]
pub struct TRACKMOUSEEVENT {
    pub cbSize: u32,
    pub dwFlags: u32,
    pub hwndTrack: HWND,
    pub dwHoverTime: u32,
}

// Fenstermeldungen
pub const WM_NULL: u32 = 0x0000;
pub const WM_ACTIVATE: u32 = 0x0006;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const VK_ESCAPE: WPARAM = 0x1B;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_SETTINGCHANGE: u32 = 0x001A;
pub const WM_TIMECHANGE: u32 = 0x001E;
pub const WM_MOUSEACTIVATE: u32 = 0x0021;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_POWERBROADCAST: u32 = 0x0218;
pub const WM_MOUSELEAVE: u32 = 0x02A3;
pub const MM_MCINOTIFY: u32 = 0x03B9;
pub const WM_APP: u32 = 0x8000;
pub const MA_NOACTIVATE: LRESULT = 3;
pub const PBT_APMRESUMESUSPEND: WPARAM = 0x07;
pub const PBT_APMRESUMEAUTOMATIC: WPARAM = 0x12;

// Fenster
pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_EX_TOPMOST: u32 = 0x0000_0008;
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
pub const CS_DROPSHADOW: u32 = 0x0002_0000;
pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNORMAL: i32 = 1;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_SHOWWINDOW: u32 = 0x0040;
pub const HWND_TOPMOST: HWND = -1isize as HWND;
pub const SPI_GETWORKAREA: u32 = 0x0030;
pub const SM_CXSMICON: i32 = 49;
pub const IDC_ARROW: *const u16 = 32512 as *const u16;
pub const IDI_APPLICATION: *const u16 = 32512 as *const u16;
pub const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: HANDLE = -4isize as HANDLE;
pub const TME_LEAVE: u32 = 0x0002;
pub const ERROR_ALREADY_EXISTS: u32 = 183;

// Tray & Menü
pub const NIM_ADD: u32 = 0;
pub const NIM_MODIFY: u32 = 1;
pub const NIM_DELETE: u32 = 2;
pub const NIF_MESSAGE: u32 = 0x01;
pub const NIF_ICON: u32 = 0x02;
pub const NIF_TIP: u32 = 0x04;
pub const MF_STRING: u32 = 0x0000;
pub const MF_GRAYED: u32 = 0x0001;
pub const MF_CHECKED: u32 = 0x0008;
pub const MF_POPUP: u32 = 0x0010;
pub const MF_SEPARATOR: u32 = 0x0800;
pub const TPM_RIGHTBUTTON: u32 = 0x0002;
pub const TPM_NONOTIFY: u32 = 0x0080;
pub const TPM_RETURNCMD: u32 = 0x0100;

// GDI
pub const DT_CENTER: u32 = 0x0001;
pub const DT_VCENTER: u32 = 0x0004;
pub const DT_WORDBREAK: u32 = 0x0010;
pub const DT_SINGLELINE: u32 = 0x0020;
pub const DT_NOPREFIX: u32 = 0x0800;
pub const DT_END_ELLIPSIS: u32 = 0x8000;
pub const TRANSPARENT: i32 = 1;
pub const SRCCOPY: u32 = 0x00CC_0020;
pub const NULL_PEN: i32 = 8;
pub const DEFAULT_CHARSET: u32 = 1;
pub const CLEARTYPE_QUALITY: u32 = 5;

// DWM
pub const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
pub const DWMWA_BORDER_COLOR: u32 = 34;
pub const DWMWCP_ROUND: u32 = 2;

// Registry
pub const REG_SZ: u32 = 1;
pub const RRF_RT_REG_SZ: u32 = 0x02;
pub const RRF_RT_REG_DWORD: u32 = 0x10;
pub fn hkcu() -> HKEY {
    (0x8000_0001u32 as i32) as isize as HKEY // vorzeichenerweitert wie im SDK
}

// WinHTTP
pub const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
pub const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
pub const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
pub const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;

#[link(name = "user32")]
unsafe extern "system" {
    pub fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32,
        parent: HWND, menu: HMENU, inst: HINSTANCE, param: *const c_void) -> HWND;
    pub fn DefWindowProcW(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT;
    pub fn GetMessageW(msg: *mut MSG, h: HWND, min: u32, max: u32) -> BOOL;
    pub fn TranslateMessage(msg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    pub fn PostMessageW(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> BOOL;
    pub fn PostQuitMessage(code: i32);
    pub fn SetTimer(h: HWND, id: usize, ms: u32, f: *const c_void) -> usize;
    pub fn KillTimer(h: HWND, id: usize) -> BOOL;
    pub fn ShowWindow(h: HWND, cmd: i32) -> BOOL;
    pub fn SetWindowPos(h: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> BOOL;
    pub fn InvalidateRect(h: HWND, r: *const RECT, erase: BOOL) -> BOOL;
    pub fn BeginPaint(h: HWND, ps: *mut PAINTSTRUCT) -> HDC;
    pub fn EndPaint(h: HWND, ps: *const PAINTSTRUCT) -> BOOL;
    pub fn GetClientRect(h: HWND, r: *mut RECT) -> BOOL;
    pub fn GetDC(h: HWND) -> HDC;
    pub fn ReleaseDC(h: HWND, dc: HDC) -> i32;
    pub fn FillRect(dc: HDC, r: *const RECT, b: HBRUSH) -> i32;
    pub fn FrameRect(dc: HDC, r: *const RECT, b: HBRUSH) -> i32;
    pub fn DrawTextW(dc: HDC, s: *const u16, n: i32, r: *mut RECT, fmt: u32) -> i32;
    pub fn LoadCursorW(inst: HINSTANCE, name: *const u16) -> HCURSOR;
    pub fn LoadIconW(inst: HINSTANCE, name: *const u16) -> HICON;
    pub fn CreateIconFromResourceEx(bits: *const u8, len: u32, icon: BOOL, ver: u32, cx: i32, cy: i32, flags: u32) -> HICON;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn AppendMenuW(m: HMENU, flags: u32, id: usize, text: *const u16) -> BOOL;
    pub fn SetMenuDefaultItem(m: HMENU, item: u32, by_pos: u32) -> BOOL;
    pub fn TrackPopupMenu(m: HMENU, flags: u32, x: i32, y: i32, res: i32, h: HWND, r: *const RECT) -> BOOL;
    pub fn DestroyMenu(m: HMENU) -> BOOL;
    pub fn GetCursorPos(p: *mut POINT) -> BOOL;
    pub fn SetForegroundWindow(h: HWND) -> BOOL;
    pub fn RegisterWindowMessageW(name: *const u16) -> u32;
    pub fn SystemParametersInfoW(action: u32, p1: u32, p2: *mut c_void, ini: u32) -> BOOL;
    pub fn GetSystemMetrics(i: i32) -> i32;
    pub fn GetDpiForSystem() -> u32;
    pub fn SetProcessDpiAwarenessContext(ctx: HANDLE) -> BOOL;
    pub fn TrackMouseEvent(t: *mut TRACKMOUSEEVENT) -> BOOL;
    pub fn DrawIconEx(dc: HDC, x: i32, y: i32, icon: HICON, cx: i32, cy: i32, step: u32, brush: HBRUSH, flags: u32) -> BOOL;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn CreateCompatibleDC(dc: HDC) -> HDC;
    pub fn CreateCompatibleBitmap(dc: HDC, w: i32, h: i32) -> HBITMAP;
    pub fn SelectObject(dc: HDC, o: HGDIOBJ) -> HGDIOBJ;
    pub fn BitBlt(dst: HDC, x: i32, y: i32, w: i32, h: i32, src: HDC, sx: i32, sy: i32, rop: u32) -> BOOL;
    pub fn DeleteObject(o: HGDIOBJ) -> BOOL;
    pub fn DeleteDC(dc: HDC) -> BOOL;
    pub fn CreateSolidBrush(c: u32) -> HBRUSH;
    pub fn GetStockObject(i: i32) -> HGDIOBJ;
    pub fn RoundRect(dc: HDC, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> BOOL;
    pub fn Ellipse(dc: HDC, l: i32, t: i32, r: i32, b: i32) -> BOOL;
    pub fn SetTextColor(dc: HDC, c: u32) -> u32;
    pub fn SetBkMode(dc: HDC, mode: i32) -> i32;
    pub fn CreateFontW(h: i32, w: i32, esc: i32, orient: i32, weight: i32, italic: u32, underline: u32, strike: u32,
        charset: u32, out_prec: u32, clip_prec: u32, quality: u32, pitch: u32, face: *const u16) -> HFONT;
    pub fn GetTextFaceW(dc: HDC, n: i32, buf: *mut u16) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    pub fn GetLocalTime(st: *mut SYSTEMTIME);
    pub fn GetSystemTimeAsFileTime(ft: *mut FILETIME);
    pub fn SystemTimeToFileTime(st: *const SYSTEMTIME, ft: *mut FILETIME) -> BOOL;
    pub fn CreateMutexW(attr: *const c_void, owner: BOOL, name: *const u16) -> HANDLE;
    pub fn GetLastError() -> u32;
    pub fn GetTickCount64() -> u64;
    pub fn LoadLibraryW(name: *const u16) -> HINSTANCE;
    pub fn GetProcAddress(m: HINSTANCE, name: *const u8) -> FARPROC;
}

#[link(name = "shell32")]
unsafe extern "system" {
    pub fn Shell_NotifyIconW(msg: u32, data: *mut NOTIFYICONDATAW) -> BOOL;
    pub fn ShellExecuteW(h: HWND, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> HINSTANCE;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    pub fn RegGetValueW(key: HKEY, sub: *const u16, value: *const u16, flags: u32, ty: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
    pub fn RegSetKeyValueW(key: HKEY, sub: *const u16, value: *const u16, ty: u32, data: *const c_void, len: u32) -> i32;
    pub fn RegDeleteKeyValueW(key: HKEY, sub: *const u16, value: *const u16) -> i32;
}

#[link(name = "winmm")]
unsafe extern "system" {
    pub fn mciSendStringW(cmd: *const u16, ret: *mut u16, ret_len: u32, callback: HWND) -> u32;
    pub fn mciGetErrorStringW(err: u32, buf: *mut u16, len: u32) -> BOOL;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    pub fn DwmSetWindowAttribute(h: HWND, attr: u32, value: *const c_void, size: u32) -> i32;
}

#[link(name = "winhttp")]
unsafe extern "system" {
    pub fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> HINTERNET;
    pub fn WinHttpSetTimeouts(h: HINTERNET, resolve: i32, connect: i32, send: i32, recv: i32) -> BOOL;
    pub fn WinHttpConnect(h: HINTERNET, server: *const u16, port: u16, reserved: u32) -> HINTERNET;
    pub fn WinHttpOpenRequest(h: HINTERNET, verb: *const u16, object: *const u16, version: *const u16,
        referrer: *const u16, accept: *const *const u16, flags: u32) -> HINTERNET;
    pub fn WinHttpSendRequest(h: HINTERNET, headers: *const u16, headers_len: u32, optional: *const c_void,
        optional_len: u32, total_len: u32, ctx: usize) -> BOOL;
    pub fn WinHttpReceiveResponse(h: HINTERNET, reserved: *mut c_void) -> BOOL;
    pub fn WinHttpQueryHeaders(h: HINTERNET, level: u32, name: *const u16, buf: *mut c_void, len: *mut u32, index: *mut u32) -> BOOL;
    pub fn WinHttpReadData(h: HINTERNET, buf: *mut c_void, len: u32, read: *mut u32) -> BOOL;
    pub fn WinHttpCloseHandle(h: HINTERNET) -> BOOL;
}

// GDI+ (gdiplus.dll, seit Windows XP Bestandteil von Windows) – nur für geglättete Formen
pub type GpHandle = *mut c_void;

#[repr(C)]
pub struct GdiplusStartupInput {
    pub GdiplusVersion: u32,
    pub DebugEventCallback: *const c_void,
    pub SuppressBackgroundThread: BOOL,
    pub SuppressExternalCodecs: BOOL,
}

pub const SMOOTHING_ANTIALIAS: i32 = 4;
pub const UNIT_PIXEL: i32 = 2;
pub const LINE_CAP_ROUND: i32 = 2;
pub const PIXEL_OFFSET_HALF: i32 = 4;
pub const DI_NORMAL: u32 = 3;

#[link(name = "gdiplus")]
unsafe extern "system" {
    pub fn GdiplusStartup(token: *mut usize, input: *const GdiplusStartupInput, output: *mut c_void) -> i32;
    pub fn GdipCreateFromHDC(dc: HDC, g: *mut GpHandle) -> i32;
    pub fn GdipDeleteGraphics(g: GpHandle) -> i32;
    pub fn GdipSetSmoothingMode(g: GpHandle, mode: i32) -> i32;
    pub fn GdipSetPixelOffsetMode(g: GpHandle, mode: i32) -> i32;
    pub fn GdipCreateSolidFill(argb: u32, brush: *mut GpHandle) -> i32;
    pub fn GdipDeleteBrush(brush: GpHandle) -> i32;
    pub fn GdipFillEllipseI(g: GpHandle, brush: GpHandle, x: i32, y: i32, w: i32, h: i32) -> i32;
    pub fn GdipCreatePath(fill_mode: i32, path: *mut GpHandle) -> i32;
    pub fn GdipDeletePath(path: GpHandle) -> i32;
    pub fn GdipAddPathArcI(path: GpHandle, x: i32, y: i32, w: i32, h: i32, start: f32, sweep: f32) -> i32;
    pub fn GdipClosePathFigure(path: GpHandle) -> i32;
    pub fn GdipFillPath(g: GpHandle, brush: GpHandle, path: GpHandle) -> i32;
    pub fn GdipCreatePen1(argb: u32, width: f32, unit: i32, pen: *mut GpHandle) -> i32;
    pub fn GdipDeletePen(pen: GpHandle) -> i32;
    pub fn GdipSetPenStartCap(pen: GpHandle, cap: i32) -> i32;
    pub fn GdipSetPenEndCap(pen: GpHandle, cap: i32) -> i32;
    pub fn GdipDrawArc(g: GpHandle, pen: GpHandle, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
    pub fn GdipDrawEllipse(g: GpHandle, pen: GpHandle, x: f32, y: f32, w: f32, h: f32) -> i32;
    pub fn GdipDrawLine(g: GpHandle, pen: GpHandle, x1: f32, y1: f32, x2: f32, y2: f32) -> i32;
}

/// Struct-Layouts gegen die Windows-SDK-Größen (x64) prüfen.
#[cfg(all(test, target_pointer_width = "64"))]
mod layout {
    use super::*;
    use core::mem::size_of;
    #[test]
    fn sizes_match_sdk() {
        assert_eq!(size_of::<NOTIFYICONDATAW>(), 976);
        assert_eq!(size_of::<WNDCLASSEXW>(), 80);
        assert_eq!(size_of::<MSG>(), 48);
        assert_eq!(size_of::<PAINTSTRUCT>(), 72);
        assert_eq!(size_of::<TRACKMOUSEEVENT>(), 24);
        assert_eq!(size_of::<SYSTEMTIME>(), 16);
        assert_eq!(size_of::<GdiplusStartupInput>(), 24);
    }
}
