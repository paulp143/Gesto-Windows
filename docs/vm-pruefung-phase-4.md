# VM-Prüfung Phase 4: Tray, Autostart und Einzelinstanz

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Striche und Klicks macht ein Mensch mit der Maus, weil Gesto injizierte Ereignisse ignoriert. Geprüft wird immer der Release-Build (Artefakt `gesto-aarch64-pc-windows-msvc` der CI).

Geprüft am 25.12.2026 mit dem Build von Commit `eb8081e` (CI-Lauf 51825372653), auf deutschem Windows. **Noch nicht vollständig:** Punkte ohne Häkchen sind offen, der Grund steht dabei.

- **(Maus):** ein Mensch hat mit der Maus geprüft und das erwartete Verhalten bestätigt. Der SPICE-Dienst war dafür angehalten.
- **(Skript):** ein Skript hat das Menü geöffnet und bedient, danach wurden Menü, Registry, Prozess und Screenshot verglichen. Das ersetzt keine Klicks mit der Maus.

## Voraussetzungen

- Visual-C++-Laufzeit für ARM64 ist installiert.
- Die SPICE Guest Tools laufen nicht, oder die Maus ist eingefangen. Sonst kommen Klicks als injiziert an.
- `gesto.exe` ist entpackt und läuft **ohne** Administratorrechte, außer wo ein Punkt es anders verlangt.

## Prüfung 1: Menü schließt

Zuerst prüfen. Schlägt der Punkt fehl, melden und die Lösung abstimmen, bevor weiter geprüft wird.

- [x] Bei aktiven Gesten mit rechts auf das Icon klicken, dann daneben klicken: Das Menü öffnet sich und schließt sich wieder. (Maus)

## Prüfung 2: Icon und Menü

- [x] Wirksamkeit: Ein Strich mit rechts löst seine Aktion aus. Sonst sind die weiteren Punkte wertlos. (Maus)
- [ ] Das Icon ist im Infobereich sichtbar, scharf und in der richtigen Größe. Der Tooltip lautet „Gesten aktiv“. Offen: Icon sichtbar und scharf auf dem Screenshot, der Tooltip ist nicht geprüft.
- [ ] Die EXE zeigt im Explorer das Logo. Offen: nicht geprüft.
- [ ] Linksklick, Rechtsklick und Tastatur öffnen dasselbe Menü, aktiv und pausiert. Offen: Links- und Rechtsklick bestätigt, die Tastatur ist nicht geprüft.
- [ ] Das Menü erscheint am Icon, auch bei der Bedienung mit der Tastatur. Offen: beim Klick bestätigt, mit der Tastatur nicht geprüft.
- [ ] Ein Rechtsklick auf einen Menüeintrag wählt ihn bei aktiven Gesten. Offen: nicht geprüft.
- [x] Ein Klick auf das Icon bei offenem Menü öffnet es nicht sofort wieder. (Maus)
- [ ] Leeren Editor aktivieren, Menü öffnen, mit Esc schließen, dann einen Strich über dem Editor zeichnen: Notieren, ob er sofort wirkt oder erst nach einem Klick in den Editor. Offen: nicht geprüft. Der nächste Punkt zeigt, dass Gesto nach Esc im Vordergrund bleibt.
- [x] Leeren Editor aktivieren, Menü öffnen, mit Esc schließen, dann Alt+F4: Gesto läuft weiter. Bleibt auch der Editor offen, hat die Sperre gegriffen. Schließt sich der Editor, war Gesto nicht im Vordergrund, und der Punkt ist als nicht aussagekräftig zu vermerken. (Maus) Ergebnis: Der Editor blieb offen, die Sperre hat gegriffen.
- [ ] In PowerShell `Start-Sleep 5; taskkill /IM gesto.exe` (ohne `/F`) starten und in den 5 s das Menü öffnen: Menü und Icon verschwinden, der Prozess ist weg. Meldet `taskkill`, dass es nur mit `/F` geht, den Punkt offen lassen und vermerken. Abweichung, siehe „Bekannte Grenzen“ in `CLAUDE.md` (Skript): Anders als erwartet schließt `taskkill` bei offenem Menü nur das Menü, Gesto läuft weiter. Ohne offenes Menü beendet `taskkill` Gesto. Ein `WM_CLOSE` direkt an das Fenster von Gesto schließt das Menü und beendet Gesto. Vermutlich spricht `taskkill` nur das sichtbare Menüfenster an.
- [ ] Deutsches Windows zeigt deutsche Texte, ein anderssprachiges englische. Offen: Deutsch bestätigt, eine andere Sprache nur durch die automatischen Tests.
- [x] „Gesto beenden“ entfernt das Icon sofort, und der Prozess ist weg. (Skript)

## Prüfung 3: Pause

- [ ] Nach „Gesten pausieren“ sind das Icon blass und der Tooltip „Gesten pausiert“. Aktiv und blass sind auf heller und dunkler Taskleiste unterscheidbar. Offen: Das Icon wird blass (Maus, Screenshot auf heller Taskleiste). Tooltip und dunkle Taskleiste sind nicht geprüft.
- [x] Der Hook ist wirklich entfernt: Ein Rechtsklick öffnet sofort das normale Kontextmenü, ein Strich zeigt keine Spur und löst nichts aus. (Maus) Der Hook-Thread ist nach dem Pausieren beendet.
- [x] Ziehen mit rechts funktioniert, etwa eine Datei im Explorer (das Menü „Hierher kopieren“ erscheint). (Maus)
- [ ] „Gesten fortsetzen“ stellt Icon, Tooltip und Gesten wieder her. Offen: Icon und Gesten bestätigt (Maus), das Fortsetzen startet einen neuen Hook-Thread. Der Tooltip ist nicht geprüft.
- [ ] Pause mitten im Strich (rechts halten, zum Icon ziehen, mit links pausieren): keine Aktion, die Spur verschwindet. Beim Loslassen darf im Fenster darunter ein Kontextmenü aufgehen, notieren, ob es das tut. Offen: Keine Aktion und keine Spur bestätigt (Maus). Ob ein Kontextmenü aufging, wurde nicht notiert.
- [x] Danach fortsetzen: Der nächste Strich ist unbeschädigt. (Maus)
- [ ] Beenden mitten im Strich (auf demselben Weg): keine Aktion, keine Spur bleibt zurück. Offen: nicht geprüft.

## Prüfung 4: Autostart

- [x] Ab Werk ist „Bei Anmeldung starten“ ohne Häkchen. (Skript)
- [ ] Einschalten setzt das Häkchen. Nach Abmelden und Anmelden läuft Gesto mit Icon. Offen: Häkchen und Registry-Eintrag stimmen (Skript). Der Start bei der Anmeldung ist nicht geprüft, weil dafür das Kennwort nötig ist.
- [ ] Ausschalten entfernt das Häkchen. Nach Abmelden und Anmelden läuft Gesto nicht. Offen: nicht geprüft.
- [x] Autostart einschalten, Gesto beenden, die EXE verschieben und neu starten: Das Häkchen ist aus. Einschalten trägt den neuen Pfad ein. Prüfen mit `reg query HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v Gesto`. (Skript)

## Prüfung 5: Einzelinstanz und erhöhte Rechte

- [ ] Ein zweiter Start endet still: ein Prozess, ein Icon, keine Meldung. Offen: Es bleibt bei einem Prozess (Skript). Ob kurz eine Meldung erscheint, hat niemand beobachtet.
- [x] Gesto als Administrator starten und das Icon anklicken: Das Menü öffnet und schließt wie ohne erhöhte Rechte. (Skript)
- [ ] Die EXE in einen Ordner legen, den beide Nutzer lesen können, etwa unter `C:\Users\Public`. Per Benutzerwechsel einen zweiten Windows-Nutzer anmelden und Gesto auch dort starten: Beide haben ein eigenes Icon. Pausiert der eine, wirken Striche beim anderen weiter. Offen: nicht geprüft, dafür ist die Anmeldung eines zweiten Nutzers nötig.
- [x] Während die erste Instanz erhöht läuft, ohne erhöhte Rechte ein zweites Mal starten: Der zweite Start endet still. (Skript)

## Prüfung 6: Taskleiste und Anzeige

Nach jedem Neustart des Explorers gilt: Das Icon erscheint wieder, genau einmal und im richtigen Zustand, und das Menü öffnet.

- [x] Explorer im Task-Manager neu starten, einmal aktiv und einmal pausiert. (Skript, der Explorer-Prozess wurde beendet; pausiert zusätzlich mit der Maus bestätigt)
- [x] Explorer neu starten, während das Menü offen ist: In PowerShell `Start-Sleep 5; taskkill /F /IM explorer.exe; Start-Process explorer.exe` starten und in den 5 s das Menü öffnen. Das Icon muss spätestens nach dem Schließen des Menüs wieder da sein. (Skript) Das Menü blieb offen und ließ sich mit Esc schließen.
- [x] Explorer neu starten, während Gesto als Administrator läuft. (Skript)
- [ ] PowerShell und eine App mit Geste öffnen, dann den Explorer beenden und Gesto über den Task-Manager starten: Ein Strich wirkt auch ohne Icon. Ohne weitere Eingaben ist die CPU-Zeit nach 40 s und nach 100 s gleich. Dann den Explorer starten: Das Icon erscheint, und das Menü öffnet. Offen: CPU-Zeit nach 40 s und 100 s gleich (31,25 ms), nach dem Start des Explorers ein Icon, das Menü öffnet (Skript). Der Strich ohne Icon ist nicht geprüft.
- [x] Explorer im Ressourcenmonitor anhalten, Gesto aus einer vorher geöffneten PowerShell starten, den Explorer nach etwa 10 s fortsetzen: genau ein Icon, und das Menü öffnet. Gelingt das Anhalten nicht, den Punkt offen lassen und vermerken. (Skript, angehalten über `NtSuspendProcess`)
- [ ] Skalierung von 100 % auf 150 % und zurück: ein Icon, scharf, in passender Größe. Offen: nicht geprüft.
- [ ] Nach der Anmeldung mit Autostart ist das Icon da. Offen: nicht geprüft, wie bei Prüfung 4.

## Prüfung 7: Fehlermeldung

Eine Fehlermeldung lässt sich so erzeugen: die EXE so ablegen, dass ihr voller Pfad 259 Zeichen lang ist (mit den Anführungszeichen mehr als 260), und den Autostart einschalten. Gelingt das nicht, beide Punkte offen lassen und vermerken.

- [ ] Es erscheint „Der Anmeldestart konnte nicht geändert werden“ mit dem Fehler `0x800700CE`, auf deutschem Windows auf Deutsch. Danach ist „Bei Anmeldung starten“ ohne Häkchen, und Gesten wirken weiter. Offen: Meldung, Fehlercode und Häkchen stimmen (Skript). Ob Gesten danach weiter wirken, ist nicht mit einem Strich geprüft.
- [x] Klick auf das Icon bei offener Fehlermeldung: Das Menü öffnet erst nach dem Schließen der Meldung. (Skript)

## Prüfung 8: Messwerte

In PowerShell messen:

```powershell
Get-Process gesto | Select-Object CPU, WorkingSet64, PrivateMemorySize64
```

| Zeitpunkt | CPU gesamt (s) | WorkingSet64 (Byte) | PrivateMemorySize64 (Byte) |
|---|---|---|---|
| Aktiv nach dem Start, Beginn | 0,015625 | 12795904 | 2252800 |
| Aktiv nach dem Start, 60 s später ohne Eingaben | 0,015625 | 12775424 | 2220032 |
| Aktiv nach den ersten Strichen, Beginn | 0,71875 | 27594752 | 5304320 |
| Aktiv nach den ersten Strichen, 60 s später | 0,71875 | 27398144 | 5222400 |
| Pausiert, Beginn | 0,75 | 27320320 | 5169152 |
| Pausiert, 60 s später ohne Eingaben | 0,75 | 27369472 | 5242880 |

Grenzen:

- [x] 0 s CPU in 60 s Leerlauf, aktiv.
- [x] 0 s CPU in 60 s Leerlauf, pausiert.

Werden Grenzen verfehlt, die Werte melden und entscheiden lassen, nichts eigenmächtig umbauen.

## In der VM nicht prüfbar

Das Menü auf einem Bildschirm links vom Hauptschirm und mehrere Monitore mit gemischter Skalierung (Issue #17), echtes x64 (Issue #33). Ein gescheitertes Fortsetzen der Gesten und ein abgelehnter Wechsel zwischen aktivem und blassem Icon lassen sich nicht gezielt auslösen.
