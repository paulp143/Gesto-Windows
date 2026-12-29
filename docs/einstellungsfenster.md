# Einstellungsfenster

Stand: 28.12.2026. Entscheidung und Messwerte zu Issue #27.

## Entscheidung

Das Einstellungsfenster wird mit **egui** (`eframe`) gebaut, nicht mit Win32-Bedienelementen. Es ist ein eigenes Programm, `gesto-settings.exe`, und läuft nur, solange es offen ist. Der Hintergrundprozess `gesto.exe` bekommt dadurch keine neue Abhängigkeit.

Die Rangfolge stand vor dem Messen fest:

1. RAM und CPU bei geschlossenem Fenster. Hier unterscheiden sich beide nicht, weil dann kein Prozess läuft.
2. Aussehen und Bedienung.
3. Wartbarkeit: Zeilenzahl und Menge an `unsafe`.
4. Startzeit, RAM bei offenem Fenster und Programmgröße, nur als Grenze.

Für egui sprachen Punkt 2 und 3. Der Win32-Prototyp wirkte veraltet und brauchte fast dreimal so viel Code.

## Messwerte der Prototypen

CI-Lauf vom 28.12.2026, je ein verworfener und fünf gemessene Starts, Mediane. Werte für ARM64 / x64.

| | egui | Win32 |
|---|---|---|
| Reservierter Speicher (private bytes), Fenster offen | 275 / 275 MB | 2 / 2 MB |
| Working Set, Fenster offen | 54 / 51 MB | 16 / 16 MB |
| Programmdatei | 7,6 / 9,1 MB | 0,2 / 0,2 MB |
| Start | nicht gültig gemessen | 43 / 30 ms |
| Code der Oberfläche | rund 550 Zeilen | rund 1530 Zeilen |
| `unsafe` in der Oberfläche | keins | über 80 Blöcke |

**Startzeit von egui:** Das Skript meldete 34 / 15 ms. Das ist falsch. `winit`, auf dem egui aufbaut, legt vor dem eigentlichen Fenster ein sichtbar geschaltetes Hilfsfenster ohne Inhalt an, und das Skript hat dessen Erscheinen gemessen. Eine gültige Messung steht noch aus (Issue #51).

**RAM von egui:** Die CI-Rechner zeichnen vermutlich ohne echte Grafikkarte. Auf einem normalen PC kann der Wert anders sein (Issue #33).

## Grenzen

- Start höchstens 500 ms.
- Programmdatei höchstens 10 MB.
- RAM ist kein Ausschlussgrund, weil er nur bei offenem Fenster anfällt. Er wird gesenkt, soweit es geht.

## Prototypen

Der Code der Prototypen wird nicht übernommen und kommt nicht nach `main`.
