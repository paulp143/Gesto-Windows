# VM-Prüfung Phase 2: Hook und Aktionen

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Striche und Klicks macht ein Mensch mit der Maus, weil Gesto injizierte Ereignisse ignoriert. Geprüft wird immer der Release-Build (Artefakt `gesto-aarch64-pc-windows-msvc` der CI).

## Voraussetzungen

- Visual-C++-Laufzeit für ARM64 ist installiert.
- Die SPICE Guest Tools laufen nicht, oder die Maus ist eingefangen. Sonst kommen Klicks als injiziert an.
- `gesto.exe` ist entpackt und läuft **ohne** Administratorrechte. Sonst besteht der Test im Task-Manager zu Unrecht.

## Prüfung 1: Hook

- [ ] Ein Strich mit rechts auf dem Desktop öffnet kein Kontextmenü. Sonst sind alle weiteren Punkte wertlos.
- [ ] Rechtsklick im Task-Manager (erhöhtes Fenster) geht nicht verloren.
- [ ] Ebenso, während ein anderes Fenster den Fokus hat.
- [ ] Das Menü erscheint an der Stelle des Drückens, auch am rechten und unteren Rand.
- [ ] Kontextmenü erscheint genau einmal in Explorer, Desktop, Edge und Taskleiste.
- [ ] Rechter Doppelklick und Klick mit leichtem Wackeln (unter 20 Punkten) verhalten sich wie Klicks.
- [ ] Strich öffnet kein Menü, der Zeiger bewegt sich dabei normal.
- [ ] Linksklick und Mausrad sind unverändert.
- [ ] Skalierung 100 % und 150 %.
- [ ] Vertauschte Maustasten.
- [ ] 0 % CPU im Leerlauf.
- [ ] Nach Beenden mitten im Strich funktioniert der Rechtsklick wieder.

## Prüfung 2: Aktionen

- [ ] Die sechs globalen Gesten passen im Editor.
- [ ] Schnelle Striche ← und → bis über den Bildschirmrand hinaus lösen nur Zurück und Vorwärts aus.
- [ ] In Edge passen ←, →, ←→ und →←; ↑← und ↑→ wechseln den Tab (Profil).
- [ ] Strg+Z und Strg+Y mit deutschem Layout.
- [ ] Alt+← und Alt+→, ohne dass das Menü den Fokus bekommt.
- [ ] Jedes in der VM installierbare Profil.
- [ ] Umschalt gehalten und ↑← im Editor: Nichts passiert, keine Taste hängt.
- [ ] Strg gehalten und ↑← im Editor: Rückgängig, Strg gilt danach weiter als gehalten.
- [ ] Eine Store-App nutzt die globalen Gesten.
- [ ] Unbelegte Geste: keine Aktion, kein Kontextmenü.
- [ ] Zwei gestartete Instanzen: keine doppelte Aktion.

## In der VM nicht prüfbar

Mehrere Monitore mit gemischter Skalierung, Mäuse mit 1000 Hz und echtes x64 (Issue #65).
