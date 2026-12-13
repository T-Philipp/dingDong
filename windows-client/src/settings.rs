//! Einstellungen aus der `settings.ini` lesen und schreiben.

/// Standardquelle der Zusammenkunftszeiten.
pub const DEFAULT_URL: &str = "https://dingdong.tavra.de/zus-zeiten.json";

/// Zulässige Vorwarnzeiten in Minuten (0 = keine Vorwarnung).
pub const MAX_LEAD_MINUTES: u32 = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Adresse der JSON mit den Zusammenkunftszeiten
    pub url: String,
    /// Dateiname im Ordner `audio` neben der EXE; leer = eingebauter Gong
    pub sound: String,
    /// Minuten Vorwarnung vor dem Gong; 0 = keine
    pub lead_minutes: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { url: DEFAULT_URL.into(), sound: String::new(), lead_minutes: 2 }
    }
}

impl Settings {
    /// Liest `schlüssel=wert`-Zeilen. Kommentare (`#`), Leerzeilen und unbekannte Schlüssel werden ignoriert.
    pub fn parse(text: &str) -> Settings {
        let mut settings = Settings::default();
        let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
        for (key, value) in lines.filter_map(|l| l.split_once('=')) {
            let value = value.trim();
            match key.trim() {
                "url" if !value.is_empty() => settings.url = value.into(),
                "sound" => settings.sound = value.into(),
                "vorlauf" => {
                    if let Ok(minutes) = value.parse::<u32>() {
                        settings.lead_minutes = minutes.min(MAX_LEAD_MINUTES);
                    }
                }
                _ => {}
            }
        }
        settings
    }

    /// Erzeugt den Inhalt der `settings.ini` (mit Erklärungen für Menschen).
    pub fn to_ini(&self) -> String {
        format!(
            "# dingDong Einstellungen\r\n\
             # url     = Adresse der JSON mit den Zusammenkunftszeiten\r\n\
             # sound   = Dateiname im Ordner \"audio\" neben der EXE (leer = eingebauter Gong)\r\n\
             # vorlauf = Minuten Vorwarnung vor dem Gong (0 = keine)\r\n\
             url={}\r\nsound={}\r\nvorlauf={}\r\n",
            self.url, self.sound, self.lead_minutes
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let s = Settings { url: "https://a/b?x=1".into(), sound: "gong.mp3".into(), lead_minutes: 1 };
        assert_eq!(Settings::parse(&s.to_ini()), s);
    }

    #[test]
    fn defaults_for_empty_or_unknown() {
        assert_eq!(Settings::parse(""), Settings::default());
        assert_eq!(Settings::parse("foo=bar\n# url=x\nurl="), Settings::default());
    }

    #[test]
    fn lead_is_capped_and_validated() {
        assert_eq!(Settings::parse("vorlauf=99").lead_minutes, MAX_LEAD_MINUTES);
        assert_eq!(Settings::parse("vorlauf=abc").lead_minutes, 2);
        assert_eq!(Settings::parse("vorlauf = 0").lead_minutes, 0);
    }
}
