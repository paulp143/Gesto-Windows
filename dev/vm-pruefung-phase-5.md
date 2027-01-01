# VM-Prüfung Phase 5: Einstellungen, Profile, Auslöser und Ausnahmen

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Striche und Klicks macht ein Mensch mit der Maus, weil Gesto injizierte Ereignisse ignoriert. Geprüft wird der Release-Build aus der CI (Artefakt `gesto-aarch64-pc-windows-msvc`).

Die Punkte stammen aus [docs/settings.md](../docs/settings.md) und dem Plan in `tasks/plan-phase-5.md`. Ein Häkchen setzt nur, wer den Punkt selbst gesehen hat. Offene Punkte bleiben offen und bekommen den Grund dazu.

## Stand

Manuell geprüft am 28.12.2026 mit dem Build von Commit `651b504` (CI-Lauf 52275186573). Rückmeldung: Alles funktioniert wie erwartet. Die Häkchen unten sind nicht einzeln gesetzt, weil die Rückmeldung pauschal war.

## Voraussetzungen

- Eine Maus mit Seitentasten für X1 und X2. Ohne sie sind diese Punkte offen.
- `gesto.exe` läuft **ohne** Administratorrechte, außer wo ein Punkt es anders verlangt.
- Ein Editor für `settings.json`, zum Beispiel Notepad. Für die Profile ein Ordner `%APPDATA%\Gesto\profiles`.

## Prüfung 1: Start ohne Einstellungen

- [ ] Ohne `settings.json` verhält sich Gesto wie in Phase 4: Strich mit rechts, Standardgesten, kein Fehler.
- [ ] Der Ordner `%APPDATA%\Gesto` ist nach dem Start da, `load-report.txt` ist leer.

## Prüfung 2: Änderung wirkt sofort

- [ ] Eine Geste in `settings.json` ändern und speichern: Die nächste Geste nutzt die neue Aktion, ohne Neustart.
- [ ] Mit Notepad speichern, das die Datei ersetzt: Die Änderung wirkt trotzdem.
- [ ] Eine kaputte Datei (fehlende Klammer): Die letzte gültige Fassung bleibt aktiv, `load-report.txt` nennt den Fehler.
- [ ] Die Datei wieder korrigieren: Die Änderung wirkt.

## Prüfung 3: Eigenes Profil

- [ ] `profiles\work.json` für eine vorhandene App (z. B. `explorer.exe`) anlegen: Das Profil ersetzt das mitgelieferte, der Bericht sagt es.
- [ ] Eine neue App (z. B. `notepad.exe`) mit eigenem Profil: Die Geste wirkt nur dort.
- [ ] Die Datei löschen: Das mitgelieferte Profil gilt wieder.

## Prüfung 4: Pause bleibt

- [ ] Gesten pausieren, Gesto beenden und neu starten: Die Pause gilt noch, das Icon zeigt „Gesten pausiert“.
- [ ] `gesturesEnabled` in der Datei auf `true` setzen: Die Gesten sind wieder aktiv, ohne Neustart.

## Prüfung 5: Einstellungsordner öffnen

- [ ] Im Tray „Einstellungsordner öffnen“ wählen: Der Ordner öffnet sich im Explorer.
- [ ] Den Ordner löschen, dann im Tray öffnen: Er wird neu angelegt, und eine danach angelegte Datei wirkt.

## Prüfung 6: Auslöser

- [ ] Mitte (`"button": 2`): Strich löst die Geste aus, Klick wiederholt die mittlere Taste.
- [ ] X1 und X2 (`"button": 3` und `4`) mit einer Maus mit Seitentasten: Strich löst aus, Klick wiederholt die Seitentaste.
- [ ] Links mit Strg (`"button": 0, "modifiers": ["control"]`): Strich löst aus, Klick mit Strg bleibt Strg+Klick.
- [ ] Mit Strg und Umschalt zugleich gedrückt: die Geste löst nicht aus, der Klick geht durch.
- [ ] Vertauschte Maustasten in Windows: Der Auslöser bleibt die logische Taste.

## Prüfung 7: Alt als Auslöser

Die Ergebnisse vom Test in Task 13 sind bekannt. Hier wird die fertige Umsetzung geprüft.

- [ ] Alt + linke Taste, Strich: Das Kürzel kommt an, die Menüleiste im Explorer bleibt zu.
- [ ] Dasselbe in VS Code. Offen, bisher nicht geprüft.
- [ ] Dasselbe in einem klassischen Programm: Menüleiste bleibt zu, Alt hängt danach nicht.
- [ ] Alt + Umschalt (Layoutwechsel) mit Alt als Auslöser: Keine Taste hängt.
- [ ] Einrastfunktion (Umschalt fünfmal drücken) während eines Alt-Auslösers. Offen, bisher nicht geprüft.
- [ ] AltGr: Strg wird nach dem Loslassen neu gedrückt, das Kürzel tippt keinen Text. Bekannt aus Task 13, hier mit Gesto prüfen.
- [ ] Rechte Alt-Taste als Auslöser (auf AltGr-Layouts wie Deutsch hält Windows zugleich Strg, dann braucht der Auslöser `"control"` und `"option"`): Das Kürzel kommt an.
- [ ] Rechte Alt-Taste als Auslöser ohne AltGr-Layout (`"button": 1, "modifiers": ["option"]`, mit der rechten Alt-Taste gehalten): Das Kürzel kommt an, nur die rechte Taste wird losgelassen und wieder gedrückt.
- [ ] Linke und rechte Alt-Taste zugleich gehalten: Beide werden losgelassen und danach wieder gedrückt, die Menüleiste bleibt zu.
- [ ] Rechte Strg-Taste als Auslöser-Zusatz (`"modifiers": ["control"]`): Das Kürzel kommt ohne die rechte Strg-Taste an, und die Taste ist danach wieder gedrückt.

## Prüfung 8: Ausnahmen

- [ ] `disabledApps` mit `explorer.exe`: Ziehen mit rechts im Explorer geht durch, ohne Geste.
- [ ] Alt+Tab aus einer ausgenommenen App in eine andere: Die Gesten wirken dort wieder.
- [ ] Ein Eintrag mit `"paused": true` schließt die App nicht aus.
- [ ] Ein Fenster mit Administratorrechten vor einer ausgenommenen App. Offen, abhängig von der Windows-Grenze.

## Prüfung 9: Leerlauf und Hook

- [ ] Gesto läuft ohne Striche eine Minute: Der Prozess verbraucht keine messbare CPU-Zeit im Task-Manager.
- [ ] Der Hook bleibt schnell: Striche mit Zusatztaste und Ausnahmen fühlen sich ohne Verzögerung an.

## Ergebnis

Abweichungen melden, bevor weitergemacht wird. Jede offene Stelle nennt den Grund.
