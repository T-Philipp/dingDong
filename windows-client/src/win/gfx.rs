//! Zeichnen: Leinwand mit kantengeglätteten Formen (GDI+) und ClearType-Text (GDI).
//!
//! Alle Koordinaten sind DIP („geräteunabhängige Pixel“ bei 100 % Skalierung).
//! Die Leinwand rechnet sie selbst in echte Pixel um.

use super::{HICON, HWND, wide};
use dingdong::tray_icon::{Icon, Ink, Shape};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Graphics::GdiPlus::*;

pub type Font = HFONT;

/// Farbe im Windows-Format (0x00BBGGRR).
pub type Color = u32;

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

/// Rechteck in DIP.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
    /// Liegt der Punkt (in DIP) im Rechteck?
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left as f32 && x < self.right as f32 && y >= self.top as f32 && y < self.bottom as f32
    }
}

/// Textausrichtung.
#[derive(Clone, Copy)]
pub enum Align {
    /// links, einzeilig, vertikal mittig, „…“ bei Überlänge
    Left,
    /// zentriert, einzeilig
    Center,
    /// links, mehrzeilig mit Umbruch
    Wrap,
}

static GDIPLUS_READY: AtomicBool = AtomicBool::new(false);

/// GDI+ einmalig starten. Ohne GDI+ werden Formen ungeglättet gezeichnet.
pub fn start_gdiplus() {
    let input = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: 0, SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
    let mut token = 0usize;
    let ok = unsafe { GdiplusStartup(&mut token, &input, null_mut()) } == Ok;
    GDIPLUS_READY.store(ok, Ordering::Relaxed);
}

/// Legt eine Schrift an: Größe in DIP, Gewicht (400 = normal, 600 = halbfett).
pub fn create_font(size: i32, weight: i32, face: &str, dpi: u32) -> Font {
    let face = wide(face);
    let height = -(size * dpi as i32 / 96);
    unsafe { CreateFontW(height, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, face.as_ptr()) }
}

/// Erste installierte Schrift aus der Liste (z. B. „Segoe UI Variable“ gibt es erst ab Windows 11).
pub fn first_installed_font(candidates: &[&str]) -> String {
    let fallback = candidates.last().copied().unwrap_or("Segoe UI");
    unsafe {
        let dc = GetDC(null_mut());
        let found = candidates.iter().find(|name| {
            let font = create_font(12, 400, name, 96);
            let previous = SelectObject(dc, font);
            let mut buffer = [0u16; 64];
            GetTextFaceW(dc, buffer.len() as i32, buffer.as_mut_ptr());
            SelectObject(dc, previous);
            DeleteObject(font);
            super::from_wide(&buffer).eq_ignore_ascii_case(name)
        });
        ReleaseDC(null_mut(), dc);
        found.copied().unwrap_or(fallback).to_string()
    }
}

/// Zeichnet ein Fenster neu: einmal komplett in einen Puffer, dann auf den Bildschirm (kein Flackern).
/// Muss bei WM_PAINT aufgerufen werden.
pub fn paint(hwnd: HWND, dpi: u32, draw: impl FnOnce(&Canvas)) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let screen = BeginPaint(hwnd, &mut ps);
        let (width, height) = super::window::client_size(hwnd);
        if width > 0 && height > 0 {
            let dc = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let previous = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT as i32);
            let scale = dpi as f32 / 96.0;
            let canvas = Canvas { dc, scale, width: (width as f32 / scale).round() as i32, height: (height as f32 / scale).round() as i32 };
            draw(&canvas);
            BitBlt(screen, 0, 0, width, height, dc, 0, 0, SRCCOPY);
            SelectObject(dc, previous);
            DeleteObject(bitmap);
            DeleteDC(dc);
        }
        EndPaint(hwnd, &ps);
    }
}

/// Zeichenfläche eines Fensters. Größe und alle Koordinaten in DIP.
pub struct Canvas {
    dc: HDC,
    scale: f32,
    pub width: i32,
    pub height: i32,
}

impl Canvas {
    fn px(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }

    fn px_rect(&self, r: Rect) -> RECT {
        RECT { left: self.px(r.left), top: self.px(r.top), right: self.px(r.right), bottom: self.px(r.bottom) }
    }

    /// Hintergrund mit 1-px-Rahmen für das ganze Fenster.
    pub fn background(&self, fill: Color, border: Color) {
        let all = RECT { left: 0, top: 0, right: self.px(self.width), bottom: self.px(self.height) };
        unsafe {
            let brush = CreateSolidBrush(fill);
            FillRect(self.dc, &all, brush);
            DeleteObject(brush);
            let brush = CreateSolidBrush(border);
            FrameRect(self.dc, &all, brush);
            DeleteObject(brush);
        }
    }

    /// Gefülltes Rechteck mit Eckenradius (0 = eckig).
    pub fn fill(&self, r: Rect, color: Color, radius: i32) {
        let pr = self.px_rect(r);
        let (w, h) = (pr.right - pr.left, pr.bottom - pr.top);
        if w <= 0 || h <= 0 {
            return;
        }
        let diameter = (self.px(radius) * 2).min(w).min(h);
        if diameter < 2 || !self.with_gdiplus(|g| fill_rounded(g, pr, diameter, color)) {
            unsafe {
                let brush = CreateSolidBrush(color);
                FillRect(self.dc, &pr, brush);
                DeleteObject(brush);
            }
        }
    }

    /// Gefüllter Kreis um (cx, cy).
    pub fn circle(&self, cx: f32, cy: f32, radius: f32, color: Color) {
        let s = self.scale;
        self.with_gdiplus(|g| unsafe {
            let mut brush = null_mut();
            GdipCreateSolidFill(argb(color, 255), &mut brush);
            GdipFillEllipse(g, brush.cast(), (cx - radius) * s, (cy - radius) * s, 2.0 * radius * s, 2.0 * radius * s);
            GdipDeleteBrush(brush.cast());
        });
    }

    /// Kreisbogen mit runden Enden. Winkel im Uhrzeigersinn ab 3 Uhr; `sweep` ≥ 360 = ganzer Ring.
    pub fn arc(&self, cx: f32, cy: f32, radius: f32, stroke: Stroke, start: f32, sweep: f32) {
        if sweep.abs() < 0.5 {
            return;
        }
        let s = self.scale;
        self.with_gdiplus(|g| unsafe {
            let pen = create_pen(stroke, s);
            let (x, y, d) = ((cx - radius) * s, (cy - radius) * s, 2.0 * radius * s);
            if sweep >= 359.5 {
                GdipDrawEllipse(g, pen, x, y, d, d);
            } else {
                GdipDrawArc(g, pen, x, y, d, d, start, sweep);
            }
            GdipDeletePen(pen);
        });
    }

    /// Linie mit runden Enden.
    pub fn line(&self, from: (f32, f32), to: (f32, f32), stroke: Stroke) {
        let s = self.scale;
        self.with_gdiplus(|g| unsafe {
            let pen = create_pen(stroke, s);
            GdipDrawLine(g, pen, from.0 * s, from.1 * s, to.0 * s, to.1 * s);
            GdipDeletePen(pen);
        });
    }

    pub fn text(&self, r: Rect, text: &str, font: Font, color: Color, align: Align) {
        let format = match align {
            Align::Left => DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            Align::Center => DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            Align::Wrap => DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS,
        } | DT_NOPREFIX;
        let chars: Vec<u16> = text.encode_utf16().collect();
        let mut pr = self.px_rect(r);
        unsafe {
            SelectObject(self.dc, font);
            SetTextColor(self.dc, color);
            DrawTextW(self.dc, chars.as_ptr(), chars.len() as i32, &mut pr, format);
        }
    }

    /// Führt `f` mit einem GDI+-Grafikobjekt (Kantenglättung an) aus. `false`, wenn GDI+ fehlt.
    fn with_gdiplus(&self, f: impl FnOnce(*mut GpGraphics)) -> bool {
        if !GDIPLUS_READY.load(Ordering::Relaxed) {
            return false;
        }
        unsafe {
            let mut g = null_mut();
            if GdipCreateFromHDC(self.dc, &mut g) != Ok {
                return false;
            }
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            f(g);
            GdipDeleteGraphics(g);
        }
        true
    }
}

/// Linienstil: Farbe, Deckkraft (0…255), Breite in DIP.
#[derive(Clone, Copy)]
pub struct Stroke {
    pub color: Color,
    pub alpha: u8,
    pub width: f32,
}

impl Stroke {
    pub fn new(color: Color, width: f32) -> Stroke {
        Stroke { color, alpha: 255, width }
    }
}

/// GDI+-Pixelformat „32 Bit mit Alphakanal“ (fehlt als Konstante in windows-sys).
const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;

/// Zeichnet eine Vektor-Glocke pixelgenau in ein Windows-Icon.
/// `glyph` färbt die Glocke, `accent` den Klöppel. `None`, wenn GDI+ fehlt.
pub fn render_icon(icon: &Icon, glyph: Color, accent: Color) -> Option<HICON> {
    let bitmap = icon_bitmap(icon, glyph, accent)?;
    unsafe {
        let mut hicon = null_mut();
        let ok = GdipCreateHICONFromBitmap(bitmap, &mut hicon) == Ok;
        GdipDisposeImage(bitmap.cast());
        ok.then_some(hicon)
    }
}

/// Wie `render_icon`, aber als PNG-Datei (für die Screenshots der README).
pub fn save_icon_png(icon: &Icon, glyph: Color, accent: Color, file: &Path) -> Result<(), String> {
    let bitmap = icon_bitmap(icon, glyph, accent).ok_or("GDI+ nicht verfügbar")?;
    let result = save_png(bitmap.cast(), file);
    unsafe { GdipDisposeImage(bitmap.cast()) };
    result
}

/// Zeichnet die Glocke in ein durchsichtiges GDI+-Bild. Der Aufrufer gibt es mit `GdipDisposeImage` frei.
fn icon_bitmap(icon: &Icon, glyph: Color, accent: Color) -> Option<*mut GpBitmap> {
    if !GDIPLUS_READY.load(Ordering::Relaxed) {
        return None;
    }
    let size = icon.size as i32;
    unsafe {
        let mut bitmap = null_mut();
        if GdipCreateBitmapFromScan0(size, size, 0, PIXEL_FORMAT_32BPP_ARGB, std::ptr::null(), &mut bitmap) != Ok {
            return None;
        }
        let mut g = null_mut();
        GdipGetImageGraphicsContext(bitmap.cast(), &mut g);
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf); // Pixelmitten bei x,5 wie im Entwurf
        GdipGraphicsClear(g, 0); // durchsichtig
        for part in &icon.parts {
            let color = match part.ink {
                Ink::Glyph => glyph,
                Ink::Accent => accent,
            };
            draw_shape(g, part.shape, Stroke::new(color, icon.stroke));
        }
        GdipDeleteGraphics(g);
        Some(bitmap)
    }
}

/// Zeichnet unsichtbar (ohne Fenster) in ein Bild und speichert es als PNG.
/// `size` in DIP; `dpi` bestimmt die Auflösung (192 = doppelt so scharf wie 100 %).
pub fn render_png(size: (i32, i32), dpi: u32, file: &Path, draw: impl FnOnce(&Canvas)) -> Result<(), String> {
    let scale = dpi as f32 / 96.0;
    let (width, height) = ((size.0 as f32 * scale).round() as i32, (size.1 as f32 * scale).round() as i32);
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let previous = SelectObject(dc, bitmap);
        SetBkMode(dc, TRANSPARENT as i32);
        draw(&Canvas { dc, scale, width: size.0, height: size.1 });
        SelectObject(dc, previous);
        let mut image = null_mut();
        GdipCreateBitmapFromHBITMAP(bitmap, null_mut(), &mut image);
        let result = if image.is_null() { Err("Bild konnte nicht erzeugt werden".into()) } else { save_png(image.cast(), file) };
        if !image.is_null() {
            GdipDisposeImage(image.cast());
        }
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        result
    }
}

fn save_png(image: *mut GpImage, file: &Path) -> Result<(), String> {
    // Kennung des PNG-Kodierers von GDI+
    const PNG_ENCODER: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
    let name = wide(&file.to_string_lossy());
    let status = unsafe { GdipSaveImageToFile(image, name.as_ptr(), &PNG_ENCODER, std::ptr::null()) };
    if status == Ok { Result::Ok(()) } else { Err(format!("{}: GDI+-Fehler {status}", file.display())) }
}

unsafe fn draw_shape(g: *mut GpGraphics, shape: Shape, stroke: Stroke) {
    unsafe {
        let pen = create_pen(stroke, 1.0);
        match shape {
            Shape::Body { left, right, bottom, dome_y } => {
                let radius = (right - left) / 2.0;
                let mut path = null_mut();
                GdipCreatePath(FillModeAlternate, &mut path);
                GdipAddPathLine(path, left, bottom, left, dome_y);
                GdipAddPathArc(path, left, dome_y - radius, 2.0 * radius, 2.0 * radius, 180.0, 180.0);
                GdipAddPathLine(path, right, dome_y, right, bottom);
                GdipDrawPath(g, pen, path);
                GdipDeletePath(path);
            }
            Shape::Line { from, to } => {
                GdipDrawLine(g, pen, from.0, from.1, to.0, to.1);
            }
            Shape::Arc { cx, cy, radius, start, sweep } => {
                GdipDrawArc(g, pen, cx - radius, cy - radius, 2.0 * radius, 2.0 * radius, start, sweep);
            }
            Shape::Dot { x, y, size, radius } => {
                let mut brush = null_mut();
                GdipCreateSolidFill(argb(stroke.color, 255), &mut brush);
                let d = 2.0 * radius;
                let mut path = null_mut();
                GdipCreatePath(FillModeAlternate, &mut path);
                GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
                GdipAddPathArc(path, x + size - d, y, d, d, 270.0, 90.0);
                GdipAddPathArc(path, x + size - d, y + size - d, d, d, 0.0, 90.0);
                GdipAddPathArc(path, x, y + size - d, d, d, 90.0, 90.0);
                GdipClosePathFigure(path);
                GdipFillPath(g, brush.cast(), path);
                GdipDeletePath(path);
                GdipDeleteBrush(brush.cast());
            }
        }
        GdipDeletePen(pen);
    }
}

fn argb(c: Color, alpha: u8) -> u32 {
    (alpha as u32) << 24 | (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF)
}

unsafe fn create_pen(stroke: Stroke, scale: f32) -> *mut GpPen {
    let mut pen = null_mut();
    unsafe {
        GdipCreatePen1(argb(stroke.color, stroke.alpha), stroke.width * scale, UnitPixel, &mut pen);
        GdipSetPenStartCap(pen, LineCapRound);
        GdipSetPenEndCap(pen, LineCapRound);
    }
    pen
}

fn fill_rounded(g: *mut GpGraphics, r: RECT, d: i32, color: Color) {
    unsafe {
        let mut brush = null_mut();
        GdipCreateSolidFill(argb(color, 255), &mut brush);
        let mut path = null_mut();
        GdipCreatePath(FillModeAlternate, &mut path);
        GdipAddPathArcI(path, r.left, r.top, d, d, 180.0, 90.0);
        GdipAddPathArcI(path, r.right - d, r.top, d, d, 270.0, 90.0);
        GdipAddPathArcI(path, r.right - d, r.bottom - d, d, d, 0.0, 90.0);
        GdipAddPathArcI(path, r.left, r.bottom - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(path);
        GdipFillPath(g, brush.cast(), path);
        GdipDeletePath(path);
        GdipDeleteBrush(brush.cast());
    }
}
