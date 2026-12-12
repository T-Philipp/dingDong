# dingDong Windows-Client

Kleine Tray-App, die zu den Zeiten aus der `zus-zeiten.json` einen Gong abspielt. Kurz vorher erscheint ein Hinweisfenster, das den Bediener daran erinnert, den PC-Regler am Verstärker hochzudrehen.

- Rust ohne Crates, nur Windows-eigene APIs (siehe `src/ffi.rs`)
- eine einzelne EXE ohne Installation, ohne .NET und ohne Visual-C++-Redistributable
- Der Prozess schläft zwischen den Terminen komplett: kein Polling, höchstens ein Weckruf pro Stunde

## Bedienung

Ein Klick (links oder rechts) auf das Glocken-Icon im Infobereich öffnet das Menü:

| Eintrag | Funktion |
|---|---|
| Nächster Gong | Wochentag, Uhrzeit, Restzeit |
| Gong jetzt abspielen / stoppen | manuelle Wiedergabe |
| Vorwarnung testen (ohne Gong) | 45-Sekunden-Probelauf des Hinweisfensters (auch per `dingdong.exe --test`) |
| Zeiten | geladene Zeiten, Stand, Jetzt aktualisieren |
| Sound | eingebauter Gong oder MP3/WAV aus dem Ordner `audio` neben der EXE |
| Vorwarnung | 1 Minute, 2 Minuten (Standard) oder keine |
| Mit Windows starten | Autostart über `HKCU\…\Run` |
| Einstellungen bearbeiten… | öffnet die `settings.ini` (Zeiten-URL usw.) |

### Ablauf vor dem Gong

1. Zur eingestellten Vorwarnzeit erscheint unten rechts auf dem **Hauptmonitor** ein Fenster mit Countdown. Der Beamer bleibt unberührt, und das Fenster nimmt keiner anderen Anwendung den Fokus weg.
2. **„Regler ist oben“** verkleinert es zu einer kleinen Anzeige. Ein Klick darauf klappt es wieder auf.
3. Ohne Bestätigung färbt es sich 30 Sekunden vorher gelb.
4. Danach spielt der Gong, mit Stopp-Button. Anschließend erinnert das Fenster daran, den Regler wieder herunterzudrehen, und schließt sich nach 10 Sekunden.
5. **„Diesmal aussetzen“** überspringt nur diesen einen Termin.

War der PC zum Gong-Zeitpunkt aus oder im Standby, wird nichts nachgeholt.

## Dateien

Alles liegt unter `%AppData%\dingDong\`:

- `settings.ini`: `url`, `sound`, `vorlauf`. Änderungen übernimmt die App ohne Neustart.
- `zeiten.json`: letzte erfolgreich geladene Zeiten. Damit funktioniert die App auch ohne Internet.
- `dingdong.log`: kurzes Protokoll, wird ab 128 KB geleert.

Die Zeiten werden alle 6 Stunden, nach dem Aufwachen aus dem Standby und auf Wunsch aktualisiert. Die PC-Uhr wird einmal täglich per NTP geprüft. Weicht sie ab, gleicht die App das intern aus und läutet trotzdem pünktlich. Die Zeiten gelten in der Zeitzone des PCs, Sommer- und Winterzeit eingeschlossen.

## Bauen

**GitHub Actions:** Jeder Push auf `main`, der `windows-client/**` berührt, baut die EXE und aktualisiert das Release `v<version>` (Version aus `Cargo.toml`). Am Release hängen `dingdong.exe` einzeln und `dingdong-win.zip` mit `audio`-Ordner. Eine Version mit Bindestrich (z. B. `2.0.0-rc.1`) erscheint als Vorabversion.

**Unter Linux (z. B. CachyOS) mit mingw-w64:**

```sh
paru -S mingw-w64-gcc
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
# → target/x86_64-pc-windows-gnu/release/dingdong.exe
```

**Unter Windows:**

```powershell
cargo build --release
```

**Logik-Tests (laufen auf jedem OS):**

```sh
rustc --edition 2024 --test src/logic.rs -o /tmp/dingdong-test && /tmp/dingdong-test
```

## Deinstallation

Im Menü „Mit Windows starten“ abhaken, „Beenden“ wählen und anschließend die EXE und `%AppData%\dingDong` löschen.
