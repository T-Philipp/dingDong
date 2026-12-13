//! Zeitrechnung und Zeitformatierung.
//!
//! Zeitpunkte sind „Ticks“: 100-Nanosekunden-Schritte seit dem 01.01.1601,
//! genau wie Windows' FILETIME. Gerechnet wird mit der lokalen Wanduhrzeit
//! (ohne Zeitzone), weil auch die Zusammenkunftszeiten lokale Uhrzeiten sind.
//! Sommer- und Winterzeit stimmen dadurch automatisch.
//!
//! Der 01.01.1601 war ein Montag, deshalb ergibt sich der Wochentag direkt aus
//! der Zahl der vergangenen Tage.

/// Zeitpunkt oder Zeitspanne in 100-ns-Schritten.
pub type Ticks = i64;

pub const SECOND: Ticks = 10_000_000;
pub const MINUTE: Ticks = 60 * SECOND;
pub const HOUR: Ticks = 60 * MINUTE;
pub const DAY: Ticks = 24 * HOUR;

/// Abstand zwischen 01.01.1601 und 01.01.1970 (Unix-Zeit) in Ticks.
pub const UNIX_EPOCH: Ticks = 11_644_473_600 * SECOND;

/// Wochentagskürzel, Index 0 = Montag.
pub const WEEKDAYS: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];

/// Wochentag eines Zeitpunkts, 0 = Montag … 6 = Sonntag.
pub fn weekday(t: Ticks) -> u8 {
    (t.div_euclid(DAY) % 7) as u8
}

/// Beginn des Tages (00:00), in dem `t` liegt.
pub fn start_of_day(t: Ticks) -> Ticks {
    t.div_euclid(DAY) * DAY
}

/// Restzeit als Countdown, z. B. „1:47“. Aufgerundet, damit bei „0:00“ wirklich der Gong kommt.
pub fn format_countdown(remaining: Ticks) -> String {
    let secs = (remaining.max(0) + SECOND - 1) / SECOND;
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// Uhrzeit, z. B. „18:58“.
pub fn format_time(t: Ticks) -> String {
    let secs = t.rem_euclid(DAY) / SECOND;
    format!("{:02}:{:02}", secs / 3600, secs % 3600 / 60)
}

/// Wochentag und Uhrzeit, z. B. „Do, 18:58“.
pub fn format_day_time(t: Ticks) -> String {
    format!("{}, {}", WEEKDAYS[weekday(t) as usize], format_time(t))
}

/// Abstand in Worten, z. B. „in 2 Tagen, 9 Std“, „in 3 Std 12 Min“, „gleich“.
pub fn format_until(delta: Ticks) -> String {
    let secs = delta.max(0) / SECOND;
    let (days, hours, mins) = (secs / 86_400, secs % 86_400 / 3600, secs % 3600 / 60);
    match (days, hours, mins) {
        (1, h, _) => format!("in 1 Tag, {h} Std"),
        (d, h, _) if d > 1 => format!("in {d} Tagen, {h} Std"),
        (_, h, m) if h > 0 => format!("in {h} Std {m} Min"),
        (_, _, m) if m > 0 => format!("in {m} Min"),
        _ => "gleich".into(),
    }
}

/// Tag (Tage seit 01.01.1601) zu einem Kalenderdatum; `None` bei ungültigem Datum.
pub fn day_from_date(year: i64, month: u32, day: u32) -> Option<i64> {
    let valid = (1601..=9999).contains(&year) && (1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month);
    valid.then(|| days_from_civil(year, month, day) + UNIX_EPOCH / DAY)
}

/// Kalenderdatum eines Tages (Tage seit 01.01.1601).
pub fn date_of_day(day: i64) -> (i64, u32, u32) {
    civil_from_days(day - UNIX_EPOCH / DAY)
}

/// Kurzdatum mit Wochentag, z. B. „Di 20.04.“.
pub fn format_date(t: Ticks) -> String {
    let (_, m, d) = date_of_day(t.div_euclid(DAY));
    format!("{} {d:02}.{m:02}.", WEEKDAYS[weekday(t) as usize])
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Tage seit 01.01.1970 zu einem Kalenderdatum (Gegenstück zu `civil_from_days`).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Datum und Uhrzeit für das Log, z. B. „2026-12-13 06:24:01“.
pub fn format_timestamp(t: Ticks) -> String {
    let days = t.div_euclid(DAY) - UNIX_EPOCH / DAY; // Tage seit 01.01.1970
    let (y, m, d) = civil_from_days(days);
    let secs = t.rem_euclid(DAY) / SECOND;
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", secs / 3600, secs % 3600 / 60, secs % 60)
}

/// Kalenderdatum aus Tagen seit 01.01.1970 (Algorithmus von Howard Hinnant).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sa, 12.12.2026 00:00 lokal
    pub const SATURDAY: Ticks = 155_573 * DAY;

    #[test]
    fn weekday_counts_from_monday_1601() {
        assert_eq!(weekday(0), 0);
        assert_eq!(weekday(SATURDAY), 5);
        assert_eq!(weekday(SATURDAY + DAY), 6);
        assert_eq!(weekday(SATURDAY + 2 * DAY), 0);
    }

    #[test]
    fn countdown_rounds_up() {
        assert_eq!(format_countdown(107 * SECOND), "1:47");
        assert_eq!(format_countdown(SECOND / 2), "0:01");
        assert_eq!(format_countdown(0), "0:00");
        assert_eq!(format_countdown(-5), "0:00");
        assert_eq!(format_countdown(10 * MINUTE), "10:00");
    }

    #[test]
    fn times_and_days() {
        let t = SATURDAY + 15 * HOUR + 58 * MINUTE;
        assert_eq!(format_time(t), "15:58");
        assert_eq!(format_day_time(t), "Sa, 15:58");
        assert_eq!(start_of_day(t), SATURDAY);
    }

    #[test]
    fn until_in_words() {
        assert_eq!(format_until(2 * DAY + 9 * HOUR), "in 2 Tagen, 9 Std");
        assert_eq!(format_until(DAY + HOUR), "in 1 Tag, 1 Std");
        assert_eq!(format_until(3 * HOUR + 12 * MINUTE), "in 3 Std 12 Min");
        assert_eq!(format_until(12 * MINUTE), "in 12 Min");
        assert_eq!(format_until(30 * SECOND), "gleich");
        assert_eq!(format_until(-DAY), "gleich");
    }

    #[test]
    fn timestamp_is_calendar_date() {
        assert_eq!(format_timestamp(SATURDAY + 6 * HOUR + 24 * MINUTE + SECOND), "2026-12-12 06:24:01");
        assert_eq!(format_timestamp(UNIX_EPOCH), "1970-01-01 00:00:00");
        assert_eq!(format_timestamp(155_653 * DAY), "2027-03-02 00:00:00"); // nach dem 28.02.2027
        assert_eq!(format_timestamp(UNIX_EPOCH + 11_017 * DAY), "2000-03-01 00:00:00"); // Schaltjahr 2000
    }

    #[test]
    fn dates_round_trip() {
        assert_eq!(day_from_date(2026, 12, 12), Some(SATURDAY / DAY));
        assert_eq!(day_from_date(1601, 1, 1), Some(0));
        let tuesday = day_from_date(2027, 4, 20).unwrap();
        assert_eq!(weekday(tuesday * DAY), 1);
        assert_eq!(format_date(tuesday * DAY + 19 * HOUR), "Di 20.04.");
        for day in [0, 140_000, 155_573, 158_000, 160_000] {
            let (y, m, d) = date_of_day(day);
            assert_eq!(day_from_date(y, m, d), Some(day));
        }
        assert_eq!(day_from_date(2027, 2, 29), None);
        assert_eq!(day_from_date(2028, 2, 29).map(date_of_day), Some((2028, 2, 29)));
        assert_eq!(day_from_date(2027, 13, 1), None);
        assert_eq!(day_from_date(2027, 4, 31), None);
        assert_eq!(day_from_date(99_999_999, 1, 1), None);
        assert_eq!(day_from_date(1600, 12, 31), None);
    }
}
