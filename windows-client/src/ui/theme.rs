//! Farben, Schriften und Symbole im Stil von Windows 11.

use crate::win::gfx::{Color, Font, create_font, first_installed_font, rgb};

/// Farben nach Bedeutung, je für helles und dunkles Design.
pub struct Palette {
    pub background: Color,
    pub border: Color,
    pub card: Color,
    pub text: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub on_accent: Color,
    pub button: Color,
    pub button_hover: Color,
    pub track: Color,
    pub warning: Color,
    pub success: Color,
    pub danger: Color,
    pub danger_fill: Color,
    pub danger_fill_hover: Color,
    pub on_danger: Color,
}

impl Palette {
    pub fn new(dark: bool) -> Palette {
        if dark {
            Palette {
                background: rgb(32, 32, 32),
                border: rgb(58, 58, 58),
                card: rgb(43, 43, 43),
                text: rgb(255, 255, 255),
                text_muted: rgb(200, 200, 200),
                accent: rgb(96, 205, 255),
                accent_hover: rgb(130, 215, 255),
                on_accent: rgb(0, 0, 0),
                button: rgb(45, 45, 45),
                button_hover: rgb(58, 58, 58),
                track: rgb(70, 70, 70),
                warning: rgb(252, 225, 0),
                success: rgb(108, 203, 95),
                danger: rgb(255, 153, 164),
                danger_fill: rgb(196, 43, 28),
                danger_fill_hover: rgb(214, 62, 46),
                on_danger: rgb(255, 255, 255),
            }
        } else {
            Palette {
                background: rgb(243, 243, 243),
                border: rgb(214, 214, 214),
                card: rgb(255, 255, 255),
                text: rgb(26, 26, 26),
                text_muted: rgb(96, 96, 96),
                accent: rgb(0, 95, 184),
                accent_hover: rgb(0, 84, 160),
                on_accent: rgb(255, 255, 255),
                button: rgb(251, 251, 251),
                button_hover: rgb(236, 236, 236),
                track: rgb(220, 220, 220),
                warning: rgb(157, 93, 0),
                success: rgb(15, 123, 15),
                danger: rgb(196, 43, 28),
                danger_fill: rgb(196, 43, 28),
                danger_fill_hover: rgb(176, 36, 22),
                on_danger: rgb(255, 255, 255),
            }
        }
    }
}

/// Farben des Tray-Symbols: (Glocke, Akzent) passend zur Taskleiste.
pub fn tray_colors(dark_taskbar: bool) -> (Color, Color) {
    if dark_taskbar { (rgb(255, 255, 255), rgb(96, 205, 255)) } else { (rgb(26, 26, 26), rgb(0, 95, 184)) }
}

/// Wofür eine Schrift verwendet wird.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FontRole {
    /// 12 px – Nebeninfos
    Small,
    /// 14 px – Fließtext, Knöpfe
    Body,
    /// 16 px halbfett – Überschriften
    Title,
    /// 22 px – Countdown im Ring
    Countdown,
    /// 28 px – „Do, 18:58“ im Flyout
    Headline,
    /// Symbolschrift 16 / 12 / 26 px
    Icon,
    IconSmall,
    IconLarge,
}

pub struct Fonts {
    fonts: [(FontRole, Font); 8],
}

impl Fonts {
    pub fn load(dpi: u32) -> Fonts {
        let text = first_installed_font(&["Segoe UI Variable Text", "Segoe UI"]);
        let display = first_installed_font(&["Segoe UI Variable Display", "Segoe UI"]);
        let icons = first_installed_font(&["Segoe Fluent Icons", "Segoe MDL2 Assets"]);
        let f = |size, weight, face: &str| create_font(size, weight, face, dpi);
        Fonts {
            fonts: [
                (FontRole::Small, f(12, 400, &text)),
                (FontRole::Body, f(14, 400, &text)),
                (FontRole::Title, f(16, 600, &text)),
                (FontRole::Countdown, f(22, 400, &display)),
                (FontRole::Headline, f(28, 400, &display)),
                (FontRole::Icon, f(16, 400, &icons)),
                (FontRole::IconSmall, f(12, 400, &icons)),
                (FontRole::IconLarge, f(26, 400, &icons)),
            ],
        }
    }

    pub fn get(&self, role: FontRole) -> Font {
        self.fonts.iter().find(|(r, _)| *r == role).map(|(_, f)| *f).unwrap_or(self.fonts[1].1)
    }
}

/// Symbole aus „Segoe Fluent Icons“ (Windows 11) bzw. „Segoe MDL2 Assets“ (Windows 10).
pub mod glyph {
    pub const BELL: &str = "\u{EA8F}";
    pub const PLAY: &str = "\u{E768}";
    pub const STOP: &str = "\u{E71A}";
    pub const SKIP: &str = "\u{E893}";
    pub const UNDO: &str = "\u{E7A7}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const BACK: &str = "\u{E72B}";
    pub const POWER: &str = "\u{E7E8}";
    pub const CHECK: &str = "\u{E73E}";
    pub const WARNING: &str = "\u{E7BA}";
    pub const CHEVRON_DOWN: &str = "\u{E70D}";
    pub const CHEVRON_UP: &str = "\u{E70E}";
    pub const VOLUME: &str = "\u{E767}";
    pub const EYE: &str = "\u{E7B3}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const FILE: &str = "\u{E8A5}";
    pub const FOLDER: &str = "\u{E838}";
    pub const LOG: &str = "\u{E9F9}";
    pub const CALENDAR: &str = "\u{E787}";
    pub const ADD: &str = "\u{E710}";
    pub const REMOVE: &str = "\u{E738}";
    pub const DELETE: &str = "\u{E74D}";
    pub const PASTE: &str = "\u{E77F}";
    pub const GLOBE: &str = "\u{E774}";
    pub const EDIT: &str = "\u{E70F}";
    pub const CHEVRON_LEFT: &str = "\u{E76B}";
    pub const CHEVRON_RIGHT: &str = "\u{E76C}";
}
