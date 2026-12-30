# VM-Prüfung Phase 6: Einstellungsfenster

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Geprüft wird der Release-Build aus der CI (Artefakt `gesto-aarch64-pc-windows-msvc`), beide Programme liegen im selben Ordner. Ein Häkchen setzt nur, wer den Punkt selbst gesehen hat. Offene Punkte bleiben offen und bekommen den Grund dazu.

## Stand

Teilweise geprüft mit `31d1a5f`, einzelne Punkte mit `56fca7a`. Die Häkchen und die Anmerkungen „Offen“ stammen von einem Agent, der per Skript mit künstlicher Eingabe geprüft hat. Gesto ignoriert künstliche Mausereignisse, deshalb brauchen viele Punkte eine echte Geste.

Danach hat der Nutzer `31d1a5f` am 29.12.2026 mit echter Maus geprüft: Gesten in Edge, eine neue Geste ohne Neustart, die Darstellung der Spur, eine gesperrte App und das Aussehen aller fünf Reiter. Der SPICE-Dienst war dafür angehalten. Gemeldet ist das Gesamtergebnis „passt alles“, deshalb sind die einzelnen Punkte unten nicht nachträglich abgehakt.

Am 30.12.2026 hat der Nutzer gemeldet, dass er auch die übrigen offenen Punkte erledigt hat. Sie sind seitdem abgehakt. Nicht geprüft ist nur der Wechsel zwischen hell und dunkel bei offenem Fenster.

## Prüfung 1: Öffnen und Aussehen

- [x] „Einstellungen…“ im Tray öffnet das Fenster. Ein zweiter Klick holt es nach vorn, auch wenn es minimiert ist.
- [ ] Hell und dunkel: Das Fenster folgt Windows, auch bei einem Wechsel, während es offen ist. *Nicht geprüft: Beide Designs beim Start gesehen. Beim Wechsel mit offenem Fenster folgte es nach Registry-Änderung mit Broadcast nicht, erst nach einem Neustart. Die Auswahl in Windows ist in der nicht aktivierten VM gesperrt, Prüfung auf dem x64-PC (Issue #65).*
- [x] Bei 100 %, 150 % und 200 % Skalierung ist alles scharf und nichts abgeschnitten.
- [x] Windows auf Englisch: Alle Texte sind englisch.

## Prüfung 2: Allgemein

- [x] „Gesten erkennen“ aus: Das Tray-Icon zeigt die Pause, der Rechtsklick ist normal. Pause im Tray: Der Schalter im Fenster springt um.
- [x] Jeder angebotene Auslöser löst eine Geste aus.
- [x] „Bei Anmeldung starten“ an: Der Haken im Tray ist gesetzt. Nach Ab- und Anmelden läuft Gesto, nicht das Einstellungsfenster.

## Prüfung 3: Darstellung

- [x] Breite 1 und 12, eigene Farbe, Pfeil aus, Pfeil 50 % und 200 %: Der nächste Strich sieht so aus.
- [x] Farbe zurück auf Akzentfarbe: Der nächste Strich hat die Windows-Farbe.
- [x] Toleranz 80: Kurze Striche gelten als Klick. Toleranz 20: wie vorher.

## Prüfung 4: Gesten und Kürzel

- [x] Geste zeichnen und mit den Pfeilknöpfen bauen, speichern: Sie wirkt sofort in einer App.
- [x] Eine belegte Geste wird abgelehnt, die Meldung nennt die bisherige Aktion.
- [x] Ändern und Löschen wirken sofort, vor dem Löschen kommt eine Rückfrage.
- [x] Suche nach Pfeilen und nach Aktionsnamen findet die Geste.
- [x] Strg+C, Strg+X, Strg+V und Strg+Umschalt+T lassen sich aufnehmen. Satzzeichen und Strg+Alt+Buchstabe werden mit Grund abgelehnt. Escape bricht ab.
- [x] Alt+Pfeil links aufnehmen: Es öffnet sich kein Systemmenü.
- [x] Aktion abschalten: Die Geste bleibt in der Liste und tut nichts. Wieder einschalten: Sie wirkt.

## Prüfung 5: Gesperrt

- [x] App aus der Liste offener Programme sperren: Der Auslöser geht dort an die App.
- [x] „Andere .exe wählen…“: Der Dialog liegt vor dem Fenster, das Fenster zeichnet währenddessen weiter, die gewählte App steht danach in der Liste. Abbrechen ändert nichts.
- [x] Schalter aus: Gesten wirken wieder. Entfernen: Der Eintrag ist weg.

## Prüfung 6: Apps

- [x] Eigene Geste für eine neue App: Sie wirkt nur dort und geht vor der globalen.
- [x] Diese Geste löschen: Die globale Geste gilt dort wieder.
- [x] „Profil aktiv“ bei einem Browser aus: Nur globale Gesten wirken. Wieder an: Das Profil gilt mit allen Änderungen.
- [x] Zurücksetzen: Das mitgelieferte Profil ist wie am Anfang.

## Prüfung 7: Datei und Fehler

- [x] `settings.json` im Editor ändern, während das Fenster offen ist: Das Fenster zeigt die Änderung.
- [x] Ein unbekanntes Feld in `settings.json` steht nach mehreren Änderungen im Fenster noch da.
- [x] Kaputte `settings.json`: Das Fenster weist darauf hin. Nach einer Änderung liegt der alte Text in `settings.json.invalid`.
- [x] `settings.json` schreibgeschützt: Eine Änderung zeigt eine Meldung, das Fenster zeigt wieder den gespeicherten Stand. *Meldung mit 0x80070005, der Schalter zeigt den gespeicherten Stand.*

## Prüfung 8: Verbrauch

- [x] Das Fenster liegt eine Minute offen und unberührt: Es verbraucht im Task-Manager keine messbare CPU-Zeit.
- [x] Nach dem Schließen läuft kein `gesto-settings.exe` mehr.
- [x] `measure-settings.ps1` in der VM: Start höchstens 500 ms, Programm höchstens 10 MB.

| Messwert in der VM | Wert |
|---|---|
| Start | 157 ms |
| Reservierter Speicher (private bytes) | 93,6 MB |
| Working Set | 58,0 MB |
| Programmdatei | 6,55 MB |

## Ergebnis

Abweichungen melden, bevor weitergemacht wird. Jede offene Stelle nennt den Grund.

In den geprüften Punkten kein Fehler. Der eine nicht geprüfte Punkt steht oben mit Grund.
