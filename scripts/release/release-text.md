# Deutsch

Mausgesten für Windows 11. Eine Setup-Datei für x64 und ARM64, ohne Administratorrechte.

**Installieren:** `Gesto-Setup-@VERSION@.exe` herunterladen und starten. Gesto ist nicht signiert, deshalb kann Windows warnen (SmartScreen). Stammt die Datei von dieser Seite, „Weitere Informationen“ und dann „Trotzdem ausführen“ wählen. Alle Schritte stehen in der [Anleitung (englisch)](https://github.com/paulp143/Gesto-Windows/blob/v@VERSION@/docs/installation.md).

**Prüfstand:** Auf ARM64 von Hand geprüft, auf x64 bisher nur automatisch getestet. Rückmeldungen zu x64 sind sehr willkommen: [Issue anlegen](https://github.com/paulp143/Gesto-Windows/issues/new).

**Bekannte Einschränkungen**
- In Fenstern, die als Administrator laufen, lösen Gesten nichts aus.
- Ziehen mit der rechten Maustaste geht nicht, solange sie Gesten auslöst. Abhilfe: einen anderen Auslöser wählen, die App sperren oder Gesten pausieren.
- Ist Smart App Control aktiv, kann Windows die Installation blockieren.
- Das Einstellungsfenster unterstützt noch keine Bildschirmleser.
- Von 0.1.0 und der Vorabversion 0.1.1 aus muss dieses Update einmal von Hand installiert werden. Danach kann Gesto sich auf Klick selbst aktualisieren.

# English

Mouse gestures for Windows 11. One setup file for x64 and ARM64, no administrator rights needed.

**Install:** Download and start `Gesto-Setup-@VERSION@.exe`. Gesto is not signed, so Windows may show a warning (SmartScreen). If the file comes from this page, choose “More info”, then “Run anyway”. All steps are in the [guide](https://github.com/paulp143/Gesto-Windows/blob/v@VERSION@/docs/installation.md).

**Tested on:** ARM64 by hand, x64 only automatically so far. Feedback about x64 is very welcome: [open an issue](https://github.com/paulp143/Gesto-Windows/issues/new).

**Known limitations**
- Gestures do nothing in windows that run as administrator.
- Dragging with the right mouse button does not work while it triggers gestures. Choose another trigger, block the app or pause gestures.
- If Smart App Control is on, Windows may block the installation.
- The settings window does not support screen readers yet.
- From 0.1.0 and the pre-release 0.1.1 this update has to be installed by hand once. After that Gesto can update itself when you click.

# SHA-256

`@SHA256@`
