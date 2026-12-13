# dingDong Pico

> **Hinweis:** Diese Hardware-Variante hat zuverlässig funktioniert, wird aber nicht mehr eingesetzt und nicht mehr weiterentwickelt. Sie wurde durch den [Windows-Client](../windows-client/) ersetzt. Code und Anleitung bleiben für alle, die sie nachbauen möchten.

Ein Raspberry Pi Pico 2 W spielt kurz vor Beginn der Zusammenkunft automatisch einen Ton ab. Zeiten und aktuelle Uhrzeit holt er sich per WLAN, Sommer-/Winterzeit wird dabei automatisch berücksichtigt.

## Hardware

- **Raspberry Pi Pico 2 W** (ca. 8 €, [Link](https://botland.de/module-und-bausatze-fur-raspberry-pi-pico-2/25727-raspberry-pi-pico-2-w-rp2350-arm-cortex-m33-cyw43439-wifi-bluetooth-5056561803975.html))
  Wichtig ist das WLAN-Modul, ohne das der Pico die Zeit nicht synchronisieren kann.
- **Audiomodul inkl. Lautsprecher** (ca. 14 €, [Link](https://botland.de/weitere-module-fur-den-raspberry-pi-pico/20096-audioerweiterung-2x-5w-lautsprecher-fur-raspberry-pi-pico-waveshare-20167-5904422351847.html))
  Wird direkt an den Pico gelötet. Für größere, volle Säle kann es sinnvoll sein, das Modul direkt an die Anlage anzuschließen.
- **Stecker** zum Verlöten der beiden Teile (ca. 0,50 €, [Link](https://botland.de/zubehor-fur-den-raspberry-pi-pico/18854-ein-satz-stecker-fur-den-gpio-des-raspberry-pi-pico-5904422328511.html))

Eine Anleitung zum Löten gibt es [bei Waveshare](https://www.waveshare.com/wiki/Pico-Audio#Hardware_Connection).

## Funktionsweise

Daten, die sich ändern können, liegen nicht auf dem Pico, sondern werden regelmäßig von einem Webserver geholt:

- **Zusammenkunftszeiten** als JSON-Datei, z. B. `https://dingdong.tavra.de/zus-zeiten.json` (altes Format mit Gongzeiten `"time"`; die Live-Datei nutzt seit Windows-Client 2.1.0 Beginnzeiten `"start"`, die der Pico nicht versteht)
- **Aktuelle lokale Zeit** über eine kleine API, z. B. `https://dingdong.tavra.de/time` (Zeitzone `Europe/Berlin`). CircuitPython kennt keine Zeitzonen; das auszulagern war der Weg mit dem geringsten Fehlerpotenzial.

Beide Endpunkte stellt der [Web-Teil](../web/) bereit. Du kannst sie gern mitnutzen oder selbst hosten.

## Einrichtung

Auf dem Pico läuft kein Betriebssystem, sondern [CircuitPython](https://circuitpython.org/).

1. CircuitPython für den [Pico 2 W](https://circuitpython.org/board/raspberry_pi_pico2_w/) herunterladen.
2. Den `BOOTSEL`-Taster gedrückt halten und den Pico per USB anschließen. Auf das neue Laufwerk die `.UF2`-Datei kopieren. Der Pico startet neu und erscheint als Laufwerk `CIRCUITPY`.
3. Den Inhalt dieses Ordners (`pico/`) auf `CIRCUITPY` kopieren ([als ZIP](https://downgit.github.io/#/home?url=https://github.com/T-Philipp/dingDong/tree/main/pico)).
4. Zusätzlich den Ordner [`audio/`](../audio/) aus dem Hauptverzeichnis als `audio/` auf `CIRCUITPY` kopieren ([als ZIP](https://downgit.github.io/#/home?url=https://github.com/T-Philipp/dingDong/tree/main/audio)).
5. `settings.toml` auf dem Pico anpassen:
   - `CIRCUITPY_WIFI_SSID` und `CIRCUITPY_WIFI_PASSWORD`: WLAN-Zugang des Saals
   - `TIME_URL`: API mit der aktuellen lokalen Zeit
   - `ZUSZEITEN_URL`: JSON mit den Zusammenkunftszeiten

Eigene Töne als `.mp3` in `audio/` ablegen; bei anderem Dateinamen den Namen in `code.py` anpassen. Einmal eingerichtet, muss man den Pico eigentlich nie wieder anfassen.
