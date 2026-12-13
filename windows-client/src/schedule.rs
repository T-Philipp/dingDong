//! Zusammenkunftszeiten: wöchentliche Termine plus einmalige Ausnahmen.
//!
//! Gespeichert wird immer der **Beginn** der Zusammenkunft. Der Gong kommt
//! `offset` vorher (Standard 2 Minuten).
//!
//! JSON-Format (Online-Liste):
//! ```json
//! [
//!   { "day": "Do", "start": "19:00" },
//!   { "day": "Sa", "start": "16:00" },
//!   { "date": "2027-04-20", "start": "19:00", "note": "Dienstwoche" },
//!   { "date": "2027-04-22", "start": "19:00", "skip": true, "note": "Dienstwoche" }
//! ]
//! ```
//! Einträge mit `day` wiederholen sich jede Woche. Einträge mit `date` gelten
//! nur an dem Tag: zusätzlich, oder mit `"skip": true` fällt der Termin aus.
//! Vergangene Ausnahmen stören nicht, sie werden einfach nicht mehr gebraucht.

use crate::clock::{DAY, SECOND, Ticks, WEEKDAYS, date_of_day, day_from_date, start_of_day, weekday};

/// Ein wöchentlicher Termin, z. B. „Do 19:00“.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Weekly {
    /// 0 = Montag … 6 = Sonntag
    pub weekday: u8,
    /// Beginn in Sekunden seit Mitternacht
    pub start: u32,
}

impl Weekly {
    /// Kurzform für Anzeigen, z. B. „Do 19:00“.
    pub fn label(&self) -> String {
        format!("{} {}", WEEKDAYS[self.weekday as usize], format_seconds(self.start))
    }
}

/// Ein Termin an einem bestimmten Tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Dated {
    /// Tage seit 01.01.1601
    pub day: i64,
    /// Beginn in Sekunden seit Mitternacht
    pub start: u32,
}

impl Dated {
    pub fn start_at(&self) -> Ticks {
        self.day * DAY + self.start as Ticks * SECOND
    }
}

/// Einmalige Abweichung: ein Termin fällt aus, einer kommt dazu, oder beides (= verschoben).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub skip: Option<Dated>,
    pub add: Option<Dated>,
    /// Anlass, z. B. „Dienstwoche“ (darf leer sein)
    pub note: String,
}

impl Change {
    /// Letzter betroffener Tag; danach ist die Ausnahme erledigt.
    pub fn last_day(&self) -> i64 {
        self.skip.iter().chain(&self.add).map(|d| d.day).max().unwrap_or(i64::MIN)
    }
}

/// Ein konkreter Gong-Termin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Occurrence {
    pub gong_at: Ticks,
    /// Beginn der Zusammenkunft
    pub start_at: Ticks,
    /// Anlass, falls der Termin aus einer Ausnahme stammt
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Timetable {
    pub weekly: Vec<Weekly>,
    pub changes: Vec<Change>,
}

impl Timetable {
    /// Liest die JSON. Bewusst ein Mini-Parser statt einer JSON-Bibliothek: Das
    /// Format ist fest und klein. Unbekannte oder kaputte Einträge werden übersprungen.
    pub fn parse(json: &str) -> Timetable {
        let mut table = Timetable::default();
        for object in json.split('{').skip(1).filter_map(|chunk| chunk.split('}').next()) {
            let Some(start) = string_field(object, "start").and_then(|t| parse_time_of_day(&t)) else { continue };
            if let Some(weekday) = string_field(object, "day").and_then(|d| parse_weekday(&d)) {
                table.weekly.push(Weekly { weekday, start });
            } else if let Some(day) = string_field(object, "date").and_then(|d| parse_date(&d)) {
                let dated = Some(Dated { day, start });
                let note = string_field(object, "note").unwrap_or_default();
                let change = if bool_field(object, "skip") {
                    Change { skip: dated, add: None, note }
                } else {
                    Change { skip: None, add: dated, note }
                };
                table.changes.push(change);
            }
        }
        table.weekly.sort();
        table.weekly.dedup();
        table.changes = pair_moves(table.changes);
        table
    }

    /// Gibt es überhaupt Termine?
    pub fn is_empty(&self) -> bool {
        self.weekly.is_empty() && self.changes.iter().all(|c| c.add.is_none())
    }

    /// Diese Liste plus weitere Ausnahmen (z. B. die am PC eingetragenen).
    pub fn with_changes(&self, more: &[Change]) -> Timetable {
        let mut table = self.clone();
        table.changes.extend_from_slice(more);
        table
    }

    /// Nächster Gong, der echt nach `now` und nach `handled_until` liegt.
    ///
    /// `handled_until` ist der zuletzt gespielte, verpasste oder ausgesetzte Gong.
    /// So kommt kein Termin doppelt und ein ausgesetzter wird übersprungen.
    pub fn next(&self, offset: Ticks, now: Ticks, handled_until: Ticks) -> Option<Occurrence> {
        self.occurrences(offset, now.max(handled_until), 7).into_iter().next()
    }

    /// Die nächsten `count` Termine nach `after` (für die Auswahl bei „Ausnahme hinzufügen“).
    pub fn upcoming(&self, offset: Ticks, after: Ticks, count: usize) -> Vec<Occurrence> {
        let mut list = self.occurrences(offset, after, 7 * 8);
        list.truncate(count);
        list
    }

    /// Alle Termine nach `after`: wöchentliche der nächsten `days` Tage ohne die
    /// ausgefallenen, plus alle zusätzlichen. Sortiert.
    fn occurrences(&self, offset: Ticks, after: Ticks, days: i64) -> Vec<Occurrence> {
        let first_day = start_of_day(after) / DAY;
        // Abgesagt ist ein Termin, wenn eine Ausnahme ihn ausfallen lässt. Eine
        // „Verschiebung“ auf dieselbe Zeit (skip == add) ändert nichts.
        let skipped = |d: &Dated| self.changes.iter().any(|c| c.skip == Some(*d) && c.add != Some(*d));
        // Ein Tag Reserve: Bei Beginn kurz nach Mitternacht liegt der Gong am Vortag.
        let weekly = (first_day..=first_day + days + 1).flat_map(|day| {
            self.weekly
                .iter()
                .filter(move |w| w.weekday == weekday(day * DAY))
                .map(move |w| (Dated { day, start: w.start }, None))
        });
        let added = self.changes.iter().filter_map(|c| Some((c.add?, (!c.note.is_empty()).then(|| c.note.clone()))));
        let mut list: Vec<Occurrence> = weekly
            .chain(added)
            .filter(|(d, _)| !skipped(d))
            .map(|(d, note)| Occurrence { gong_at: d.start_at() - offset, start_at: d.start_at(), note })
            .filter(|o| o.gong_at > after)
            .collect();
        // Gleiche Zeit doppelt (z. B. Ausnahme auf einen regulären Termin): den mit Anlass behalten.
        list.sort_by_key(|o| (o.gong_at, o.note.is_none()));
        list.dedup_by_key(|o| o.gong_at);
        list
    }
}

/// Ausfall und Zusatztermin mit gleichem Anlass, höchstens 7 Tage auseinander,
/// sind eine Verschiebung (so schreibt sie der Baukasten). Nur für die Anzeige:
/// Am Zeitplan ändert das Zusammenfassen nichts.
fn pair_moves(changes: Vec<Change>) -> Vec<Change> {
    let (mut adds, skips): (Vec<Change>, Vec<Change>) = changes.into_iter().partition(|c| c.skip.is_none());
    let mut paired: Vec<Change> = skips
        .into_iter()
        .map(|mut skip| {
            let day = skip.skip.map_or(0, |d| d.day);
            let partner = adds.iter().position(|a| {
                !skip.note.is_empty() && a.note == skip.note && a.add.is_some_and(|d| (d.day - day).abs() <= 7)
            });
            if let Some(i) = partner {
                skip.add = adds.remove(i).add;
            }
            skip
        })
        .collect();
    paired.append(&mut adds);
    paired.sort_by_key(|c| c.skip.iter().chain(&c.add).map(|d| (d.day, d.start)).min());
    paired
}

/// „19:00“ für Sekunden seit Mitternacht.
pub fn format_seconds(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 3600, seconds % 3600 / 60)
}

/// „2027-04-20“ für einen Tag.
pub fn format_iso_date(day: i64) -> String {
    let (y, m, d) = date_of_day(day);
    format!("{y:04}-{m:02}-{d:02}")
}

fn string_field(object: &str, key: &str) -> Option<String> {
    let rest = after_key(object, key)?.strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_string())
}

fn bool_field(object: &str, key: &str) -> bool {
    after_key(object, key).is_some_and(|rest| rest.starts_with("true"))
}

fn after_key<'a>(object: &'a str, key: &str) -> Option<&'a str> {
    let quoted = format!("\"{key}\"");
    let rest = &object[object.find(&quoted)? + quoted.len()..];
    Some(rest.trim_start().strip_prefix(':')?.trim_start())
}

pub fn parse_weekday(code: &str) -> Option<u8> {
    WEEKDAYS.iter().position(|d| d.eq_ignore_ascii_case(code.trim())).map(|i| i as u8)
}

/// „19:00“ oder „19:00:30“ → Sekunden seit Mitternacht.
pub fn parse_time_of_day(text: &str) -> Option<u32> {
    let parts: Vec<u32> = text.trim().split(':').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let (h, m, s) = match parts[..] {
        [h, m] => (h, m, 0),
        [h, m, s] => (h, m, s),
        _ => return None,
    };
    (h < 24 && m < 60 && s < 60).then_some(h * 3600 + m * 60 + s)
}

/// „2027-04-20“ → Tag.
pub fn parse_date(text: &str) -> Option<i64> {
    let mut parts = text.trim().split('-');
    let (y, m, d) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    if parts.next().is_some() {
        return None;
    }
    day_from_date(y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{HOUR, MINUTE};

    /// Sa, 12.12.2026 00:00 lokal
    const SATURDAY: Ticks = 155_573 * DAY;
    const TWO_MIN: Ticks = 2 * MINUTE;

    fn at(day_offset: i64, h: i64, m: i64) -> Ticks {
        SATURDAY + day_offset * DAY + h * HOUR + m * MINUTE
    }

    fn table() -> Timetable {
        Timetable::parse(r#"[{"day":"Do","start":"19:00"},{ "day" : "Sa", "start": "16:00:00" }]"#)
    }

    fn next(t: &Timetable, now: Ticks) -> Option<Ticks> {
        t.next(TWO_MIN, now, 0).map(|o| o.gong_at)
    }

    #[test]
    fn parses_weekly_entries() {
        assert_eq!(table().weekly, vec![Weekly { weekday: 3, start: 68_400 }, Weekly { weekday: 5, start: 57_600 }]);
        assert_eq!(table().weekly[0].label(), "Do 19:00");
        assert!(table().changes.is_empty());
    }

    #[test]
    fn skips_broken_entries() {
        assert!(Timetable::parse("kaputt").is_empty());
        assert!(Timetable::parse("").is_empty());
        let json = r#"[{"day":"Xx","start":"18:58"},{"day":"Do","start":"25:00"},{"day":"Do"},
            {"day":"Mo","time":"18:58"},{"start":"1:2:3:4","day":"Mo"},{"date":"2027-02-30","start":"19:00"},{"day":"so","start":"09:30"}]"#;
        assert_eq!(Timetable::parse(json), Timetable { weekly: vec![Weekly { weekday: 6, start: 34_200 }], changes: vec![] });
    }

    #[test]
    fn parses_changes() {
        let t = Timetable::parse(
            r#"[{"date":"2027-04-20","start":"19:00","note":"Dienstwoche"},{"date":"2027-04-22","start":"19:00","skip": true}]"#,
        );
        let tuesday = day_from_date(2027, 4, 20).unwrap();
        assert_eq!(t.changes[0], Change { skip: None, add: Some(Dated { day: tuesday, start: 68_400 }), note: "Dienstwoche".into() });
        assert_eq!(t.changes[1].skip, Some(Dated { day: tuesday + 2, start: 68_400 }));
        assert_eq!(t.changes[1].last_day(), tuesday + 2);
        assert!(t.weekly.is_empty() && !t.is_empty());
    }

    #[test]
    fn pairs_moves_with_same_note() {
        let t = Timetable::parse(
            r#"[{"date":"2027-04-20","start":"19:00","note":"Dienstwoche"},
                {"date":"2027-04-22","start":"19:00","skip":true,"note":"Dienstwoche"},
                {"date":"2027-12-28","start":"10:00","skip":true,"note":"Kongress"}]"#,
        );
        let tuesday = day_from_date(2027, 4, 20).unwrap();
        assert_eq!(
            t.changes[0],
            Change {
                skip: Some(Dated { day: tuesday + 2, start: 68_400 }),
                add: Some(Dated { day: tuesday, start: 68_400 }),
                note: "Dienstwoche".into()
            }
        );
        assert_eq!((t.changes.len(), t.changes[1].note.as_str(), t.changes[1].add), (2, "Kongress", None));
    }

    #[test]
    fn gong_comes_before_start() {
        let t = table();
        assert_eq!(next(&t, at(0, 9, 0)), Some(at(0, 15, 58)));
        assert_eq!(next(&t, at(0, 16, 0)), Some(at(5, 18, 58))); // Do 17.12.
        assert_eq!(next(&t, at(0, 15, 58)), Some(at(5, 18, 58))); // genau jetzt zählt als vorbei
        let o = t.next(TWO_MIN, at(0, 9, 0), 0).unwrap();
        assert_eq!((o.start_at, o.note), (at(0, 16, 0), None));
        assert_eq!(t.next(3 * MINUTE, at(0, 9, 0), 0).unwrap().gong_at, at(0, 15, 57));
    }

    #[test]
    fn handled_gong_is_skipped() {
        assert_eq!(table().next(TWO_MIN, at(0, 15, 57), at(0, 15, 58)).map(|o| o.gong_at), Some(at(5, 18, 58)));
    }

    #[test]
    fn weekly_one_week_ahead() {
        let t = Timetable::parse(r#"[{"day":"Sa","start":"16:00"}]"#);
        assert_eq!(next(&t, at(0, 16, 0)), Some(at(7, 15, 58)));
    }

    #[test]
    fn moved_meeting() {
        // Dienstwoche: Di 15.12. statt Sa 19.12.
        let skip = Dated { day: SATURDAY / DAY + 7, start: 16 * 3600 };
        let add = Dated { day: SATURDAY / DAY + 3, start: 19 * 3600 };
        let t = table().with_changes(&[Change { skip: Some(skip), add: Some(add), note: "Dienstwoche".into() }]);
        let o = t.next(TWO_MIN, at(0, 17, 0), 0).unwrap();
        assert_eq!((o.gong_at, o.note.as_deref()), (at(3, 18, 58), Some("Dienstwoche")));
        assert_eq!(next(&t, at(3, 19, 0)), Some(at(5, 18, 58))); // Donnerstag bleibt
        assert_eq!(next(&t, at(5, 19, 0)), Some(at(12, 18, 58))); // Sa 19.12. fällt aus → Do 24.12.
    }

    #[test]
    fn far_away_addition_and_skip_of_wrong_time() {
        let add = Dated { day: SATURDAY / DAY + 30, start: 10 * 3600 };
        let t = Timetable { weekly: vec![], changes: vec![Change { skip: None, add: Some(add), note: String::new() }] };
        let o = t.next(TWO_MIN, at(0, 9, 0), 0).unwrap();
        assert_eq!((o.gong_at, o.note), (at(30, 9, 58), None));
        // Ausfall zu einer anderen Uhrzeit als dem Termin ändert nichts
        let wrong = Dated { day: SATURDAY / DAY, start: 15 * 3600 };
        let t = table().with_changes(&[Change { skip: Some(wrong), add: None, note: String::new() }]);
        assert_eq!(next(&t, at(0, 9, 0)), Some(at(0, 15, 58)));
    }

    #[test]
    fn added_meeting_can_be_cancelled() {
        let extra = Dated { day: SATURDAY / DAY + 3, start: 19 * 3600 };
        let add = Change { skip: None, add: Some(extra), note: "Dienstwoche".into() };
        let t = table().with_changes(std::slice::from_ref(&add));
        assert_eq!(next(&t, at(0, 17, 0)), Some(at(3, 18, 58)));
        let cancel = Change { skip: Some(extra), add: None, note: String::new() };
        let t = table().with_changes(&[add, cancel]);
        assert_eq!(next(&t, at(0, 17, 0)), Some(at(5, 18, 58)));
    }

    #[test]
    fn move_to_same_time_changes_nothing() {
        let same = Dated { day: SATURDAY / DAY + 5, start: 19 * 3600 };
        let t = table().with_changes(&[Change { skip: Some(same), add: Some(same), note: "x".into() }]);
        let o = t.next(TWO_MIN, at(0, 17, 0), 0).unwrap();
        assert_eq!((o.gong_at, o.note.as_deref()), (at(5, 18, 58), Some("x")));
    }

    #[test]
    fn crossing_midnight() {
        // Beginn 00:01 → Gong am Vortag 23:59
        let t = Timetable::parse(r#"[{"day":"So","start":"00:01"}]"#);
        assert_eq!(next(&t, at(0, 9, 0)), Some(at(0, 23, 59)));
        assert_eq!(next(&t, at(0, 23, 59)), Some(at(7, 23, 59)));
    }

    #[test]
    fn upcoming_lists_in_order() {
        let list = table().upcoming(TWO_MIN, at(0, 9, 0), 4);
        let gongs: Vec<Ticks> = list.iter().map(|o| o.gong_at).collect();
        assert_eq!(gongs, vec![at(0, 15, 58), at(5, 18, 58), at(7, 15, 58), at(12, 18, 58)]);
    }

    #[test]
    fn no_entries_no_gong() {
        assert_eq!(next(&Timetable::default(), at(0, 9, 0)), None);
    }

    #[test]
    fn date_helpers() {
        assert_eq!(parse_date("2027-04-20").map(format_iso_date).as_deref(), Some("2027-04-20"));
        assert_eq!(parse_date("2027-04"), None);
        assert_eq!(parse_date("2027-04-20-1"), None);
        assert_eq!(format_seconds(68_400), "19:00");
    }
}
