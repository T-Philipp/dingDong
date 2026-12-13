# dingDong Windows-Client

Kleine Tray-App, die zu den Zeiten aus der `zus-zeiten.json` einen Gong abspielt. Kurz vorher erscheint ein Hinweisfenster, das den Bediener daran erinnert, den PC-Regler am Verstärker hochzudrehen.

- Rust mit nur einer Abhängigkeit: `windows-sys`, Microsofts offizielle Windows-API-Deklarationen (kein Laufzeitcode)
- Aufbau und „wo ändere ich was?“: [ARCHITEKTUR.md](ARCHITEKTUR.md)
- eine einzelne EXE ohne Installation, ohne .NET und ohne Visual-C++-Redistributable
- Der Prozess schläft zwischen den Terminen komplett: kein Polling, höchstens ein Weckruf pro Stunde

## Bedienung

Ein Klick (links oder rechts) auf die Glocke im Infobereich öffnet das Flyout. Ein Klick daneben oder Esc schließt es.

- **Hauptansicht:** nächster Gong mit Restzeit, alle Zeiten, **Jetzt abspielen** und **Aussetzen**. Aussetzen überspringt den nächsten Termin, z. B. bei Kongress oder Kreisaufseherbesuch. „Doch läuten“ nimmt es zurück. Unten zeigt die Statuszeile, ob die Zeiten aktuell sind.
- **Einrichtung (Zahnrad):** Vorwarnung (1 Min, 2 Min, aus), Sound (eingebauter Gong `Schulgong-freundlich.mp3` oder MP3/WAV aus dem Ordner `audio` neben der EXE), Mit Windows starten (wird beim ersten Start automatisch eingeschaltet), Probelauf, Zeiten aktualisieren, `settings.ini`, Sound-Ordner, Log und Beenden mit Rückfrage.

Das Tray-Icon passt sich an helle und dunkle Taskleisten an. Während der Vorwarnung wird daraus eine klingelnde Glocke in Akzentfarbe.

### Ablauf vor dem Gong

1. Zur eingestellten Vorwarnzeit erscheint unten rechts auf dem **Hauptmonitor** ein Fenster mit Countdown-Ring und einem animierten Drehregler. Der Beamer bleibt unberührt, und das Fenster nimmt keiner anderen Anwendung den Fokus weg.
2. **„Regler ist oben“** verkleinert es zu einer kleinen Anzeige. Ein Klick darauf klappt es wieder auf.
3. Ohne Bestätigung färbt es sich 30 Sekunden vorher gelb („Schon aufgedreht?“).
4. Dann spielt der Gong, und das Fenster verschwindet, sobald er fertig ist.
5. **„Aussetzen“** überspringt nur diesen einen Termin.

War der PC zum Gong-Zeitpunkt aus oder im Standby, wird nichts nachgeholt. `dingdong.exe --test` startet sofort einen 45-Sekunden-Probelauf ohne Gong.

## Dateien

Alles liegt unter `%AppData%\dingDong\`:

- `settings.ini`: `url`, `sound`, `vorlauf`. Änderungen übernimmt die App ohne Neustart.
- `zeiten.json`: letzte erfolgreich geladene Zeiten. Damit funktioniert die App auch ohne Internet.
- `dingdong.log`: kurzes Protokoll, wird ab 128 KB geleert.

Die Zeiten werden alle 6 Stunden, nach dem Aufwachen aus dem Standby und auf Wunsch aktualisiert. Die PC-Uhr wird einmal täglich per NTP geprüft. Weicht sie ab, gleicht die App das intern aus und läutet trotzdem pünktlich. Die Zeiten gelten in der Zeitzone des PCs, Sommer- und Winterzeit eingeschlossen.

## Bauen

**GitHub Actions:** Jeder Push auf `main`, der `windows-client/**` oder `audio/**` berührt, baut die EXE und aktualisiert das Release `v<version>` (Version aus `Cargo.toml`). Am Release hängen `dingdong.exe` einzeln und `dingdong-win.zip` mit `audio`-Ordner. Eine Version mit Bindestrich (z. B. `2.0.0-rc.1`) erscheint als Vorabversion.

**Unter Linux (z. B. CachyOS) mit mingw-w64:**

```sh
paru -S mingw-w64-gcc   # liefert auch dlltool, das windows-sys zum Linken braucht
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
# → target/x86_64-pc-windows-gnu/release/dingdong.exe
```

**Unter Windows:**

```powershell
cargo build --release
```

**Tests und Codeprüfung** (laufen auf jedem OS, der Release-Workflow prüft beides vor dem Build):

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

## Deinstallation

Im Menü „Mit Windows starten“ abhaken, „Beenden“ wählen und anschließend die EXE und `%AppData%\dingDong` löschen.
