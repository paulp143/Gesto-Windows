# VM-Prüfung Phase 6: Einstellungsfenster

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Geprüft wird der Release-Build aus der CI (Artefakt `gesto-aarch64-pc-windows-msvc`), beide Programme liegen im selben Ordner. Ein Häkchen setzt nur, wer den Punkt selbst gesehen hat. Offene Punkte bleiben offen und bekommen den Grund dazu.

## Stand

Teilweise geprüft mit `31d1a5f`, einzelne Punkte mit `56fca7a`. Die Häkchen und die Anmerkungen „Offen“ stammen von einem Agent, der per Skript mit künstlicher Eingabe geprüft hat. Gesto ignoriert künstliche Mausereignisse, deshalb brauchen viele Punkte eine echte Geste.

Danach hat der Nutzer `31d1a5f` am 29.12.2026 mit echter Maus geprüft: Gesten in Edge, eine neue Geste ohne Neustart, die Darstellung der Spur, eine gesperrte App und das Aussehen aller fünf Reiter. Der SPICE-Dienst war dafür angehalten. Gemeldet ist das Gesamtergebnis „passt alles“, deshalb sind die einzelnen Punkte unten nicht nachträglich abgehakt.

## Prüfung 1: Öffnen und Aussehen

- [ ] „Einstellungen…“ im Tray öffnet das Fenster. Ein zweiter Klick holt es nach vorn, auch wenn es minimiert ist. *Offen: Öffnen und Nach-vorn-Holen gesehen, nicht mit minimiertem Fenster.*
- [ ] Hell und dunkel: Das Fenster folgt Windows, auch bei einem Wechsel, während es offen ist. *Offen: Beide Designs beim Start gesehen. Beim Wechsel mit offenem Fenster folgte es nach Registry-Änderung mit Broadcast nicht, erst nach einem Neustart. Die Auswahl in Windows ist in der nicht aktivierten VM gesperrt, Prüfung auf dem x64-PC (Issue #33).*
- [ ] Bei 100 %, 150 % und 200 % Skalierung ist alles scharf und nichts abgeschnitten. *Offen: 150 % und 200 % nicht geprüft.*
- [ ] Windows auf Englisch: Alle Texte sind englisch. *Offen: nicht geprüft.*

## Prüfung 2: Allgemein

- [ ] „Gesten erkennen“ aus: Das Tray-Icon zeigt die Pause, der Rechtsklick ist normal. Pause im Tray: Der Schalter im Fenster springt um. *Offen: Tray und Schalter gleichen sich ab. Der Rechtsklick ist nicht geprüft.*
- [ ] Jeder angebotene Auslöser löst eine Geste aus. *Offen: braucht eine echte Geste.*
- [ ] „Bei Anmeldung starten“ an: Der Haken im Tray ist gesetzt. Nach Ab- und Anmelden läuft Gesto, nicht das Einstellungsfenster. *Offen: Der Eintrag zeigt auf `gesto.exe`, Ausschalten entfernt ihn. Ab- und Anmelden nicht geprüft.*

## Prüfung 3: Darstellung

- [ ] Breite 1 und 12, eigene Farbe, Pfeil aus, Pfeil 50 % und 200 %: Der nächste Strich sieht so aus. *Offen: Breite 12, eigene Farbe und Pfeil aus werden gespeichert. Der Strich braucht eine echte Geste.*
- [ ] Farbe zurück auf Akzentfarbe: Der nächste Strich hat die Windows-Farbe. *Offen: braucht eine echte Geste.*
- [ ] Toleranz 80: Kurze Striche gelten als Klick. Toleranz 20: wie vorher. *Offen: Toleranz 40 wird gespeichert. Die Wirkung braucht eine echte Geste.*

## Prüfung 4: Gesten und Kürzel

- [ ] Geste zeichnen und mit den Pfeilknöpfen bauen, speichern: Sie wirkt sofort in einer App. *Offen: Anlegen durch Zeichnen und mit Pfeilknopf geht. Die Wirkung in einer App braucht eine echte Geste.*
- [x] Eine belegte Geste wird abgelehnt, die Meldung nennt die bisherige Aktion.
- [ ] Ändern und Löschen wirken sofort, vor dem Löschen kommt eine Rückfrage. *Offen: Rückfrage vor dem Löschen gesehen. Die Wirkung braucht eine echte Geste.*
- [ ] Suche nach Pfeilen und nach Aktionsnamen findet die Geste. *Offen: nicht geprüft.*
- [ ] Strg+C, Strg+X, Strg+V und Strg+Umschalt+T lassen sich aufnehmen. Satzzeichen und Strg+Alt+Buchstabe werden mit Grund abgelehnt. Escape bricht ab. *Offen: Strg+C, Strg+X und Strg+Z aufgenommen. Strg+V, Strg+Umschalt+T, die Ablehnungen und Escape nicht geprüft.*
- [ ] Alt+Pfeil links aufnehmen: Es öffnet sich kein Systemmenü. *Offen: Gesehen ist nur, dass Alt kein Systemmenü öffnet.*
- [ ] Aktion abschalten: Die Geste bleibt in der Liste und tut nichts. Wieder einschalten: Sie wirkt. *Offen: Die Geste bleibt in der Liste. Die Wirkung braucht eine echte Geste.*

## Prüfung 5: Gesperrt

- [ ] App aus der Liste offener Programme sperren: Der Auslöser geht dort an die App. *Offen: Hinzufügen und Pausieren gehen. Die Wirkung braucht eine echte Geste.*
- [ ] „Andere .exe wählen…“: Der Dialog liegt vor dem Fenster, das Fenster zeichnet währenddessen weiter, die gewählte App steht danach in der Liste. Abbrechen ändert nichts. *Offen: Hinzufügen per Dialog geht, das Hauptfenster ist währenddessen gesperrt. Weiterzeichnen und Abbrechen nicht geprüft.*
- [ ] Schalter aus: Gesten wirken wieder. Entfernen: Der Eintrag ist weg. *Offen: Rückfrage vor dem Entfernen gesehen. Die Wirkung braucht eine echte Geste.*

## Prüfung 6: Apps

- [ ] Eigene Geste für eine neue App: Sie wirkt nur dort und geht vor der globalen. *Offen: Anlegen geht. Die Wirkung braucht eine echte Geste.*
- [ ] Diese Geste löschen: Die globale Geste gilt dort wieder. *Offen: braucht eine echte Geste.*
- [ ] „Profil aktiv“ bei einem Browser aus: Nur globale Gesten wirken. Wieder an: Das Profil gilt mit allen Änderungen. *Offen: Aus- und Einschalten geht. Die Wirkung braucht eine echte Geste.*
- [ ] Zurücksetzen: Das mitgelieferte Profil ist wie am Anfang. *Offen: nicht geprüft, ebenso wenig das Löschen eines Profils.*

## Prüfung 7: Datei und Fehler

- [x] `settings.json` im Editor ändern, während das Fenster offen ist: Das Fenster zeigt die Änderung.
- [x] Ein unbekanntes Feld in `settings.json` steht nach mehreren Änderungen im Fenster noch da.
- [x] Kaputte `settings.json`: Das Fenster weist darauf hin. Nach einer Änderung liegt der alte Text in `settings.json.invalid`.
- [x] `settings.json` schreibgeschützt: Eine Änderung zeigt eine Meldung, das Fenster zeigt wieder den gespeicherten Stand. *Meldung mit 0x80070005, der Schalter zeigt den gespeicherten Stand.*

## Prüfung 8: Verbrauch

- [ ] Das Fenster liegt eine Minute offen und unberührt: Es verbraucht im Task-Manager keine messbare CPU-Zeit. *Offen: gemessen wurden 16 ms CPU-Zeit in 20 s, nicht eine Minute.*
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

In den geprüften Punkten kein Fehler. Offene Punkte stehen oben mit Grund.
