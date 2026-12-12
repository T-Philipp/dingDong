//! Reine Logik ohne Windows-Abhängigkeiten – unter jedem OS testbar:
//! `rustc --edition 2024 --test src/logic.rs -o /tmp/t && /tmp/t`
//!
//! Zeitbasis: "naive" lokale FILETIME-Ticks (100 ns seit 1601-01-01, Wanduhrzeit
//! ohne Zeitzone). Der 01.01.1601 war ein Montag, daher ergibt sich der Wochentag
//! direkt aus den Ticks. Die Zusammenkunftszeiten sind lokale Uhrzeiten, also ist
//! Sommer-/Winterzeit automatisch richtig.

pub const TPS: i64 = 10_000_000; // Ticks pro Sekunde
pub const DAY: i64 = 86_400 * TPS;

pub const DEFAULT_URL: &str = "https://dingdong.tavra.de/zus-zeiten.json";
const DAY_CODES: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot {
    pub dow: u8,   // 0 = Montag … 6 = Sonntag
    pub secs: u32, // Sekunden seit Mitternacht
}

/// Wochentag eines Zeitpunkts, 0 = Montag.
pub fn weekday(t: i64) -> u8 {
    (t.div_euclid(DAY) % 7) as u8
}

/// Nächster Termin, der echt nach `now` und nach `after` (zuletzt behandelter Gong) liegt.
pub fn next_occurrence(slots: &[Slot], now: i64, after: i64) -> Option<i64> {
    let threshold = now.max(after);
    let today = threshold.div_euclid(DAY) * DAY;
    let mut best: Option<i64> = None;
    for d in 0..=7 {
        let day = today + d * DAY;
        let dow = weekday(day);
        for s in slots.iter().filter(|s| s.dow == dow) {
            let t = day + s.secs as i64 * TPS;
            if t > threshold && best.is_none_or(|b| t < b) {
                best = Some(t);
            }
        }
    }
    best
}

/// Liest `[{"day":"Do","time":"18:58:00"}, …]`. Bewusst minimal statt JSON-Bibliothek.
pub fn parse_times(json: &str) -> Vec<Slot> {
    let mut out = Vec::new();
    for chunk in json.split('{').skip(1) {
        let obj = chunk.split('}').next().unwrap_or("");
        if let (Some(d), Some(t)) = (json_str(obj, "day"), json_str(obj, "time"))
            && let (Some(dow), Some(secs)) = (day_code(&d), parse_hms(&t))
        {
            out.push(Slot { dow, secs });
        }
    }
    out.sort();
    out.dedup();
    out
}

fn json_str(obj: &str, key: &str) -> Option<String> {
    let k = format!("\"{key}\"");
    let rest = &obj[obj.find(&k)? + k.len()..];
    let rest = rest.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_string())
}

fn day_code(s: &str) -> Option<u8> {
    DAY_CODES.iter().position(|d| d.eq_ignore_ascii_case(s.trim())).map(|i| i as u8)
}

fn parse_hms(s: &str) -> Option<u32> {
    let p: Vec<&str> = s.trim().split(':').collect();
    if p.len() < 2 || p.len() > 3 {
        return None;
    }
    let h: u32 = p[0].parse().ok()?;
    let m: u32 = p[1].parse().ok()?;
    let sec: u32 = if p.len() == 3 { p[2].parse().ok()? } else { 0 };
    (h < 24 && m < 60 && sec < 60).then_some(h * 3600 + m * 60 + sec)
}

/// "1:47" – aufgerundet, damit bei 0:00 wirklich der Gong kommt.
pub fn fmt_countdown(remaining: i64) -> String {
    let s = (remaining.max(0) + TPS - 1) / TPS;
    format!("{}:{:02}", s / 60, s % 60)
}

pub fn fmt_hm(t: i64) -> String {
    let s = t.rem_euclid(DAY) / TPS;
    format!("{:02}:{:02}", s / 3600, s % 3600 / 60)
}

pub fn fmt_day_hm(t: i64) -> String {
    format!("{}, {}", DAY_CODES[weekday(t) as usize], fmt_hm(t))
}

pub fn fmt_slot(s: &Slot) -> String {
    format!("{} {:02}:{:02}", DAY_CODES[s.dow as usize], s.secs / 3600, s.secs % 3600 / 60)
}

/// Ausführlich für das Flyout: "in 2 Tagen, 9 Std", "in 1 Tag, 3 Std", "in 12 Min"
pub fn fmt_until_long(delta: i64) -> String {
    let s = delta.max(0) / TPS;
    let (d, h, m) = (s / 86_400, s % 86_400 / 3600, s % 3600 / 60);
    match (d, h, m) {
        (1, h, _) => format!("in 1 Tag, {h} Std"),
        (d, h, _) if d > 1 => format!("in {d} Tagen, {h} Std"),
        (_, h, m) if h > 0 => format!("in {h} Std {m} Min"),
        (_, _, m) if m > 0 => format!("in {m} Min"),
        _ => "gleich".into(),
    }
}

/// Stellung des Drehreglers in der Vorwarnung: 0 % → 40 % in Grad (−135° = 0 %, +135° = 100 %).
/// `phase` läuft 0..1 über einen Animationszyklus: kurz Pause, dann sanft hochdrehen, dann halten.
pub fn knob_angle(phase: f64) -> f64 {
    let (from, to) = (-135.0, -135.0 + 0.40 * 270.0);
    let t = ((phase.rem_euclid(1.0) - 0.15) / 0.40).clamp(0.0, 1.0);
    let ease = t * t * (3.0 - 2.0 * t);
    from + (to - from) * ease
}

/// (https?, Host, Port, Pfad)
pub fn split_url(url: &str) -> Option<(bool, String, u16, String)> {
    let u = url.trim();
    let (secure, rest) = if let Some(r) = u.strip_prefix("https://") {
        (true, r)
    } else {
        (false, u.strip_prefix("http://")?)
    };
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (hostport, if secure { 443 } else { 80 }),
    };
    (!host.is_empty()).then(|| (secure, host.to_string(), port, path.to_string()))
}

/// Wählt aus einer .ico-Datei das kleinste Bild ≥ `want` Pixel (sonst das größte).
pub fn ico_pick(b: &[u8], want: u32) -> Option<&[u8]> {
    let u16le = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let u32le = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    if b.len() < 6 || u16le(2) != 1 {
        return None;
    }
    let mut best: Option<(u32, usize, usize)> = None;
    for i in 0..u16le(4) as usize {
        let e = 6 + i * 16;
        if e + 16 > b.len() {
            break;
        }
        let w = if b[e] == 0 { 256 } else { b[e] as u32 };
        let (len, off) = (u32le(e + 8) as usize, u32le(e + 12) as usize);
        if off + len > b.len() {
            continue;
        }
        let better = match best {
            None => true,
            Some((bw, _, _)) if bw >= want => w >= want && w < bw,
            Some((bw, _, _)) => w > bw,
        };
        if better {
            best = Some((w, off, len));
        }
    }
    best.map(|(_, o, l)| &b[o..o + l])
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub url: String,
    pub sound: String, // Dateiname im audio-Ordner, leer = eingebauter Gong
    pub lead_min: u32, // Vorwarnung in Minuten, 0 = aus
}

impl Default for Settings {
    fn default() -> Self {
        Settings { url: DEFAULT_URL.into(), sound: String::new(), lead_min: 2 }
    }
}

pub fn parse_settings(s: &str) -> Settings {
    let mut st = Settings::default();
    for line in s.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            match k.trim() {
                "url" if !v.is_empty() => st.url = v.into(),
                "sound" => st.sound = v.into(),
                "vorlauf" => {
                    if let Ok(n) = v.parse::<u32>() {
                        st.lead_min = n.min(10)
                    }
                }
                _ => {}
            }
        }
    }
    st
}

pub fn serialize_settings(s: &Settings) -> String {
    format!(
        "# dingDong Einstellungen\r\n\
         # url     = Adresse der JSON mit den Zusammenkunftszeiten\r\n\
         # sound   = Dateiname im Ordner \"audio\" neben der EXE (leer = eingebauter Gong)\r\n\
         # vorlauf = Minuten Vorwarnung vor dem Gong (0 = keine)\r\n\
         url={}\r\nsound={}\r\nvorlauf={}\r\n",
        s.url, s.sound, s.lead_min
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // Sa, 12.12.2026 00:00 lokal
    const SAT: i64 = 155_573 * DAY;
    fn at(day_off: i64, h: i64, m: i64) -> i64 {
        SAT + day_off * DAY + (h * 3600 + m * 60) * TPS
    }
    fn slots() -> Vec<Slot> {
        parse_times(r#"[{"day":"Do","time":"18:58:00"},{ "day" : "Sa", "time": "15:58" }]"#)
    }

    #[test]
    fn weekday_from_epoch() {
        assert_eq!(weekday(0), 0); // 01.01.1601 Montag
        assert_eq!(weekday(SAT), 5);
    }

    #[test]
    fn parses_times() {
        assert_eq!(slots(), vec![Slot { dow: 3, secs: 68280 }, Slot { dow: 5, secs: 57480 }]);
        assert!(parse_times("kaputt").is_empty());
        assert!(parse_times(r#"[{"day":"Xx","time":"18:58"},{"day":"Do","time":"25:00"}]"#).is_empty());
    }

    #[test]
    fn next_same_day_and_wrap() {
        let s = slots();
        assert_eq!(next_occurrence(&s, at(0, 9, 0), 0), Some(at(0, 15, 58)));
        assert_eq!(next_occurrence(&s, at(0, 16, 0), 0), Some(at(5, 18, 58))); // Do 17.12.
        // exakt zum Gongzeitpunkt zählt als vorbei
        assert_eq!(next_occurrence(&s, at(0, 15, 58), 0), Some(at(5, 18, 58)));
        // bereits behandelter Gong wird übersprungen
        assert_eq!(next_occurrence(&s, at(0, 15, 57), at(0, 15, 58)), Some(at(5, 18, 58)));
        assert_eq!(next_occurrence(&[], at(0, 9, 0), 0), None);
    }

    #[test]
    fn single_weekly_slot_one_week_ahead() {
        let s = parse_times(r#"[{"day":"Sa","time":"15:58"}]"#);
        assert_eq!(next_occurrence(&s, at(0, 16, 0), 0), Some(at(7, 15, 58)));
    }

    #[test]
    fn formats() {
        assert_eq!(fmt_countdown(107 * TPS), "1:47");
        assert_eq!(fmt_countdown(TPS / 2), "0:01");
        assert_eq!(fmt_countdown(-5), "0:00");
        assert_eq!(fmt_day_hm(at(0, 15, 58)), "Sa, 15:58");
        assert_eq!(fmt_until_long(3 * 3600 * TPS + 12 * 60 * TPS), "in 3 Std 12 Min");
        assert_eq!(fmt_until_long(30 * TPS), "gleich");
        assert_eq!(fmt_until_long(DAY * 2 + 9 * 3600 * TPS), "in 2 Tagen, 9 Std");
        assert_eq!(fmt_until_long(DAY + 3600 * TPS), "in 1 Tag, 1 Std");
        assert_eq!(fmt_until_long(12 * 60 * TPS), "in 12 Min");
    }

    #[test]
    fn knob_goes_to_40_percent() {
        assert_eq!(knob_angle(0.0), -135.0);
        assert!((knob_angle(0.8) - -27.0).abs() < 1e-9); // 40 % von 270°
        assert!(knob_angle(0.3) > -135.0 && knob_angle(0.3) < -27.0);
    }

    #[test]
    fn urls() {
        assert_eq!(
            split_url("https://dingdong.tavra.de/zus-zeiten.json"),
            Some((true, "dingdong.tavra.de".into(), 443, "/zus-zeiten.json".into()))
        );
        assert_eq!(split_url("http://192.168.1.5:8080"), Some((false, "192.168.1.5".into(), 8080, "/".into())));
        assert_eq!(split_url("ftp://x"), None);
    }

    #[test]
    fn settings_roundtrip() {
        let s = Settings { url: "https://a/b?x=1".into(), sound: "gong.mp3".into(), lead_min: 1 };
        assert_eq!(parse_settings(&serialize_settings(&s)), s);
        assert_eq!(parse_settings(""), Settings::default());
        assert_eq!(parse_settings("vorlauf=99").lead_min, 10);
    }
}
