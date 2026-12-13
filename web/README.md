# dingDong Web: Countdown und Zeiten-API

Läuft unter [dingdong.tavra.de](https://dingdong.tavra.de/): ein Countdown, der bei Zoom-Zusammenkünften per Bildschirmfreigabe gezeigt werden kann, während die Teilnehmer noch stummgeschaltet sind. Dazu die Endpunkte für die Gong-Clients.

## Countdown

- Zählt automatisch bis zur nächsten vollen oder halben Stunde herunter. Es müssen keine Zeiten gepflegt werden, daher kann ihn jede Versammlung nutzen. Für Sonderfälle lässt sich im Menü eine feste Beginnzeit einstellen.
- Die Uhrzeit kommt vom Server (per NTP gestellt), nicht von der PC-Uhr des Hosts. Die Abweichung der PC-Uhr steht im Menü.
- Balken und Ring zeigen die letzten fünf Minuten. Bei 0:00 blendet die Anzeige sanft aus; zwei Minuten später startet der Countdown für die nächste halbe Stunde.
- **Ende-Timer:** 20 Sekunden Vorwarnung, bevor der Host die Zusammenkunft beendet.
- **Tastenkürzel:** `F` Vollbild, `E` Ende-Timer, `S` Start-Countdown. So muss das Menü während der Freigabe nicht geöffnet werden.
- **Zahnrad-Menü** oben rechts (nur bei Mausbewegung sichtbar, im Vollbild nie): Hintergrund, Kartenstil, Schrift, Akzentfarben, Lichtflächen. Die Auswahl bleibt im Browser gespeichert und lässt sich als Link teilen, z. B. `?bg=alpen&card=glass&font=elegant&accent=abend&lights=1` (optional `&start=19:15`).

Die Idee stammt vom JW-Timer von Luca Morreale, dessen Hintergrundbild hier auch verwendet wird. Bildnachweise stehen in [`CREDITS.md`](CREDITS.md).

## Endpunkte

| URL                | Zweck                                                                      | Datei                    |
| ------------------ | -------------------------------------------------------------------------- | ------------------------ |
| `/zus-zeiten.json` | Zusammenkunftszeiten für den Windows-Client (ab 2.1.0, Beginnzeiten)       | `public/zus-zeiten.json` |
| `/baukasten/`      | Zeiten-Baukasten: Online-Liste für den Windows-Client zusammenklicken      | `baukasten/index.html`   |
| `/time`            | Aktuelle Zeit in `Europe/Berlin` für den Pico (gleiches Format wie bisher) | `api/time.ts`            |
| `/api/now`         | Serverzeit in Millisekunden für den Zeitabgleich des Countdowns            | `api/now.ts`             |

Alles ist statisch bzw. eine abhängigkeitsfreie Vercel-Funktion – es gibt keinen eigenen Server.

## Selbst hosten

1. Repository forken.
2. Bei Vercel ein Projekt aus dem Fork anlegen und als **Root Directory** `web` eintragen.
3. Unter `https://XYZ.vercel.app` läuft dann der Countdown, `/time` und `/zus-zeiten.json` liefern Zeit und Zusammenkunftszeiten.

**Zeiten anpassen:** `public/zus-zeiten.json` ändern und committen, Vercel baut automatisch neu. Das Format beschreibt die [README des Windows-Clients](../windows-client/README.md#zeiten-einrichten). Ohne eigenes Hosting geht es einfacher mit einem GitHub-Gist und dem Zeiten-Baukasten.

Der archivierte Pico versteht nur das alte Format mit Gongzeiten (`"time"`), nicht die Beginnzeiten (`"start"`).

**Andere Zeitzone:** Konstante `TZ` in `api/time.ts` anpassen. Der Countdown selbst nutzt die Zeitzone des Rechners, auf dem er läuft.

## Entwickeln

```sh
cd web
# Node.js 26 (LTS) oder neuer
npm install
npm run dev     # Entwicklungsserver
npm run check   # Typprüfung, Tests und Produktions-Build
```

Vite + TypeScript (Strict-Modus) ohne Framework, Vitest für Zeitlogik und Einstellungen, Prettier für die Formatierung. Auf ESLint wird verzichtet, solange `typescript-eslint` TypeScript 7 nicht unterstützt. Jeder Push, der `web/` berührt, wird per GitHub Action geprüft.
