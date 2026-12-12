# Nachbau und Dokumentation

Ziel war eine kostengünstige und freie, unabhängige Lösung, automatisch kurz vor Beginn der Zusammenkunft einen Ton abzuspielen.

Änderungen an der Sommer-/Winterzeit sollten automatisch berücksichtigt werden, die Zusammenkunfts-Zeiten sollten möglichst einfach und flexibel einstellbar sein.
Anhand dieser Dokumentation sollte es möglich sein, das Projekt nachzubauen und für eigene Zwecke anzupassen.

## Hardware

Für den Nachbau nötige Geräte sind:

- Raspberry Pi Pico 2 W
  - Wichtig ist hier vor allem das WiFi-Modul, da der Pico 2 W sonst nicht in der Lage ist, die Zeit zu synchronisieren.
  - Preis: ca. 8€
  - [Link](https://botland.de/module-und-bausatze-fur-raspberry-pi-pico-2/25727-raspberry-pi-pico-2-w-rp2350-arm-cortex-m33-cyw43439-wifi-bluetooth-5056561803975.html)
- Audiomodul inkl. Lautsprecher
  - Wird direkt an den Raspberry Pi Pico gelötet
  - Preis: ca. 14€
  - Die Lautsprecher sind eventuell zu leise für größere, volle Säle - hier kann es Sinn machen, das Audiomodul direkt an die Anlage anzuschließen
  - [Link](https://botland.de/weitere-module-fur-den-raspberry-pi-pico/20096-audioerweiterung-2x-5w-lautsprecher-fur-raspberry-pi-pico-waveshare-20167-5904422351847.html)
- Stecker
  - Damit man die beiden Teile miteinander verlöten kann
  - Preis: ca. 0,50€
  - [Link](https://botland.de/zubehor-fur-den-raspberry-pi-pico/18854-ein-satz-stecker-fur-den-gpio-des-raspberry-pi-pico-5904422328511.html)

Eine Anleitung zum Löten der beiden Teile gibt es [hier](https://www.waveshare.com/wiki/Pico-Audio#Hardware_Connection).

## Software

### Übersicht

Daten, die sich häufig ändern können, werden nicht auf dem `Pico` gespeichert, sondern auf einem Webserver. Der Pico synchronisiert sich regelmäßig mit diesem Server und holt sich die aktuellen Daten.

Der Pico holt vom `Webserver` folgende Daten:

- Zusammenkunftszeiten
  - Diese liegen in Form einer JSON-Datei irgendwo öffentlich über das WWW abrufbar
- Aktuelle, lokale Zeit
  - Diese wird über eine API abgerufen
  - CircuitPython (die kleine Scriptsprache des `Pi Pico`) ist nicht umfangreich. Dieses Script auszulagern war der Weg mit dem geringsten Fehlerpotenzial.
  - Eine solche API muss nicht selbst zur Verfügung gestellt werden. Wenn man möchte und in der Zeitzone "Europe/Berlin" lebt, kann man gern meine API unter `https://dingdong.tavra.de/time` nutzen

Auf dem `Pico` selbst liegen folgende Daten, die angepasst werden müssen:

- WLAN-Einwahldaten (des Königreichssaals)
- URL zu der JSON mit den Zusammenkunftszeiten
- (optional) URL zu der API, die die aktuelle Zeit liefert

Das muss nur in der Datei `settings.toml` angepasst werden.

Sämtliche Codes, inkl. Beispielen und der Konfiguration für beide Plattformen, liegen in diesem Repository und können nach Belieben angepasst werden.

Hinweis: Zusätzlich zur Pico-Variante gibt es eine leichte Windows-Alternative unter `windows-client` (Tray-App), die die MP3 zu den gleichen Zeiten automatisch auf einem Windows‑PC abspielt. Sie eignet sich, wenn kein Pico eingesetzt werden soll.

### Windows (Alternative zur Pico‑Variante)

Statt des Pico kann auch ein Windows‑PC den Gong abspielen, etwa der Medien‑PC im Saal. Der Client unter `windows-client` ist eine einzelne, sehr kleine EXE (Rust, ohne Laufzeitumgebung), die im Infobereich läuft. Kurz vor dem Gong zeigt er dem Bediener ein Hinweisfenster mit Countdown: „Bitte jetzt den PC‑Regler am Verstärker hochdrehen.“

1. [`dingdong.exe` herunterladen](https://github.com/T-Philipp/dingDong/releases/latest/download/dingdong.exe) (oder `dingdong-win.zip` mit zusätzlichen Sounds).
2. `dingdong.exe` starten. Das Glocken‑Icon erscheint im Infobereich.
3. Im Menü „Mit Windows starten“ anhaken.
4. Mit „Vorwarnung testen (ohne Gong)“ prüfen, ob das Hinweisfenster auf dem richtigen Bildschirm erscheint.

Standardmäßig lädt der Client die Zeiten von `https://dingdong.tavra.de/zus-zeiten.json`. Eine eigene URL trägst du unter „Einstellungen bearbeiten…“ ein. Bedienung, Dateien und Build‑Anleitung stehen in [`windows-client/README.md`](windows-client/README.md).

### Pico

Auf dem Pico läuft kein vollständiges Betriebssystem (wie z.B. das `Raspberry Pi OS` seines großen Bruders). Wir entwickeln direkt darauf mit einer kleinen Sprache namens `CircuitPython` (C oder MicroPython wäre auch möglich).

Hat man ihn einmal mit den nötigen Daten konfiguriert, sollte man ihn eigentlich nie wieder anfassen müssen.

#### Installation und Einrichtung

1. Lade dir die aktuelle Version von CircuitPython von der [offiziellen Seite](https://circuitpython.org/board/raspberry_pi_pico2_w/) herunter.
2. Halte den `BOOTSEL`-Taster gedrückt, während du den Pico über Micro-USB mit dem PC verbindest. Es öffnet sich ein neues Laufwerk, auf das du die heruntergeladene .UF2-Datei kopieren musst.
3. Daraufhin wird der Pico geflasht und neu gestartet und du kannst ihn über die `CIRCUITPY`-Partition wie ein normales Laufwerk ansprechen - dieses Laufwerk sollte sich als neuer Ordner automatisch öffnen.

#### Code anpassen und auf den Pico kopieren

1. Kopiere den Inhalt des Ordners `pico` auf die `CIRCUITPY`-Partition.
   - Über [diesen Link](https://downgit.github.io/#/home?url=https://github.com/T-Philipp/dingDong/pico/) kannst du den Inhalt des Ordners als ZIP herunterladen.
2. Öffne dort die Datei `settings.toml` in einem beliebigen Texteditor und passe die Werte an:
   - `CIRCUITPY_WIFI_SSID` und `CIRCUITPY_WIFI_PASSWORD` enthalten die WLAN-Zugangsdaten deines Saals.
   - `TIME_URL` zeigt auf den API-Endpunkt mit der aktuellen, lokalen Zeit (siehe unten).
   - `ZUSZEITEN_URL` zeigt auf die URL der JSON-Datei mit den Zusammenkunftszeiten (siehe unten).
3. Eine eigene .mp3-Datei kann im Ordner `audio` abgelegt werden. Falls deren Dateiname anders ist, musst du in der `code.py` den Dateinamen anpassen.

### Countdown für Zoom

Unter [dingdong.tavra.de](https://dingdong.tavra.de/) läuft ein Countdown, der bei Zoom-Zusammenkünften per Bildschirmfreigabe gezeigt werden kann, während die Teilnehmer noch stummgeschaltet sind. Die Idee stammt vom JW-Timer von Luca Morreale, dessen Hintergrundbild hier auch verwendet wird.

- Zählt automatisch bis zur nächsten vollen oder halben Stunde herunter. Es müssen keine Zeiten gepflegt werden, daher kann ihn jede Versammlung nutzen. Für Sonderfälle lässt sich im Menü eine feste Beginnzeit einstellen.
- Die Uhrzeit kommt vom Server (per NTP gestellt), nicht von der PC-Uhr des Hosts. Die Abweichung der PC-Uhr steht im Menü.
- Bei 0:00 blendet die Anzeige sanft aus; zwei Minuten später startet der Countdown für die nächste halbe Stunde. Die letzte Minute wird nur dezent hervorgehoben.
- **Ende-Timer:** 20 Sekunden Vorwarnung, bevor der Host die Zusammenkunft beendet, damit niemand überrascht wird.
- **Tastenkürzel:** `F` Vollbild, `E` Ende-Timer, `S` Start-Countdown. So muss das Menü während der Freigabe nicht geöffnet werden.
- Zahnrad-Menü oben rechts (nur bei Mausbewegung sichtbar, im Vollbild nie): Hintergrund, Kartenstil, Schrift, Akzentfarben, Lichtflächen. Die Auswahl bleibt im Browser gespeichert und lässt sich als Link teilen, z. B. `?bg=alpen&card=glass&font=elegant&accent=abend&lights=1` (optional `&start=19:15`).

Bildnachweise stehen in [`CREDITS.md`](CREDITS.md).

### Webserver

Die Webseite ist eine statische Seite (Vite + TypeScript, ohne Framework). Vercel baut sie bei jedem Push automatisch. Zusätzlich gibt es zwei Endpunkte:

| URL                | Zweck                                                                                                  |
| ------------------ | ------------------------------------------------------------------------------------------------------ |
| `/zus-zeiten.json` | Zusammenkunftszeiten für den Pico und den Windows-Client (statische Datei unter `public/`)             |
| `/time`            | Aktuelle Zeit in `Europe/Berlin` für den Pico (abhängigkeitsfreie Vercel-Funktion unter `api/time.ts`) |

#### Setup

1. Erstelle einen Fork dieses Repositories.
2. Erstelle einen Account bei Vercel und verknüpfe deinen GitHub-Account.
3. Wähle das Repository aus, das du gerade geforkt hast, und wähle einen Namen aus (`XYZ`).

Danach sollte unter `XYZ.vercel.app` der Countdown laufen, `https://XYZ.vercel.app/time` die aktuelle Zeit und `https://XYZ.vercel.app/zus-zeiten.json` die Zusammenkunftszeiten liefern.

#### Zusammenkunftszeiten anpassen

Ändere dafür einfach den Inhalt der Datei `public/zus-zeiten.json` in deinem Fork. Nach dem Commit baut Vercel automatisch neu.

#### Andere Zeitzone

Lebst du nicht in der Zeitzone `Europe/Berlin`, passe die Konstante `TZ` in `api/time.ts` an. Der Countdown nutzt die Zeitzone des Rechners, auf dem er läuft, und die Uhrzeit vom Server.

#### Lokal entwickeln

```sh
npm install
npm run dev     # Entwicklungsserver
npm run check   # Typprüfung, Tests und Produktions-Build
```

Bewusst schlank gehalten: TypeScript im Strict-Modus, Vitest für die Zeitlogik, Prettier für die Formatierung. Auf ESLint wird verzichtet, solange `typescript-eslint` TypeScript 7 nicht unterstützt.
