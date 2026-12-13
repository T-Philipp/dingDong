//! Zusammenkunftszeiten: aus der JSON lesen und den nächsten Gong bestimmen.

use crate::clock::{DAY, SECOND, Ticks, WEEKDAYS, start_of_day, weekday};

/// Ein wöchentlicher Termin, z. B. „Do 18:58“.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot {
    /// 0 = Montag … 6 = Sonntag
    pub weekday: u8,
    /// Sekunden seit Mitternacht
    pub second_of_day: u32,
}

impl Slot {
    /// Kurzform für Anzeigen, z. B. „Do 18:58“.
    pub fn label(&self) -> String {
        let (h, m) = (self.second_of_day / 3600, self.second_of_day % 3600 / 60);
        format!("{} {h:02}:{m:02}", WEEKDAYS[self.weekday as usize])
    }
}

/// Liest `[{"day":"Do","time":"18:58:00"}, …]`.
///
/// Bewusst ein Mini-Parser statt einer JSON-Bibliothek: Das Format ist fest
/// und klein. Unbekannte oder kaputte Einträge werden übersprungen.
pub fn parse_times(json: &str) -> Vec<Slot> {
    let mut slots: Vec<Slot> = json
        .split('{')
        .skip(1)
        .filter_map(|chunk| {
            let object = chunk.split('}').next()?;
            let weekday = parse_weekday(&string_field(object, "day")?)?;
            let second_of_day = parse_time_of_day(&string_field(object, "time")?)?;
            Some(Slot { weekday, second_of_day })
        })
        .collect();
    slots.sort();
    slots.dedup();
    slots
}

/// Nächster Gong, der echt nach `now` und nach `handled_until` liegt.
///
/// `handled_until` ist der zuletzt gespielte, verpasste oder ausgesetzte Gong.
/// So kommt kein Termin doppelt und ein ausgesetzter wird übersprungen.
pub fn next_gong(slots: &[Slot], now: Ticks, handled_until: Ticks) -> Option<Ticks> {
    let after = now.max(handled_until);
    let today = start_of_day(after);
    (0..=7)
        .map(|offset| today + offset * DAY)
        .flat_map(|day| {
            slots
                .iter()
                .filter(move |s| s.weekday == weekday(day))
                .map(move |s| day + s.second_of_day as Ticks * SECOND)
        })
        .filter(|&t| t > after)
        .min()
}

fn string_field(object: &str, key: &str) -> Option<String> {
    let quoted = format!("\"{key}\"");
    let rest = &object[object.find(&quoted)? + quoted.len()..];
    let rest = rest.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_string())
}

fn parse_weekday(code: &str) -> Option<u8> {
    WEEKDAYS.iter().position(|d| d.eq_ignore_ascii_case(code.trim())).map(|i| i as u8)
}

/// „18:58“ oder „18:58:30“ → Sekunden seit Mitternacht.
fn parse_time_of_day(text: &str) -> Option<u32> {
    let parts: Vec<u32> = text.trim().split(':').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let (h, m, s) = match parts[..] {
        [h, m] => (h, m, 0),
        [h, m, s] => (h, m, s),
        _ => return None,
    };
    (h < 24 && m < 60 && s < 60).then_some(h * 3600 + m * 60 + s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{HOUR, MINUTE};

    /// Sa, 12.12.2026 00:00 lokal
    const SATURDAY: Ticks = 155_573 * DAY;

    fn at(day_offset: i64, h: i64, m: i64) -> Ticks {
        SATURDAY + day_offset * DAY + h * HOUR + m * MINUTE
    }

    fn slots() -> Vec<Slot> {
        parse_times(r#"[{"day":"Do","time":"18:58:00"},{ "day" : "Sa", "time": "15:58" }]"#)
    }

    #[test]
    fn parses_valid_entries() {
        assert_eq!(
            slots(),
            vec![Slot { weekday: 3, second_of_day: 68_280 }, Slot { weekday: 5, second_of_day: 57_480 }]
        );
        assert_eq!(slots()[0].label(), "Do 18:58");
    }

    #[test]
    fn skips_broken_entries() {
        assert!(parse_times("kaputt").is_empty());
        assert!(parse_times("").is_empty());
        let json = r#"[{"day":"Xx","time":"18:58"},{"day":"Do","time":"25:00"},{"day":"Do"},{"time":"1:2:3:4","day":"Mo"},{"day":"so","time":"09:30"}]"#;
        assert_eq!(parse_times(json), vec![Slot { weekday: 6, second_of_day: 9 * 3600 + 1800 }]);
    }

    #[test]
    fn removes_duplicates() {
        let json = r#"[{"day":"Do","time":"18:58"},{"day":"Do","time":"18:58:00"}]"#;
        assert_eq!(parse_times(json).len(), 1);
    }

    #[test]
    fn next_gong_same_day_and_next_week() {
        let s = slots();
        assert_eq!(next_gong(&s, at(0, 9, 0), 0), Some(at(0, 15, 58)));
        assert_eq!(next_gong(&s, at(0, 16, 0), 0), Some(at(5, 18, 58))); // Do 17.12.
        assert_eq!(next_gong(&s, at(0, 15, 58), 0), Some(at(5, 18, 58))); // genau jetzt zählt als vorbei
    }

    #[test]
    fn handled_gong_is_skipped() {
        let s = slots();
        assert_eq!(next_gong(&s, at(0, 15, 57), at(0, 15, 58)), Some(at(5, 18, 58)));
    }

    #[test]
    fn weekly_slot_one_week_ahead() {
        let s = parse_times(r#"[{"day":"Sa","time":"15:58"}]"#);
        assert_eq!(next_gong(&s, at(0, 16, 0), 0), Some(at(7, 15, 58)));
    }

    #[test]
    fn no_slots_no_gong() {
        assert_eq!(next_gong(&[], at(0, 9, 0), 0), None);
    }
}
