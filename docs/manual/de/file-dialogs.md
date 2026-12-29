# Dateidialoge

Wenn Arkha nach einem Ordner oder einem Bild fragt (bei „Kopieren nach“, für ein Lesezeichen, für ein Symbol …), tut es das mit einem kleinen Arkha-Fenster. Andere Programme können dasselbe zum Öffnen und Speichern verwenden.

## Für andere Programme

Haken Sie **Einstellungen → Verhalten → Andere Programme → Dateidialoge anderer Programme sind die von Arkha** an. Das ist zunächst aus; nehmen Sie den Haken weg, kommt der Dialog zurück, den Sie vorher hatten.

Es gilt für Programme, die ihre Dateidialoge vom Desktop bekommen, über `xdg-desktop-portal`: Firefox (ab Version 149; davor setzen Sie `widget.use-xdg-desktop-portal.file-picker` in `about:config` auf `1`), Flatpak-Programme und viele neuere. Programme mit einem eigenen Dialog behalten ihn: Das lässt sich von außen nicht ändern.

Beim An- und Ausschalten startet das Portal des Desktops neu. Offene Dateidialoge anderer Programme werden geschlossen, und Bildschirmfreigaben enden.

## Wählen

- **Doppelklicken** Sie auf eine Datei, oder wählen Sie sie aus und drücken Sie die <kbd>Eingabetaste</kbd>, um sie zu nehmen. Sie wird dabei nie geöffnet oder ausgeführt. Ein Doppelklick auf einen Ordner geht hinein.
- Wenn mehrere Dateien möglich sind, wählen Sie sie mit <kbd>Strg</kbd> und <kbd>Umschalt</kbd> aus.
- Wird ein Ordner gesucht, nimmt **Wählen** den ausgewählten oder, wenn keiner ausgewählt ist, den, in dem Sie sind. Dateien sind grau.
- Die Liste unten links, falls es eine gibt, bestimmt, welche Arten von Dateien angezeigt werden.
- <kbd>Esc</kbd> bricht ab.

**Zuletzt benutzt**, ganz oben in der Seitenleiste, zeigt die zuletzt benutzten Dateien.

Tippen Sie `/` oder `~`, oder drücken Sie <kbd>Strg</kbd>+<kbd>L</kbd>, um einen Pfad einzugeben. Die Lupe (<kbd>Strg</kbd>+<kbd>F</kbd>) sucht hier und in den Unterordnern. Der Knopf neben den Ansichten (<kbd>F11</kbd>) zeigt den Infobereich: Bild und Details der ausgewählten Datei, in den Ordnern, in denen Sie ihn einschalten. Im Menü rechts finden Sie verborgene Dateien, die Spalten der Liste, Lesezeichen, Server und **In Arkha öffnen**.

Wählen lassen sich nur Dateien, die andere Programme erreichen. Auf Netzwerkorten braucht es dafür den Ordner, den GVfs für sie anlegt (unter Debian und Ubuntu das Paket `gvfs-fuse`).

## Speichern

Geben Sie unten den Namen ein, oder klicken Sie auf eine Datei, um ihren Namen zu übernehmen. Gibt es schon eine Datei dieses Namens, werden Sie gefragt, ob sie ersetzt werden soll; mit **Behalten** können Sie einen anderen eingeben.

Speichert ein Programm mehrere Dateien auf einmal, wählen Sie nur den Ordner. Eine Datei, deren Name dort vergeben ist, bekommt eine Nummer: Ersetzt wird nichts.

> Größe, Ansicht und Spalten des Fensters werden für das nächste Mal aufbewahrt, ebenso für jeden Ordner die Sortierung und ob er den Infobereich zeigt, getrennt von denen in Arkha: Ein Ordner kann hier nach Datum und in Arkha nach Namen sortiert sein.
