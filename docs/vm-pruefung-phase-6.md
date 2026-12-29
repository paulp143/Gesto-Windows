<!-- docs/vm-pruefung-phase-6.md, vollständig -->
# VM-Prüfung Phase 6: Einstellungsfenster

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Geprüft wird der Release-Build aus der CI (Artefakt `gesto-aarch64-pc-windows-msvc`), beide Programme liegen im selben Ordner. Ein Häkchen setzt nur, wer den Punkt selbst gesehen hat. Offene Punkte bleiben offen und bekommen den Grund dazu.

## Stand

Noch nicht geprüft.

## Prüfung 1: Öffnen und Aussehen

- [ ] „Einstellungen…“ im Tray öffnet das Fenster. Ein zweiter Klick holt es nach vorn, auch wenn es minimiert ist.
- [ ] Hell und dunkel: Das Fenster folgt Windows, auch bei einem Wechsel, während es offen ist.
- [ ] Bei 100 %, 150 % und 200 % Skalierung ist alles scharf und nichts abgeschnitten.
- [ ] Windows auf Englisch: Alle Texte sind englisch.

## Prüfung 2: Allgemein

- [ ] „Gesten erkennen“ aus: Das Tray-Icon zeigt die Pause, der Rechtsklick ist normal. Pause im Tray: Der Schalter im Fenster springt um.
- [ ] Jeder angebotene Auslöser löst eine Geste aus.
- [ ] „Bei Anmeldung starten“ an: Der Haken im Tray ist gesetzt. Nach Ab- und Anmelden läuft Gesto, nicht das Einstellungsfenster.

## Prüfung 3: Darstellung

- [ ] Breite 1 und 12, eigene Farbe, Pfeil aus, Pfeil 50 % und 200 %: Der nächste Strich sieht so aus.
- [ ] Farbe zurück auf Akzentfarbe: Der nächste Strich hat die Windows-Farbe.
- [ ] Toleranz 80: Kurze Striche gelten als Klick. Toleranz 20: wie vorher.

## Prüfung 4: Gesten und Kürzel

- [ ] Geste zeichnen und mit den Pfeilknöpfen bauen, speichern: Sie wirkt sofort in einer App.
- [ ] Eine belegte Geste wird abgelehnt, die Meldung nennt die bisherige Aktion.
- [ ] Ändern und Löschen wirken sofort, vor dem Löschen kommt eine Rückfrage.
- [ ] Suche nach Pfeilen und nach Aktionsnamen findet die Geste.
- [ ] Strg+C, Strg+X, Strg+V und Strg+Umschalt+T lassen sich aufnehmen. Satzzeichen und Strg+Alt+Buchstabe werden mit Grund abgelehnt. Escape bricht ab.
- [ ] Alt+Pfeil links aufnehmen: Es öffnet sich kein Systemmenü.
- [ ] Aktion abschalten: Die Geste bleibt in der Liste und tut nichts. Wieder einschalten: Sie wirkt.

## Prüfung 5: Gesperrt

- [ ] App aus der Liste offener Programme sperren: Der Auslöser geht dort an die App.
- [ ] „Andere .exe wählen…“: Der Dialog liegt vor dem Fenster, das Fenster zeichnet währenddessen weiter, die gewählte App steht danach in der Liste. Abbrechen ändert nichts.
- [ ] Schalter aus: Gesten wirken wieder. Entfernen: Der Eintrag ist weg.

## Prüfung 6: Apps

- [ ] Eigene Geste für eine neue App: Sie wirkt nur dort und geht vor der globalen.
- [ ] Diese Geste löschen: Die globale Geste gilt dort wieder.
- [ ] „Profil aktiv“ bei einem Browser aus: Nur globale Gesten wirken. Wieder an: Das Profil gilt mit allen Änderungen.
- [ ] Zurücksetzen: Das mitgelieferte Profil ist wie am Anfang.

## Prüfung 7: Datei und Fehler

- [ ] `settings.json` im Editor ändern, während das Fenster offen ist: Das Fenster zeigt die Änderung.
- [ ] Ein unbekanntes Feld in `settings.json` steht nach mehreren Änderungen im Fenster noch da.
- [ ] Kaputte `settings.json`: Das Fenster weist darauf hin. Nach einer Änderung liegt der alte Text in `settings.json.invalid`.
- [ ] `settings.json` schreibgeschützt: Eine Änderung zeigt eine Meldung, das Fenster zeigt wieder den gespeicherten Stand.

## Prüfung 8: Verbrauch

- [ ] Das Fenster liegt eine Minute offen und unberührt: Es verbraucht im Task-Manager keine messbare CPU-Zeit.
- [ ] Nach dem Schließen läuft kein `gesto-settings.exe` mehr.
- [ ] `measure-settings.ps1` in der VM: Start höchstens 500 ms, Programm höchstens 10 MB.

| Messwert in der VM | Wert |
|---|---|
| Start | |
| Reservierter Speicher (private bytes) | |
| Working Set | |
| Programmdatei | |

## Ergebnis

Abweichungen melden, bevor weitergemacht wird. Jede offene Stelle nennt den Grund.
