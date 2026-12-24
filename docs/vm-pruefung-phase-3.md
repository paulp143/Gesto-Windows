# VM-Prüfung Phase 3: Overlay

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Striche und Klicks macht ein Mensch mit der Maus, weil Gesto injizierte Ereignisse ignoriert. Geprüft wird immer der Release-Build (Artefakt `gesto-aarch64-pc-windows-msvc` der CI).

Geprüft am 24.12.2026 mit dem Build von Commit `515dff4`, ohne Administratorrechte. Offene Kästchen sind noch nicht geprüft.

## Voraussetzungen

- Visual-C++-Laufzeit für ARM64 ist installiert.
- Die SPICE Guest Tools laufen nicht, oder die Maus ist eingefangen. Sonst kommen Klicks als injiziert an.
- `gesto.exe` ist entpackt und läuft **ohne** Administratorrechte.
- Es läuft nur eine Instanz von Gesto.

## Prüfung 1: Spur

- [x] Wirksamkeit: Ein Strich mit rechts auf dem Desktop öffnet kein Kontextmenü. Sonst sind alle weiteren Punkte wertlos.
- [x] Die Spur erscheint erst außerhalb des Klickradius, beginnt am Druckpunkt und verschwindet beim Loslassen.
- [x] Ein normaler Rechtsklick zeigt keine Spur.
- [x] Linksklick und Mausrad während des Strichs erreichen das Fenster darunter.
- [x] Beim Tippen in einem Editor bleibt der Fokus dort, der Zeiger flackert nicht.
- [x] Form und Linienstärke wie in Gesto auf dem Mac; keine dunkleren Stellen an Kreuzungen und am Pfeil.
- [x] Die Farbe entspricht der Akzentfarbe, auch nach einer Änderung in den Windows-Einstellungen.
- [x] 100 % und 150 % Skalierung.
- [x] Die Spur reicht bis an den Rand und liegt über der Taskleiste.
- [ ] Verhalten über dem Startmenü und dem Info-Center notiert.
- [x] Vollbildvideo.
- [x] Ein Strich über den ganzen Bildschirm löst keine Reaktion der Taskleiste oder der Benachrichtigungen aus.
- [x] Strich beginnen, mit Win+L sperren, Taste loslassen, entsperren: Bleibt die Spur stehen oder folgt sie dem Zeiger? Der nächste Rechtsklick muss sie entfernen. Ergebnis: Die Spur ist nach dem Entsperren sofort weg, auch beim Bewegen der Maus. Festgehalten unter „Bekannte Grenzen“ in `CLAUDE.md`.
- [x] Die sechs globalen Gesten lösen weiter ihre Aktion aus.
- [x] Der Zeiger bewegt sich beim Zeichnen flüssig, auch beim ersten Strich nach dem Start.

## Prüfung 2: Messwerte

In PowerShell messen. Für die Messung im Strich vorher `Start-Sleep 5;` voranstellen, damit in der Zeit das Zeichnen beginnen kann.

```powershell
Get-Process gesto | Select-Object CPU, WorkingSet64, PrivateMemorySize64
```

| Zeitpunkt | CPU gesamt (s) | WorkingSet64 (Byte) | PrivateMemorySize64 (Byte) |
|---|---|---|---|
| Nach dem Start (Build `fe5c1e9`) | 0 | 9109504 | 1675264 |
| 60 s später, ohne Eingaben (Build `fe5c1e9`) | 0 | 9056256 | 1581056 |
| Leerlauf nach den ersten Strichen, Beginn | 0,140625 | 20508672 | 4292608 |
| Leerlauf nach den ersten Strichen, 60 s später | 0,140625 | 20484096 | 4255744 |
| Während eines langen Strichs, Höchstwerte | bis 5,6 % eines Kerns | 31453184 | 10383360 |
| Leerlauf nach rund 50 Strichen, Beginn | 2,015625 | 19103744 | 4292608 |
| Leerlauf nach rund 50 Strichen, 60 s später | 2,015625 | 19271680 | 4296704 |

Einschränkungen:

- Die beiden Startwerte stammen vom vorigen Build `fe5c1e9`. Danach änderte sich im Programm nur, dass das Ausblenden den Overlay-Thread immer weckt.
- Der erste Leerlaufwert entstand nach einer nicht gezählten Zahl von Strichen, nicht genau nach dem ersten.
- Die Messung während des Strichs kann zwei Striche umfassen.
- Phase 2 wurde nicht gemessen. Phase 3 belegt im Leerlauf insgesamt weniger als 5 MB privaten Speicher, der Zuwachs liegt also sicher darunter.

Grenzen:

- [x] 0 s CPU in 60 s Leerlauf.
- [x] Höchstens 5 MB mehr privater Speicher als Phase 2, gemessen im Leerlauf nach den ersten Strichen.
- [x] Kein Wachstum des privaten Speichers bis Strich 50. Die gemessenen 40 KB liegen in der normalen Schwankung.

Werden Grenzen verfehlt, die Werte melden und entscheiden lassen, nichts eigenmächtig umbauen.

## In der VM nicht prüfbar

Mehrere Monitore mit gemischter Skalierung (Issue #17 bleibt offen), Mäuse mit 1000 Hz und echtes x64 (Issue #33).
