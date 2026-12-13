# dingDong

Kleine, freie Helfer rund um den Beginn und das Ende der Zusammenkunft: ein Gong kurz vor Beginn und ein Countdown für Zoom. Sommer-/Winterzeit wird automatisch berücksichtigt, die Zeiten sind einfach anpassbar.

| Teil                                                            | Ordner                               | Status                     | Wofür                                                                    |
| --------------------------------------------------------------- | ------------------------------------ | -------------------------- | ------------------------------------------------------------------------ |
| **Windows-Client**                                              | [`windows-client/`](windows-client/) | aktiv, empfohlen           | Spielt kurz vor Beginn automatisch einen Gong auf dem Saal-PC (Tray-App) |
| **Countdown** – [dingdong.tavra.de](https://dingdong.tavra.de/) | [`web/`](web/)                       | aktiv                      | Countdown und Ende-Timer zum Teilen per Bildschirmfreigabe in Zoom       |
| **Zeiten-API**                                                  | [`web/`](web/)                       | aktiv                      | `zus-zeiten.json` und `/time` für die Gong-Clients                       |
| **Pico**                                                        | [`pico/`](pico/)                     | funktionsfähig, ungepflegt | Hardware-Variante des Gongs mit Raspberry Pi Pico 2 W                    |

Gemeinsame Gong-Sounds liegen in [`audio/`](audio/).

## Windows-Client

Eine einzelne, sehr kleine EXE ohne Laufzeitumgebung, die im Infobereich läuft. Die Zeiten werden direkt am PC eingetragen oder kommen aus einer Online-Liste (z. B. GitHub-Gist, zusammengeklickt im [Zeiten-Baukasten](https://dingdong.tavra.de/baukasten.html)), samt Ausnahmen wie Dienstwoche oder Kongress. Kurz vor dem Gong erinnert ein Hinweisfenster daran, den PC-Regler am Verstärker aufzudrehen.

![dingDong Windows-Client: Hinweisfenster und Flyout](windows-client/docs/screenshots/titel-dunkel.webp)

530 KB Download, keine Installation, unter 3 MB eigener Arbeitsspeicher, im Leerlauf keine messbare CPU-Last.

[`dingdong.exe` herunterladen](https://github.com/T-Philipp/dingDong/releases/latest/download/dingdong.exe) · Screenshots, Messwerte und Details in [`windows-client/README.md`](windows-client/README.md)

> **Windows-Warnung beim ersten Start:** Windows zeigt eventuell „Der Computer wurde durch Windows geschützt“, weil die EXE nicht kostenpflichtig signiert ist. Dann auf **„Weitere Informationen“** und **„Trotzdem ausführen“** klicken. Die EXE wird von GitHub Actions direkt aus dem offenen Quellcode in diesem Repo gebaut, die [Build-Protokolle](https://github.com/T-Philipp/dingDong/actions/workflows/windows-client.yml) sind öffentlich einsehbar.

## Countdown für Zoom

Zählt bis zur nächsten vollen oder halben Stunde herunter, ohne dass Zeiten gepflegt werden müssen – daher für jede Versammlung nutzbar. Dazu ein 20-Sekunden-Ende-Timer, damit niemand vom Beenden der Zusammenkunft überrascht wird. Die Idee stammt vom JW-Timer von Luca Morreale.

Details, Endpunkte und eigenes Hosting in [`web/README.md`](web/README.md).

## Pico

Die ursprüngliche Hardware-Variante. Sie hat zuverlässig funktioniert, wird aber nicht mehr eingesetzt und nicht mehr weiterentwickelt, seit der Windows-Client sie ersetzt. Code und Bauanleitung bleiben für alle, die sie nachbauen möchten: [`pico/README.md`](pico/README.md).

## Lizenz

[GPL-3.0](LICENSE)
