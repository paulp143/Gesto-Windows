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
- [ ] Leeren Editor aktivieren, Menü öffnen, mit Esc schließen, dann einen Strich über dem Editor zeichnen: Notieren, ob er sofort wirkt oder erst nach einem Klick in den Editor.
- [ ] Leeren Editor aktivieren, Menü öffnen, mit Esc schließen, dann Alt+F4: Gesto läuft weiter. Bleibt auch der Editor offen, hat die Sperre gegriffen. Schließt sich der Editor, war Gesto nicht im Vordergrund, und der Punkt ist als nicht aussagekräftig zu vermerken.
- [ ] In PowerShell `Start-Sleep 5; taskkill /IM gesto.exe` (ohne `/F`) starten und in den 5 s das Menü öffnen: Menü und Icon verschwinden, der Prozess ist weg. Meldet `taskkill`, dass es nur mit `/F` geht, den Punkt offen lassen und vermerken.
- [ ] Deutsches Windows zeigt deutsche Texte, ein anderssprachiges englische.
- [ ] „Gesto beenden“ entfernt das Icon sofort, und der Prozess ist weg.

## Prüfung 3: Pause

- [ ] Nach „Gesten pausieren“ sind das Icon blass und der Tooltip „Gesten pausiert“. Aktiv und blass sind auf heller und dunkler Taskleiste unterscheidbar.
- [ ] Der Hook ist wirklich entfernt: Ein Rechtsklick öffnet sofort das normale Kontextmenü, ein Strich zeigt keine Spur und löst nichts aus.
- [ ] Ziehen mit rechts funktioniert, etwa eine Datei im Explorer (das Menü „Hierher kopieren“ erscheint).
- [ ] „Gesten fortsetzen“ stellt Icon, Tooltip und Gesten wieder her.
- [ ] Pause mitten im Strich (rechts halten, zum Icon ziehen, mit links pausieren): keine Aktion, die Spur verschwindet. Beim Loslassen darf im Fenster darunter ein Kontextmenü aufgehen, notieren, ob es das tut.
- [ ] Danach fortsetzen: Der nächste Strich ist unbeschädigt.
- [ ] Beenden mitten im Strich (auf demselben Weg): keine Aktion, keine Spur bleibt zurück.

## Prüfung 4: Autostart

- [ ] Ab Werk ist „Bei Anmeldung starten“ ohne Häkchen.
- [ ] Einschalten setzt das Häkchen. Nach Abmelden und Anmelden läuft Gesto mit Icon.
- [ ] Ausschalten entfernt das Häkchen. Nach Abmelden und Anmelden läuft Gesto nicht.
- [ ] Autostart einschalten, Gesto beenden, die EXE verschieben und neu starten: Das Häkchen ist aus. Einschalten trägt den neuen Pfad ein. Prüfen mit `reg query HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v Gesto`.

## Prüfung 5: Einzelinstanz und erhöhte Rechte

- [ ] Ein zweiter Start endet still: ein Prozess, ein Icon, keine Meldung.
- [ ] Gesto als Administrator starten und das Icon anklicken: Das Menü öffnet und schließt wie ohne erhöhte Rechte.
- [ ] Die EXE in einen Ordner legen, den beide Nutzer lesen können, etwa unter `C:\Users\Public`. Per Benutzerwechsel einen zweiten Windows-Nutzer anmelden und Gesto auch dort starten: Beide haben ein eigenes Icon. Pausiert der eine, wirken Striche beim anderen weiter.
- [ ] Während die erste Instanz erhöht läuft, ohne erhöhte Rechte ein zweites Mal starten: Der zweite Start endet still.

## Prüfung 6: Taskleiste und Anzeige

Nach jedem Neustart des Explorers gilt: Das Icon erscheint wieder, genau einmal und im richtigen Zustand, und das Menü öffnet.

- [ ] Explorer im Task-Manager neu starten, einmal aktiv und einmal pausiert.
- [ ] Explorer neu starten, während das Menü offen ist: In PowerShell `Start-Sleep 5; taskkill /F /IM explorer.exe; Start-Process explorer.exe` starten und in den 5 s das Menü öffnen. Das Icon muss spätestens nach dem Schließen des Menüs wieder da sein.
- [ ] Explorer neu starten, während Gesto als Administrator läuft.
- [ ] PowerShell und eine App mit Geste öffnen, dann den Explorer beenden und Gesto über den Task-Manager starten: Ein Strich wirkt auch ohne Icon. Ohne weitere Eingaben ist die CPU-Zeit nach 40 s und nach 100 s gleich. Dann den Explorer starten: Das Icon erscheint, und das Menü öffnet.
- [ ] Explorer im Ressourcenmonitor anhalten, Gesto aus einer vorher geöffneten PowerShell starten, den Explorer nach etwa 10 s fortsetzen: genau ein Icon, und das Menü öffnet. Gelingt das Anhalten nicht, den Punkt offen lassen und vermerken.
- [ ] Skalierung von 100 % auf 150 % und zurück: ein Icon, scharf, in passender Größe.
- [ ] Nach der Anmeldung mit Autostart ist das Icon da.

## Prüfung 7: Fehlermeldung

Eine Fehlermeldung lässt sich so erzeugen: die EXE so ablegen, dass ihr voller Pfad 259 Zeichen lang ist (mit den Anführungszeichen mehr als 260), und den Autostart einschalten. Gelingt das nicht, beide Punkte offen lassen und vermerken.

- [ ] Es erscheint „Der Anmeldestart konnte nicht geändert werden“ mit dem Fehler `0x800700CE`, auf deutschem Windows auf Deutsch. Danach ist „Bei Anmeldung starten“ ohne Häkchen, und Gesten wirken weiter.
- [ ] Klick auf das Icon bei offener Fehlermeldung: Das Menü öffnet erst nach dem Schließen der Meldung.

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

Das Menü auf einem Bildschirm links vom Hauptschirm und mehrere Monitore mit gemischter Skalierung (Issue #17), echtes x64 (Issue #33). Ein gescheitertes Fortsetzen der Gesten und ein abgelehnter Wechsel zwischen aktivem und blassem Icon lassen sich nicht gezielt auslösen.
