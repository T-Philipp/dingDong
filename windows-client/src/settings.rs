//! Einstellungen aus der `settings.ini` lesen und schreiben.
//!
//! Beispiel:
//! ```ini
//! quelle=hier
//! termin=Do 19:00
//! termin=Sa 16:00
//! ausnahme=2027-04-22 19:00 > 2027-04-20 19:00 | Dienstwoche
//! ausnahme=2027-12-28 10:00 entfällt | Kongress
//! gong_vor_beginn=2
//! vorlauf=2
//! ```

use crate::schedule::{Change, Dated, Weekly, format_iso_date, format_seconds, parse_date, parse_time_of_day, parse_weekday};
use crate::clock::WEEKDAYS;

/// Obergrenze für Vorwarnung und Gong-Vorlauf in Minuten.
pub const MAX_MINUTES: u32 = 10;
/// So viele eigene Termine bzw. Ausnahmen passen ins Flyout.
pub const MAX_ENTRIES: usize = 7;

/// Woher die Zusammenkunftszeiten kommen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Noch nicht festgelegt (erster Start)
    Unset,
    /// Am PC eingetragen
    Local,
    /// JSON von einer Adresse (z. B. GitHub-Gist)
    Online,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub source: Source,
    /// Adresse der JSON (nur bei `Source::Online`)
    pub url: String,
    /// Am PC eingetragene wöchentliche Termine (nur bei `Source::Local`)
    pub meetings: Vec<Weekly>,
    /// Am PC eingetragene Ausnahmen (gelten bei beiden Quellen)
    pub changes: Vec<Change>,
    /// Minuten zwischen Gong und Beginn der Zusammenkunft
    pub gong_minutes: u32,
    /// Dateiname im Ordner `audio` neben der EXE; leer = eingebauter Gong
    pub sound: String,
    /// Minuten Vorwarnung vor dem Gong; 0 = keine
    pub lead_minutes: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            source: Source::Unset,
            url: String::new(),
            meetings: Vec::new(),
            changes: Vec::new(),
            gong_minutes: 2,
            sound: String::new(),
            lead_minutes: 2,
        }
    }
}

impl Settings {
    /// Liest `schlüssel=wert`-Zeilen. Kommentare (`#`), Leerzeilen und unbekannte Schlüssel werden ignoriert.
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        let mut source = None;
        let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
        for (key, value) in lines.filter_map(|l| l.split_once('=')) {
            let value = value.trim();
            match key.trim() {
                "quelle" => match value {
                    "hier" => source = Some(Source::Local),
                    "online" => source = Some(Source::Online),
                    _ => {}
                },
                "url" => s.url = value.into(),
                "termin" => {
                    if let Some(meeting) = parse_meeting(value) {
                        s.meetings.push(meeting);
                    }
                }
                "ausnahme" => {
                    if let Some(change) = parse_change(value) {
                        s.changes.push(change);
                    }
                }
                "gong_vor_beginn" => minutes(value, &mut s.gong_minutes),
                "sound" => s.sound = value.into(),
                "vorlauf" => minutes(value, &mut s.lead_minutes),
                _ => {}
            }
        }
        s.meetings.sort();
        s.meetings.dedup();
        s.meetings.truncate(MAX_ENTRIES);
        s.changes.truncate(MAX_ENTRIES);
        // Ältere Versionen kannten nur die Adresse: dann gilt sie weiter.
        s.source = source.unwrap_or(if s.url.is_empty() { Source::Unset } else { Source::Online });
        s
    }

    /// Erzeugt den Inhalt der `settings.ini` (mit Erklärungen für Menschen).
    pub fn to_ini(&self) -> String {
        let source = match self.source {
            Source::Unset => "",
            Source::Local => "hier",
            Source::Online => "online",
        };
        let mut ini = format!(
            "# dingDong Einstellungen (bequemer geht es über das Zahnrad im Tray-Menü)\r\n\
             # quelle          = hier (Termine unten) oder online (JSON unter url)\r\n\
             # termin          = wöchentlicher Beginn, z. B. Do 19:00 (mehrere Zeilen möglich)\r\n\
             # ausnahme        = 2027-04-22 19:00 > 2027-04-20 19:00 | Anlass   (verschoben)\r\n\
             #                   2027-12-28 10:00 entfällt | Anlass              (fällt aus)\r\n\
             # gong_vor_beginn = Minuten zwischen Gong und Beginn\r\n\
             # sound           = Dateiname im Ordner \"audio\" neben der EXE (leer = eingebauter Gong)\r\n\
             # vorlauf         = Minuten Vorwarnung vor dem Gong (0 = keine)\r\n\
             quelle={source}\r\nurl={}\r\n",
            self.url
        );
        for m in &self.meetings {
            ini += &format!("termin={}\r\n", m.label());
        }
        for c in &self.changes {
            ini += &format!("ausnahme={}\r\n", format_change(c));
        }
        ini += &format!("gong_vor_beginn={}\r\nsound={}\r\nvorlauf={}\r\n", self.gong_minutes, self.sound, self.lead_minutes);
        ini
    }

    /// Entfernt Ausnahmen, deren Tage alle vor `today` liegen. Liefert, ob sich etwas geändert hat.
    pub fn drop_past_changes(&mut self, today: i64) -> bool {
        let before = self.changes.len();
        self.changes.retain(|c| c.last_day() >= today);
        self.changes.len() != before
    }
}

fn minutes(value: &str, target: &mut u32) {
    if let Ok(m) = value.parse::<u32>() {
        *target = m.min(MAX_MINUTES);
    }
}

/// „Do 19:00“
fn parse_meeting(text: &str) -> Option<Weekly> {
    let (day, time) = text.split_once(' ')?;
    Some(Weekly { weekday: parse_weekday(day)?, start: parse_time_of_day(time)? })
}

/// „2027-04-20 19:00“
fn parse_dated(text: &str) -> Option<Dated> {
    let (date, time) = text.trim().split_once(' ')?;
    Some(Dated { day: parse_date(date)?, start: parse_time_of_day(time)? })
}

fn format_dated(d: &Dated) -> String {
    format!("{} {}", format_iso_date(d.day), format_seconds(d.start))
}

/// „A > B | Anlass“, „A entfällt | Anlass“ oder „+ B | Anlass“.
fn parse_change(text: &str) -> Option<Change> {
    let (what, note) = text.split_once('|').unwrap_or((text, ""));
    let what = what.trim();
    let (skip, add) = if let Some(added) = what.strip_prefix('+') {
        (None, Some(parse_dated(added)?))
    } else if let Some(skipped) = what.strip_suffix("entfällt") {
        (Some(parse_dated(skipped)?), None)
    } else {
        let (from, to) = what.split_once('>')?;
        (Some(parse_dated(from)?), Some(parse_dated(to)?))
    };
    Some(Change { skip, add, note: note.trim().into() })
}

fn format_change(c: &Change) -> String {
    let what = match (&c.skip, &c.add) {
        (Some(s), Some(a)) => format!("{} > {}", format_dated(s), format_dated(a)),
        (Some(s), None) => format!("{} entfällt", format_dated(s)),
        (None, Some(a)) => format!("+ {}", format_dated(a)),
        (None, None) => String::new(),
    };
    if c.note.is_empty() { what } else { format!("{what} | {}", c.note) }
}

/// Wochentag als Kürzel (für Anzeigen ohne Uhrzeit).
pub fn weekday_label(weekday: u8) -> &'static str {
    WEEKDAYS[weekday as usize % 7]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Settings {
        let tuesday = parse_date("2027-04-20").unwrap();
        Settings {
            source: Source::Local,
            url: "https://a/b?x=1".into(),
            meetings: vec![Weekly { weekday: 3, start: 68_400 }, Weekly { weekday: 5, start: 57_600 }],
            changes: vec![
                Change {
                    skip: Some(Dated { day: tuesday + 2, start: 68_400 }),
                    add: Some(Dated { day: tuesday, start: 68_400 }),
                    note: "Dienstwoche".into(),
                },
                Change { skip: Some(Dated { day: tuesday + 250, start: 36_000 }), add: None, note: String::new() },
                Change { skip: None, add: Some(Dated { day: tuesday + 1, start: 36_000 }), note: "Extra".into() },
            ],
            gong_minutes: 3,
            sound: "gong.mp3".into(),
            lead_minutes: 1,
        }
    }

    #[test]
    fn round_trip() {
        assert_eq!(Settings::parse(&sample().to_ini()), sample());
        assert!(sample().to_ini().contains("ausnahme=2027-04-22 19:00 > 2027-04-20 19:00 | Dienstwoche\r\n"));
    }

    #[test]
    fn defaults_for_empty_or_unknown() {
        assert_eq!(Settings::parse(""), Settings::default());
        assert_eq!(Settings::parse("foo=bar\n# url=x\nurl=\ntermin=Xx 9:00\nausnahme=kaputt"), Settings::default());
        assert_eq!(Settings::parse(&Settings::default().to_ini()), Settings::default());
    }

    #[test]
    fn old_settings_keep_their_url() {
        let old = "url=https://dingdong.tavra.de/zus-zeiten.json\nsound=\nvorlauf=2\n";
        let s = Settings::parse(old);
        assert_eq!((s.source, s.gong_minutes), (Source::Online, 2));
    }

    #[test]
    fn minutes_are_capped_and_validated() {
        assert_eq!(Settings::parse("vorlauf=99").lead_minutes, MAX_MINUTES);
        assert_eq!(Settings::parse("vorlauf=abc").lead_minutes, 2);
        assert_eq!(Settings::parse("vorlauf = 0").lead_minutes, 0);
        assert_eq!(Settings::parse("gong_vor_beginn=1").gong_minutes, 1);
    }

    #[test]
    fn past_changes_are_dropped() {
        let mut s = sample();
        let tuesday = parse_date("2027-04-20").unwrap();
        assert!(!s.drop_past_changes(tuesday));
        assert!(s.drop_past_changes(tuesday + 5)); // Dienstwoche und Extra vorbei
        assert_eq!(s.changes.len(), 1);
    }
}
