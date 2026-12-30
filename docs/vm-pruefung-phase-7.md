# VM-Prüfung Phase 7: Installer und Release

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Ein Häkchen setzt nur, wer den Punkt selbst gesehen hat. Offene Punkte bleiben offen und bekommen den Grund dazu.

## Stand

- 30.12.2026, Abschnitt A, Build 74cdf95: Die Versionszeile ist da und lesbar, eine Geste wirkt. Per Skript gelesen: Version 0.1.0 in beiden Programmen.
- 30.12.2026, Abschnitt B, Build 48978d7: Der Nutzer hat die Liste durchgespielt, alles funktioniert wie erwartet. Per Skript danach: Programmordner, Startmenü, Deinstallationseintrag, Autostart und `%APPDATA%\Gesto` sind entfernt. Die Einstellungen der VM sind wiederhergestellt.

## Prüfung 1: Version

- [ ] „Allgemein“ zeigt unten Version und Release-Adresse, hell und dunkel lesbar. *Nicht geprüft: Lesbarkeit in beiden Designs ist nicht bestätigt. Gemeldet ist nur „lesbar“.*
- [ ] Die Dateieigenschaften beider Programme zeigen dieselbe Version. *Nicht geprüft: Anzeige im Explorer. Per Skript gelesen: 0.1.0 in beiden Programmen.*

## Prüfung 2: Installation

- [x] Das Setup startet auf Deutsch und fragt nicht nach Administratorrechten.
- [ ] „Als Administrator ausführen“: Das Setup zeigt eine Meldung und beendet sich. *Nicht geprüft: Die Ablehnung kam mit 459dbbf, die VM hatte 48978d7.*
- [x] „Bei Anmeldung starten“ ist aus, „Gesto starten“ am Ende ist an.
- [x] Startmenü: „Gesto“ und „Gesto-Einstellungen“ starten das richtige Programm.
- [x] Mit Häkchen bei „Bei Anmeldung starten“: Der Schalter im Einstellungsfenster ist an.
- [ ] Windows auf Englisch: Das Setup ist englisch. *Nicht geprüft: Die CI lief auf englischem Windows, von Hand nicht geprüft.*
- [ ] Windows in einer dritten Sprache: Das Setup ist englisch. *Nicht geprüft.*

## Prüfung 3: Update

- [x] Gesto und das Einstellungsfenster laufen: Das Setup schließt beide. Nach „Fertigstellen“ läuft Gesto wieder, und eine Geste wirkt.
- [x] Das Tray-Menü ist offen: Das Update gelingt trotzdem.
- [x] Das Setup bietet „Bei Anmeldung starten“ nicht noch einmal an, der Autostart bleibt wie zuvor.
- [x] Gesto läuft als Administrator: Die Meldung erscheint, nichts ist verändert. *Nicht notiert: ob das Fenster während der Wartezeit „Keine Rückmeldung“ zeigt.*

## Prüfung 4: Deinstallation

- [x] Gesto läuft als Administrator: Die Meldung erscheint, nichts ist entfernt.
- [x] Rückfrage zu den Einstellungen: „Nein“ ist vorausgewählt und behält den Ordner.
- [x] „Ja“ löscht `%APPDATA%\Gesto`.
- [x] Programmordner, Startmenü und Autostart sind danach leer.

## Prüfung 5: Datei aus dem Release-Entwurf

*Nicht geprüft: Diese Prüfung gehört zum Release v0.1.0 und folgt nach der Veröffentlichung.*

- [ ] SmartScreen warnt, und der Weg in der Anleitung stimmt.
- [ ] Prüfsumme und Herkunftsnachweis stimmen.
- [ ] Eine Geste löst nach der Installation ihre Aktion aus.

## Ergebnis

Abweichungen melden, bevor weitergemacht wird. Jede offene Stelle nennt den Grund.
