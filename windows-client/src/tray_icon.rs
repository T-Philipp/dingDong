//! Das Tray-Symbol als Vektorgrafik: Glocke als Kontur, Klöppel in Akzentfarbe.
//!
//! Windows braucht im Infobereich ein Pixelbild in genau der Größe der aktuellen
//! Skalierung (16 px bei 100 %, 20 px bei 125 %, 24 px bei 150 % …). Deshalb wird
//! die Glocke für jede Größe neu beschrieben und dabei aufs Pixelraster gelegt:
//! Eine 1 px breite Linie liegt mittig auf einem Pixel (x,5), eine 2 px breite
//! genau zwischen zwei Pixeln (ganze Zahl). So bleibt sie bei jeder Skalierung scharf.
//!
//! Koordinaten in Pixeln, Pixelmitten bei x,5 (wie in SVG).

/// Womit ein Teil gefärbt wird.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    /// Glockenfarbe: weiß auf dunkler, fast schwarz auf heller Taskleiste
    Glyph,
    /// Akzentfarbe (Klöppel; beim Klingeln die ganze Glocke)
    Accent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Glockenkörper als Linienzug: linke Wand hoch, Kuppel als Halbkreis, rechte Wand runter.
    Body { left: f32, right: f32, bottom: f32, dome_y: f32 },
    Line { from: (f32, f32), to: (f32, f32) },
    /// Kreisbogen um (cx, cy); Winkel im Uhrzeigersinn ab 3 Uhr.
    Arc { cx: f32, cy: f32, radius: f32, start: f32, sweep: f32 },
    /// Gefülltes Quadrat mit runden Ecken (Klöppel).
    Dot { x: f32, y: f32, size: f32, radius: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub shape: Shape,
    pub ink: Ink,
}

pub struct Icon {
    /// Kantenlänge in Pixeln
    pub size: u32,
    /// Linienbreite in Pixeln
    pub stroke: f32,
    pub parts: Vec<Part>,
}

/// Linienbreite je Größe: 1 px bis 20 px Kantenlänge, darüber 2 px.
pub fn stroke_width(size: u32) -> f32 {
    if size <= 20 { 1.0 } else { 2.0 }
}

/// Legt die Mitte einer Linie so, dass die Linie genau auf Pixelkanten fällt.
pub fn snap(v: f32, stroke: f32) -> f32 {
    let odd = (stroke.round() as i32) % 2 == 1;
    v.floor() + if odd { 0.5 } else { 0.0 }
}

/// Die Glocke für eine Pixelgröße. `ringing`: mit Schallbögen links und rechts.
pub fn bell(size: u32, ringing: bool) -> Icon {
    let s = size as f32;
    let w = stroke_width(size);
    let k = s / 16.0; // Entwurf auf 16-px-Raster, für größere Symbole skaliert
    let center = s / 2.0;

    let left = snap(3.5 * k, w);
    let right = s - left;
    let bottom = snap(11.5 * k, w);
    let dome_y = 7.0 * k;
    let dome_top = dome_y - (right - left) / 2.0;
    let lip = snap(1.5 * k, w);
    // Bei 1-px-Linien und gerader Größe liegt die Mitte auf einer Pixelkante → halben Pixel nach links.
    let knob_x = if w == 1.0 { snap(center - 0.01, w) } else { center };

    let dot = (2.4 * k).round().max(2.0);
    let dot_y = (bottom + w / 2.0 + 0.9 * k).ceil(); // mindestens 1 px Abstand zum Glockenrand

    let glyph = |shape| Part { shape, ink: Ink::Glyph };
    let mut parts = vec![
        glyph(Shape::Body { left, right, bottom, dome_y }),
        glyph(Shape::Line { from: (lip, bottom), to: (s - lip, bottom) }),
        glyph(Shape::Line { from: (knob_x, dome_top - 1.6 * k), to: (knob_x, dome_top) }),
        Part { shape: Shape::Dot { x: center - dot / 2.0, y: dot_y, size: dot, radius: dot / 2.2 }, ink: Ink::Accent },
    ];
    if ringing {
        let radius = 7.0 * k;
        parts.push(glyph(Shape::Arc { cx: center, cy: dome_y, radius, start: -40.0, sweep: 30.0 }));
        parts.push(glyph(Shape::Arc { cx: center, cy: dome_y, radius, start: 190.0, sweep: 30.0 }));
    }
    Icon { size, stroke: w, parts }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(icon: &Icon) -> (f32, f32, f32) {
        match icon.parts[0].shape {
            Shape::Body { left, right, bottom, .. } => (left, right, bottom),
            _ => panic!("erstes Teil ist kein Glockenkörper"),
        }
    }

    #[test]
    fn thin_lines_sit_on_pixel_centers() {
        for size in [16, 20] {
            let icon = bell(size, false);
            let (left, right, bottom) = body(&icon);
            assert_eq!(icon.stroke, 1.0);
            for v in [left, right, bottom] {
                assert_eq!(v.fract(), 0.5, "Größe {size}: {v} liegt nicht auf einer Pixelmitte");
            }
        }
    }

    #[test]
    fn thick_lines_sit_on_pixel_edges() {
        for size in [24, 28, 32, 40] {
            let icon = bell(size, false);
            let (left, right, bottom) = body(&icon);
            assert_eq!(icon.stroke, 2.0);
            for v in [left, right, bottom] {
                assert_eq!(v.fract(), 0.0, "Größe {size}: {v} liegt nicht auf einer Pixelkante");
            }
        }
    }

    #[test]
    fn bell_is_symmetric_and_inside() {
        for size in [16, 20, 24, 32, 48] {
            let icon = bell(size, true);
            let (left, right, bottom) = body(&icon);
            assert_eq!(left + right, size as f32);
            assert!(left > 0.0 && right < size as f32 && bottom < size as f32);
            for part in &icon.parts {
                if let Shape::Dot { y, size: d, .. } = part.shape {
                    assert!(y + d <= size as f32, "Klöppel ragt bei {size} px aus dem Bild");
                }
            }
        }
    }

    #[test]
    fn clapper_keeps_a_gap_to_the_rim() {
        for size in [16, 20, 24, 28, 32] {
            let icon = bell(size, false);
            let (_, _, bottom) = body(&icon);
            let dot_y = icon.parts.iter().find_map(|p| match p.shape {
                Shape::Dot { y, .. } => Some(y),
                _ => None,
            });
            assert!(dot_y.unwrap() >= bottom + icon.stroke / 2.0 + 1.0, "Größe {size}: Klöppel berührt den Rand");
        }
    }

    #[test]
    fn clapper_is_accent_and_waves_only_when_ringing() {
        let quiet = bell(16, false);
        let ringing = bell(16, true);
        assert!(quiet.parts.iter().any(|p| p.ink == Ink::Accent && matches!(p.shape, Shape::Dot { .. })));
        assert_eq!(ringing.parts.len(), quiet.parts.len() + 2);
    }
}
