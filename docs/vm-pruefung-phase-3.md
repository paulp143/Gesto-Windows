# VM-Prüfung Phase 3: Overlay

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Striche und Klicks macht ein Mensch mit der Maus, weil Gesto injizierte Ereignisse ignoriert. Geprüft wird immer der Release-Build (Artefakt `gesto-aarch64-pc-windows-msvc` der CI). Zum Vergleich beim Messen dient der Release-Build von Phase 2.

Offene Kästchen und leere Felder sind noch nicht geprüft.

## Voraussetzungen

- Visual-C++-Laufzeit für ARM64 ist installiert.
- Die SPICE Guest Tools laufen nicht, oder die Maus ist eingefangen. Sonst kommen Klicks als injiziert an.
- `gesto.exe` ist entpackt und läuft **ohne** Administratorrechte.
- Es läuft nur eine Instanz von Gesto.

## Prüfung 1: Spur

- [ ] Wirksamkeit: Ein Strich mit rechts auf dem Desktop öffnet kein Kontextmenü. Sonst sind alle weiteren Punkte wertlos.
- [ ] Die Spur erscheint erst außerhalb des Klickradius, beginnt am Druckpunkt und verschwindet beim Loslassen.
- [ ] Ein normaler Rechtsklick zeigt keine Spur.
- [ ] Linksklick und Mausrad während des Strichs erreichen das Fenster darunter.
- [ ] Beim Tippen in einem Editor bleibt der Fokus dort, der Zeiger flackert nicht.
- [ ] Form und Linienstärke wie in Gesto auf dem Mac; keine dunkleren Stellen an Kreuzungen und am Pfeil.
- [ ] Die Farbe entspricht der Akzentfarbe, auch nach einer Änderung in den Windows-Einstellungen.
- [ ] 100 % und 150 % Skalierung.
- [ ] Die Spur reicht bis an den Rand und liegt über der Taskleiste.
- [ ] Verhalten über dem Startmenü und dem Info-Center notiert.
- [ ] Vollbildvideo.
- [ ] Ein Strich über den ganzen Bildschirm löst keine Reaktion der Taskleiste oder der Benachrichtigungen aus.
- [ ] Strich beginnen, mit Win+L sperren, Taste loslassen, entsperren: Bleibt die Spur stehen oder folgt sie dem Zeiger? Der nächste Rechtsklick muss sie entfernen. Ergebnis unter „Bekannte Grenzen“ in `CLAUDE.md` festhalten.
- [ ] Die sechs globalen Gesten lösen weiter ihre Aktion aus.
- [ ] Der Zeiger bewegt sich beim Zeichnen flüssig, auch beim ersten Strich nach dem Start.

## Prüfung 2: Messwerte

Je Build in PowerShell messen. Für die Messung im Strich vorher `Start-Sleep 5;` voranstellen, damit in der Zeit das Zeichnen beginnen kann.

```powershell
Get-Process gesto | Select-Object CPU, WorkingSet64, PrivateMemorySize64
```

| Zeitpunkt | Phase 2: CPU (s) | Phase 2: WorkingSet64 | Phase 2: PrivateMemorySize64 | Phase 3: CPU (s) | Phase 3: WorkingSet64 | Phase 3: PrivateMemorySize64 |
|---|---|---|---|---|---|---|
| Nach dem Start | | | | | | |
| 60 s später | | | | | | |
| 60 s nach dem ersten Strich | | | | | | |
| Während eines Strichs von 10 s | | | | | | |
| Nach 50 Strichen, davon einige über den ganzen Bildschirm | | | | | | |

Grenzen:

- [ ] 0 s CPU in 60 s Leerlauf.
- [ ] Höchstens 5 MB mehr privater Speicher als Phase 2, gemessen im Leerlauf nach dem ersten Strich.
- [ ] Kein Wachstum des privaten Speichers von Strich 1 bis Strich 50.

Werden Grenzen verfehlt, die Werte melden und entscheiden lassen, nichts eigenmächtig umbauen.

## In der VM nicht prüfbar

Mehrere Monitore mit gemischter Skalierung (Issue #17 bleibt offen), Mäuse mit 1000 Hz und echtes x64 (Issue #33).
