# Architektur des Windows-Clients

Kurzer Überblick für alle, die den Code ändern wollen, ob Mensch oder KI.

## Grundsätze

- **Ressourcenschonend:** Zwischen den Terminen schläft der Prozess. Kein Polling, höchstens ein Weckruf pro Stunde. Animiert wird nur in den 1–2 Minuten vor dem Gong.
- **Eine EXE, nichts zu installieren:** Der Gong ist eingebettet, das Tray-Symbol wird als Vektorgrafik zur Laufzeit gezeichnet, die C-Laufzeit ist statisch gelinkt.
- **Einzige Abhängigkeit:** `windows-sys`, Microsofts offizielle Deklarationen der Windows-API. Sie enthält nur Namen und Typen, keinen Code.
- **`unsafe` nur in `src/win/`:** Alles andere ist normales, sicheres Rust.
- **Bezeichner englisch, Kommentare und Texte deutsch.**

## Ordner

```
src/
├── lib.rs        Plattformunabhängiger Kern („dingdong“), läuft mit cargo test überall
├── clock.rs      Zeitrechnung (Ticks), Formatierung („Do, 18:58“, „in 2 Tagen“)
├── schedule.rs   Zeitplan: wöchentliche Termine + Ausnahmen, JSON lesen, nächsten Gong bestimmen
├── settings.rs   settings.ini lesen/schreiben (Quelle, Termine, Ausnahmen …)
├── ntp.rs        PC-Uhr per NTP prüfen
├── motion.rs     Animationen (Drehregler, Schallwellen) als reine Funktionen
├── tray_icon.rs  Tray-Glocke als Vektorgrafik, pixelgenau für jede Skalierung
├── url.rs        Adressen zerlegen, Gist-Adressen auf die neueste Fassung umschreiben
│
├── main.rs       Einstieg: ruft app::run()
├── app/          Steuerung – entscheidet, was wann passiert
│   ├── mod.rs      Start (run), korrigierte Uhrzeit (now), Design-Wechsel
│   ├── state.rs    Gesamter Zustand (App) und Zustandsautomat (Phase)
│   ├── gong.rs     Ablauf: planen → Vorwarnung → Gong → fertig; Aussetzen
│   ├── flyout.rs   Was Klicks im Flyout bewirken
│   ├── sync.rs     Zeiten laden, Uhr prüfen (Hintergrund-Threads)
│   ├── files.rs    Einstellungen, Zwischenspeicher, Sounds
│   ├── events.rs   Windows-Meldungen an die richtige Stelle leiten
│   └── log.rs      Protokoll
├── ui/           Oberfläche – zeichnet den Zustand, entscheidet nichts
│   ├── popup.rs    Hinweisfenster (Ring, Drehregler, Knöpfe)
│   ├── flyout.rs   Flyout (Willkommen, Hauptansicht, Einrichtung, Zeiten, Ausnahme) als Elementliste
│   └── theme.rs    Farben hell/dunkel, Schriften, Symbole
└── win/          Sichere Hüllen um die Windows-API (nur hier unsafe)
    ├── window.rs   Fenster, Timer, Meldungsschleife
    ├── gfx.rs      Zeichnen: GDI+ (geglättete Formen) und GDI (Text)
    ├── tray.rs, audio.rs, http.rs, clipboard.rs, registry.rs, system.rs
```

Abhängigkeiten laufen nur in eine Richtung: `app` → `ui` → `win` → Windows. Der Kern (`lib.rs` …) kennt nichts davon.

## Zustandsautomat

`app::state::Phase` beschreibt, was die App gerade tut. Es gilt immer genau ein Zustand:

```
 Idle ──(Vorwarnzeit erreicht)──▶ Warning ──(Gong-Zeitpunkt)──▶ Playing ──(Ton fertig)──▶ Idle
                                    │  └─ „Aussetzen“ ─────────────────────────────────▶ Idle
                                    └─ Probelauf endet ──▶ Notice ──(5 s)──▶ Idle
                                                 Fehler beim Abspielen ──▶ Notice (bis „Schließen“)
```

`Warning` trägt die Details: Gong-Zeitpunkt, ob „Regler ist oben“ bestätigt wurde, ob es ein Probelauf ist und ob die Kompaktanzeige aufgeklappt wurde. Was das Hinweisfenster daraus macht (`ui::popup::Mode`: kompakt, Vorwarnung, „Schon aufgedreht?“, bereit …), ergibt sich allein aus `Phase` und der Uhrzeit.

## Zeitplan

Gespeichert wird immer der **Beginn** der Zusammenkunft, der Gong kommt `gong_vor_beginn` Minuten vorher (Standard 2).

- **Quelle** (`settings::Source`): `Local` = Termine aus der settings.ini (`termin=Do 19:00`), `Online` = JSON von `url` (zwischengespeichert in `zeiten.json`), `Unset` = erster Start, das Flyout zeigt die Begrüßung.
- **Ausnahmen** (`schedule::Change`): fällt aus (`skip`), zusätzlich (`add`) oder beides = verschoben. Sie kommen aus der Online-Liste und/oder der settings.ini (`ausnahme=…`); `gong::timetable` legt beides zusammen. Vergangene Ausnahmen in der settings.ini räumt `reschedule` weg.
- `schedule::Timetable::next` liefert den nächsten Termin (`Occurrence`: Gong, Beginn, Anlass).

## Ein Gong von A bis Z

1. **Start** (`app::run`): Fenster anlegen, Tray-Symbol zeigen, Zeiten aus dem Zwischenspeicher lesen, im Hintergrund neu laden (`sync::fetch_times`) und die Uhr prüfen (`sync::check_clock`).
2. **Planen** (`gong::reschedule`): Nächsten Termin bestimmen (`Timetable::next` über `gong::timetable`). Timer `Schedule` bis zum Beginn der Vorwarnung stellen, höchstens 1 Stunde, dann wird neu gerechnet.
3. **Vorwarnung** (`gong::start_warning`): `Phase::Warning`, Hinweisfenster zeigen, Timer `Countdown` (sekündlich), `Gong` (exakt) und `Animation` (~30 Bilder/s) starten.
4. **Gong** (`gong::ring`): Datei über MCI abspielen, `Phase::Playing`.
5. **Fertig** (`gong::on_playback_finished`): Windows meldet das Ende, das Fenster schließt sofort, zurück zu `Idle` und neu planen.

Standby, Zeitumstellung und NTP-Korrekturen landen in `gong::on_clock_changed`. Ist der Gong-Zeitpunkt dabei verstrichen, gilt er als verpasst und wird nicht nachgeholt.

## Zeit

Alle Zeitpunkte sind `clock::Ticks` (100 ns seit 01.01.1601, lokale Wanduhrzeit). `app::now()` liefert die PC-Uhr plus die per NTP gemessene Abweichung. Der Gong kommt also auch dann pünktlich, wenn die PC-Uhr falsch geht.

## Wo ändere ich was?

| Ich will … | Datei |
|---|---|
| Texte im Hinweisfenster | `ui/popup.rs` (`draw`) |
| eine neue Zeile in der Einrichtung | `ui/flyout.rs` (`setup_view`) + neue `Action` + Behandlung in `app/flyout.rs` (`on_action`) |
| Farben | `ui/theme.rs` |
| Aussehen des Tray-Symbols | `tray_icon.rs` (Vorschau: `assets/tray-icon.svg`) |
| Ablauf/Zeitpunkte | `app/gong.rs` |
| neue Einstellung in der settings.ini | `settings.rs` (+ Test) |
| Format der Online-Liste | `schedule.rs` (`Timetable::parse`) und im Web `web/src/timetable.ts` (Baukasten), beide mit Tests |
| eine weitere Windows-Funktion | Hülle in `win/` schreiben, Feature in `Cargo.toml` ergänzen |

## Testen

- `cargo test`: Kern (Zeitrechnung, Zeiten, Einstellungen, NTP, Icons, Animationen). Läuft auf jedem Betriebssystem.
- `cargo clippy --all-targets -- -D warnings`: muss ohne Warnung durchlaufen (der Release-Workflow prüft das).
- Oberfläche und Ablauf werden auf einem Windows-Runner von GitHub Actions per Screenshot und End-to-End-Test geprüft (Skripte in `ci/`).
