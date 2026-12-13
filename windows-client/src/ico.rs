//! Wählt aus einer `.ico`-Datei das passende Einzelbild.

/// Liefert das kleinste Bild, das mindestens `size` Pixel groß ist (sonst das größte).
/// Das Ergebnis kann Windows direkt mit `CreateIconFromResourceEx` laden.
pub fn best_image(ico: &[u8], size: u32) -> Option<&[u8]> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(ico.get(i..i + 2)?.try_into().ok()?));
    let u32_at = |i: usize| Some(u32::from_le_bytes(ico.get(i..i + 4)?.try_into().ok()?));
    if u16_at(2)? != 1 {
        return None; // kein Icon-Format
    }
    let mut best: Option<(u32, &[u8])> = None;
    for i in 0..u16_at(4)? as usize {
        let entry = 6 + i * 16;
        let width = match *ico.get(entry)? {
            0 => 256,
            w => w as u32,
        };
        let (len, offset) = (u32_at(entry + 8)? as usize, u32_at(entry + 12)? as usize);
        let Some(image) = ico.get(offset..offset + len) else { continue };
        let better = match best {
            None => true,
            Some((current, _)) if current >= size => width >= size && width < current,
            Some((current, _)) => width > current,
        };
        if better {
            best = Some((width, image));
        }
    }
    best.map(|(_, image)| image)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Baut eine .ico-Datei mit Platzhalterbildern der angegebenen Größen.
    fn ico(sizes: &[u32]) -> Vec<u8> {
        let mut head = vec![0, 0, 1, 0, sizes.len() as u8, 0];
        let mut data = Vec::new();
        let base = 6 + 16 * sizes.len();
        for &s in sizes {
            let image = vec![s as u8; 4];
            head.extend([(s % 256) as u8, (s % 256) as u8, 0, 0, 1, 0, 32, 0]);
            head.extend((image.len() as u32).to_le_bytes());
            head.extend(((base + data.len()) as u32).to_le_bytes());
            data.extend(image);
        }
        head.extend(data);
        head
    }

    #[test]
    fn picks_smallest_fitting_size() {
        let file = ico(&[16, 32, 48]);
        assert_eq!(best_image(&file, 20), Some(&[32u8; 4][..]));
        assert_eq!(best_image(&file, 16), Some(&[16u8; 4][..]));
        assert_eq!(best_image(&file, 64), Some(&[48u8; 4][..]));
    }

    #[test]
    fn handles_256_and_broken_files() {
        assert_eq!(best_image(&ico(&[256]), 64), Some(&[0u8; 4][..])); // 256 wird als 0 gespeichert
        assert_eq!(best_image(b"kaputt", 16), None);
        assert_eq!(best_image(&ico(&[16])[..20], 16), None);
    }
}
