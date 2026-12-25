# VM-Prüfung Phase 4: Tray, Autostart und Einzelinstanz

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Striche und Klicks macht ein Mensch mit der Maus, weil Gesto injizierte Ereignisse ignoriert. Geprüft wird immer der Release-Build (Artefakt `gesto-aarch64-pc-windows-msvc` der CI).

Noch nicht geprüft.

## Voraussetzungen

- Visual-C++-Laufzeit für ARM64 ist installiert.
- Die SPICE Guest Tools laufen nicht, oder die Maus ist eingefangen. Sonst kommen Klicks als injiziert an.
- `gesto.exe` ist entpackt und läuft **ohne** Administratorrechte, außer wo ein Punkt es anders verlangt.

## Prüfung 1: Menü schließt

Zuerst prüfen. Schlägt der Punkt fehl, melden und die Lösung abstimmen, bevor weiter geprüft wird.

- [ ] Bei aktiven Gesten mit rechts auf das Icon klicken, dann daneben klicken: Das Menü öffnet sich und schließt sich wieder.

## Prüfung 2: Icon und Menü

- [ ] Wirksamkeit: Ein Strich mit rechts löst seine Aktion aus. Sonst sind die weiteren Punkte wertlos.
- [ ] Das Icon ist im Infobereich sichtbar, scharf und in der richtigen Größe. Der Tooltip lautet „Gesten aktiv“.
- [ ] Die EXE zeigt im Explorer das Logo.
- [ ] Linksklick, Rechtsklick und Tastatur öffnen dasselbe Menü, aktiv und pausiert.
- [ ] Das Menü erscheint am Icon, auch bei der Bedienung mit der Tastatur.
- [ ] Ein Rechtsklick auf einen Menüeintrag wählt ihn bei aktiven Gesten.
- [ ] Ein Klick auf das Icon bei offenem Menü öffnet es nicht sofort wieder.
- [ ] Deutsches Windows zeigt deutsche Texte, ein anderssprachiges englische.
- [ ] „Gesto beenden“ entfernt das Icon sofort, und der Prozess ist weg.

## Prüfung 3: Pause

- [ ] Nach „Gesten pausieren“ sind das Icon blass und der Tooltip „Gesten pausiert“. Aktiv und blass sind auf heller und dunkler Taskleiste unterscheidbar.
- [ ] Der Hook ist wirklich entfernt: Ein Rechtsklick öffnet sofort das normale Kontextmenü, ein Strich zeigt keine Spur und löst nichts aus.
- [ ] Ziehen mit rechts funktioniert, etwa eine Datei im Explorer (das Menü „Hierher kopieren“ erscheint).
- [ ] „Gesten fortsetzen“ stellt Icon, Tooltip und Gesten wieder her.
- [ ] Pause mitten im Strich (rechts halten, zum Icon ziehen, mit links pausieren): keine Aktion, die Spur verschwindet. Verhalten beim Loslassen notieren.
- [ ] Danach fortsetzen: Der nächste Strich ist unbeschädigt.
- [ ] Beenden mitten im Strich (auf demselben Weg): keine Aktion, keine Spur bleibt zurück.

## Prüfung 4: Autostart

- [ ] Ab Werk ist „Bei Anmeldung starten“ ohne Häkchen.
- [ ] Einschalten setzt das Häkchen. Nach Abmelden und Anmelden läuft Gesto mit Icon.
- [ ] Ausschalten entfernt das Häkchen. Nach Abmelden und Anmelden läuft Gesto nicht.
- [ ] Nach dem Verschieben der EXE ist das Häkchen aus. Einschalten trägt den neuen Pfad ein.

## Prüfung 5: Einzelinstanz und erhöhte Rechte

- [ ] Ein zweiter Start endet still: ein Prozess, ein Icon, keine Meldung.
- [ ] Gesto als Administrator starten und das Icon anklicken: Das Menü öffnet und schließt wie ohne erhöhte Rechte.
- [ ] Während die erste Instanz erhöht läuft, ohne erhöhte Rechte ein zweites Mal starten: Der zweite Start endet still.

## Prüfung 6: Taskleiste und Anzeige

- [ ] Explorer im Task-Manager neu starten: Das Icon erscheint wieder und zeigt den richtigen Zustand.
- [ ] Explorer neu starten, während das Menü offen ist.
- [ ] Explorer neu starten, während Gesto als Administrator läuft.
- [ ] Skalierung von 100 % auf 150 % und zurück: ein Icon, scharf, in passender Größe.
- [ ] Nach der Anmeldung mit Autostart ist das Icon da, auch wenn die Taskleiste spät erscheint.

## Prüfung 7: Fehlermeldung

- [ ] Klick auf das Icon bei offener Fehlermeldung: Verhalten notieren. Aus dem Code erwartet: Das Menü öffnet erst nach dem Schließen der Meldung. Eine Meldung lässt sich so erzeugen: die EXE so ablegen, dass ihr voller Pfad 259 Zeichen lang ist (mit den Anführungszeichen mehr als 260), und den Autostart einschalten. Gelingt das nicht, den Punkt offen lassen und vermerken.

## Prüfung 8: Messwerte

In PowerShell messen:

```powershell
Get-Process gesto | Select-Object CPU, WorkingSet64, PrivateMemorySize64
```

| Zeitpunkt | CPU gesamt (s) | WorkingSet64 (Byte) | PrivateMemorySize64 (Byte) |
|---|---|---|---|
| Aktiv, Beginn | | | |
| Aktiv, 60 s später ohne Eingaben | | | |
| Pausiert, Beginn | | | |
| Pausiert, 60 s später ohne Eingaben | | | |

Grenzen:

- [ ] 0 s CPU in 60 s Leerlauf, aktiv.
- [ ] 0 s CPU in 60 s Leerlauf, pausiert.

Werden Grenzen verfehlt, die Werte melden und entscheiden lassen, nichts eigenmächtig umbauen.

## In der VM nicht prüfbar

Das Menü auf einem Bildschirm links vom Hauptschirm und mehrere Monitore mit gemischter Skalierung (Issue #17), echtes x64 (Issue #33). Ein abgelehntes Anlegen des Icons mit den Wiederholungen lässt sich nicht gezielt auslösen.
