## Neu in 2.1.0

- **Zeiten am PC oder online:** Beim ersten Start fragt dingDong, woher die Zeiten kommen. Entweder direkt am Saal-PC eintragen (per Klick oder Mausrad, ohne Tastatur) oder eine Online-Liste verwenden, z. B. einen kostenlosen GitHub-Gist.
- **Beginn statt Gongzeit:** Eingetragen wird der Beginn der Zusammenkunft. Der Gong kommt 1, 2 oder 3 Minuten vorher (Standard 2).
- **Ausnahmen:** Termine verschieben oder ausfallen lassen, z. B. Dienstwoche oder Kongress. Ausnahmen gehen am PC und in der Online-Liste und erledigen sich nach dem Datum von selbst.
- **Zeiten-Baukasten:** Auf [dingdong.tavra.de/baukasten/](https://dingdong.tavra.de/baukasten/) wird die Online-Liste zusammengeklickt. Die Seite speichert nichts.
- Läuft eine Vorwarnung und der Termin wird geändert oder abgesagt, endet die Vorwarnung sofort.

## Umstieg von 2.0.x

- Die EXE einfach ersetzen. Eine vorhandene Adresse in der `settings.ini` gilt weiter als Online-Liste.
- **Neues Listenformat:** Die Online-Liste enthält jetzt den Beginn (`"start": "19:00"`) statt der Gongzeit (`"time"`). 2.0.x versteht das neue Format nicht und läutet dann nach den zuletzt gespeicherten Zeiten weiter. Format und Beispiel stehen in der [README](https://github.com/T-Philipp/dingDong/tree/main/windows-client#zeiten-einrichten).

## Download

`dingdong.exe` reicht. `dingdong-win.zip` enthält zusätzlich den Ordner `audio` mit weiteren Gong-Sounds.

**Echtheit prüfen:** `SHA256SUMS.txt` enthält die Prüfsummen. Dazu gibt es einen von GitHub signierten Herkunftsnachweis, der belegt, dass die Dateien von GitHub Actions aus diesem Repo gebaut wurden: `gh attestation verify dingdong.exe -R T-Philipp/dingDong`

Windows zeigt beim ersten Start eventuell „Der Computer wurde durch Windows geschützt“, weil die EXE nicht kostenpflichtig signiert ist. Dann auf **„Weitere Informationen“** und **„Trotzdem ausführen“** klicken. Die EXE wird von GitHub Actions direkt aus dem Quellcode in diesem Repo gebaut.
