# dingDong Windows-Client

Kleine Tray-App, die vor den Zusammenkünften pünktlich einen Gong abspielt und den Bediener vorher freundlich daran erinnert, den PC-Regler am Verstärker aufzudrehen.

![Hinweisfenster und Flyout im dunklen Design](docs/screenshots/titel-dunkel.webp)

**[dingdong.exe herunterladen](https://github.com/T-Philipp/dingDong/releases/latest/download/dingdong.exe)**: eine einzige Datei, keine Installation, für Windows 10 und 11.

> **Windows-Warnung beim ersten Start:** Windows zeigt eventuell „Der Computer wurde durch Windows geschützt“, weil die EXE nicht kostenpflichtig signiert ist. Dann auf **„Weitere Informationen“** und **„Trotzdem ausführen“** klicken. Die EXE wird von GitHub Actions direkt aus dem offenen Quellcode in diesem Repo gebaut, die [Build-Protokolle](https://github.com/T-Philipp/dingDong/actions/workflows/windows-client.yml) sind öffentlich einsehbar.

### Sicherheit: Was steckt in der EXE?

- **Offener Quellcode, öffentlich gebaut:** Die EXE entsteht ausschließlich in GitHub Actions aus genau diesem Repo. Niemand lädt sie von Hand hoch.
- **Von GitHub signierter Herkunftsnachweis:** Zu jedem Release gibt es eine [Attestation](https://github.com/T-Philipp/dingDong/attestations), die belegt, aus welchem Commit und mit welchem Workflow die Datei gebaut wurde. Prüfen mit der [GitHub CLI](https://cli.github.com/): `gh attestation verify dingdong.exe -R T-Philipp/dingDong`
- **Prüfsummen:** `SHA256SUMS.txt` im Release. Unter Windows vergleichen mit `Get-FileHash dingdong.exe`.
- **Keine Rechte nötig:** keine Installation, keine Administratorrechte, kein Dienst. dingDong schreibt nur in den eigenen Ordner `%APPDATA%\dingDong` (Einstellungen, Log, Zwischenspeicher) und in den eigenen Autostart-Eintrag. Einzige Ausnahme: „Sound-Ordner öffnen“ legt auf Wunsch den Ordner `audio` neben der EXE an.
- **Wenig Netzwerk:** nur die Zeitabfrage (NTP) und, falls eingestellt, die eigene Online-Liste. Keine Telemetrie, keine Werbung, keine Updates im Hintergrund.
- **Eine einzige Abhängigkeit:** [`windows-sys`](https://crates.io/crates/windows-sys) von Microsoft, die reinen Windows-Schnittstellen.

## Auf einen Blick

- **Läutet von selbst:** Ihr tragt einmal ein, wann eure Zusammenkünfte beginnen. Der Gong kommt 2 Minuten vorher (einstellbar). Sommer- und Winterzeit sind berücksichtigt.
- **Ausnahmen ohne Umstellen:** Dienstwoche, Kongress oder ein verschobener Termin werden mit Datum eingetragen und erledigen sich danach von selbst.
- **Am PC oder online:** Die Zeiten stehen entweder direkt am Saal-PC oder in einer Online-Liste (z. B. ein kostenloser GitHub-Gist), die ihr von zu Hause aus ändert.
- **Erinnert vorher:** 1 oder 2 Minuten vor dem Gong erscheint ein Hinweisfenster mit Countdown und Drehregler. Es erscheint auf dem Bediener-Bildschirm, nie auf dem Beamer, und nimmt keinem anderen Programm den Fokus weg.
- **Pünktlich:** Die PC-Uhr wird täglich per NTP geprüft. Geht sie falsch, gleicht dingDong das aus.
- **Einfach für alle:** Ein Klick auf die Glocke zeigt den nächsten Gong. Mit „Aussetzen“ wird ein Termin kurzfristig übersprungen. Alles Technische liegt hinter dem Zahnrad.
- **Sparsam:** unter 3 MB eigener Arbeitsspeicher, im Leerlauf keine messbare CPU-Last (Zahlen unten).

## So sieht es aus

![Animation: Der Drehregler zeigt, dass der PC-Regler aufgedreht werden soll](docs/screenshots/vorwarnung.webp)

| | |
|---|---|
| ![Vorwarnung](docs/screenshots/vorwarnung-dunkel.webp)<br>**Vorwarnung:** Der Ring zählt herunter, der Drehregler zeigt, was zu tun ist. | ![Schon aufgedreht?](docs/screenshots/aufgedreht-dunkel.webp)<br>**Schon aufgedreht?** 30 Sekunden vorher, falls noch niemand bestätigt hat. |
| ![Bereit, kompakt](docs/screenshots/kompakt-dunkel.webp)<br>**Bestätigt:** Das Fenster schrumpft zu einer kleinen Anzeige. | ![Bereit](docs/screenshots/bereit-dunkel.webp)<br>**Gleich geht es los:** die letzten 30 Sekunden. |
| ![Gong läuft](docs/screenshots/gong-dunkel.webp)<br>**Gong läuft:** Danach verschwindet das Fenster sofort. | ![Tray-Symbol](docs/screenshots/tray.png)<br>**Tray-Symbol:** ruhig und klingelnd, für dunkle und helle Taskleisten. |

![Flyout: Hauptansicht und Einrichtung](docs/screenshots/flyout-dunkel.webp)

![Zeiten am PC, Ausnahme eintragen, Online-Liste](docs/screenshots/zeiten-dunkel.webp)

Im hellen Windows-Design:

![Hinweisfenster und Flyout im hellen Design](docs/screenshots/titel-hell.webp)

## Ressourcenverbrauch

| | dingDong 2.1.0 |
|---|---|
| Eigener Arbeitsspeicher (privat) | 1,9 MB im Leerlauf, 2,5 MB während der Vorwarnung |
| Arbeitsspeicher inklusive geteilter Windows-Bibliotheken | 12–13 MB |
| CPU im Leerlauf | 0 ms in 60 s gemessen; zwischen den Terminen schläft der Prozess |
| CPU während der Vorwarnung (1–2 Minuten pro Gong) | 0,6–1,2 s in 30 s, etwa 2–4 % eines Prozessorkerns (schwankt mit dem Testrechner, 2.0.0 liegt gleichauf) |
| Netzwerk | eine NTP-Abfrage am Tag, bei Online-Liste dazu eine kleine JSON alle 6 Stunden |
| Download | 570 KB (davon 157 KB eingebauter Gong) |

Gemessen mit [`ci/measure.ps1`](ci/measure.ps1) auf einem Windows-Rechner von GitHub Actions (Windows Server 2025, virtuelle Maschine). Auf einem normalen PC sind die Werte ähnlich oder geringer.

## Zeiten einrichten

Beim ersten Start fragt dingDong, woher die Zeiten kommen sollen:

![Begrüßung beim ersten Start](docs/screenshots/willkommen-dunkel.webp)

**Hier am PC eintragen** ist am einfachsten: Wochentag und Beginn per Klick oder Mausrad einstellen, eine Tastatur braucht es nicht. Ändern geht dann aber nur am Saal-PC.

**Online-Liste verwenden**, wenn ihr Zeiten von zu Hause aus ändern wollt:

1. Im [Zeiten-Baukasten](https://dingdong.tavra.de/baukasten/) Termine und Ausnahmen zusammenklicken und das Ergebnis kopieren. Die Seite speichert nichts.
2. Auf [gist.github.com](https://gist.github.com/) (kostenloses GitHub-Konto) einen „secret gist“ mit dem Dateinamen `zeiten.json` anlegen und das Ergebnis einfügen.
3. Die Adresse der Gist-Seite kopieren und am Saal-PC unter Zahnrad › **Zeiten und Ausnahmen** › **Online** › **Adresse aus Zwischenablage einfügen** übernehmen. dingDong macht daraus selbst die Adresse, die immer die neueste Fassung liefert.

Änderungen am Gist kommen beim Start, alle 6 Stunden und über „Jetzt neu laden“ am Saal-PC an. GitHub braucht dafür manchmal ein paar Minuten. Ausnahmen lassen sich zusätzlich auch am PC eintragen, z. B. wenn kurzfristig jemand im Saal reagieren muss.

Die Liste ist eine kleine JSON. Gespeichert wird der **Beginn** der Zusammenkunft. Eine Verschiebung sind zwei Einträge: Der alte Termin fällt aus (`"skip": true`), der neue kommt dazu.

```json
[
  { "day": "Do", "start": "19:00" },
  { "day": "Sa", "start": "16:00" },
  { "date": "2027-04-20", "start": "19:00", "note": "Dienstwoche" },
  { "date": "2027-04-22", "start": "19:00", "skip": true, "note": "Dienstwoche" }
]
```

## Bedienung

Ein Klick (links oder rechts) auf die Glocke im Infobereich öffnet das Flyout. Ein Klick daneben oder Esc schließt es.

- **Hauptansicht:** nächster Gong mit Restzeit und Beginn, die wöchentlichen Termine, **Jetzt abspielen** und **Aussetzen**. Aussetzen überspringt den nächsten Termin, „Doch läuten“ nimmt es zurück. Ist der nächste Termin eine Ausnahme, steht der Anlass dabei. Unten zeigt die Statuszeile, ob die Zeiten aktuell sind.
- **Einrichtung (Zahnrad):** Zeiten und Ausnahmen (Quelle, Termine, Gong vor Beginn 1/2/3 Min, Ausnahmen), Vorwarnung (1 Min, 2 Min, aus), Sound (eingebauter Gong `Schulgong-freundlich.mp3` oder MP3/WAV aus dem Ordner `audio` neben der EXE), Mit Windows starten (wird beim ersten Start automatisch eingeschaltet), Probelauf, `settings.ini`, Sound-Ordner, Log und Beenden mit Rückfrage.
- **Ausnahme hinzufügen:** kommenden Termin wählen, dann **Verschieben** (neuer Tag und Beginn) oder **Fällt aus**, dazu der Anlass. Vergangene Ausnahmen räumt dingDong selbst weg.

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

- `settings.ini`: `quelle` (hier/online), `url`, `termin`, `ausnahme`, `gong_vor_beginn`, `sound`, `vorlauf`, mit Erklärungen in der Datei. Änderungen übernimmt die App ohne Neustart.
- `zeiten.json`: zuletzt geladene Online-Liste. Damit funktioniert die App auch ohne Internet.
- `dingdong.log`: kurzes Protokoll, wird ab 128 KB geleert.

Eine Online-Liste wird beim Start, alle 6 Stunden, nach dem Aufwachen aus dem Standby und auf Wunsch neu geladen. Die PC-Uhr wird einmal täglich per NTP geprüft. Weicht sie ab, gleicht die App das intern aus und läutet trotzdem pünktlich. Die Zeiten gelten in der Zeitzone des PCs, Sommer- und Winterzeit eingeschlossen.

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

**Prüfung auf echtem Windows:** Jeder Push auf einen anderen Branch als `main` startet den Workflow „Windows-Client Prüfung“: Tests, Clippy, Build, Speicher- und CPU-Messung, Screenshots und ein End-to-End-Test mit einem echten Termin. Die Ergebnisse liegen danach unter `refs/ci/output`:

```sh
git fetch origin refs/ci/output && git checkout FETCH_HEAD
```

**README-Bilder neu erzeugen** (passiert in der Prüfung automatisch, Ergebnis unter `docs/` im Ergebnis-Stand):

```powershell
dingdong.exe --screenshots raw
python docs/compose.py raw docs/screenshots   # braucht Pillow
```

**Tests und Codeprüfung** (laufen auf jedem OS, der Release-Workflow prüft beides vor dem Build):

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

## Deinstallation

Im Menü „Mit Windows starten“ abhaken, „Beenden“ wählen und anschließend die EXE und `%AppData%\dingDong` löschen.
