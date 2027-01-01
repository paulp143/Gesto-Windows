# VM-Prüfung Phase 8 und 9: Website-Sperre, Update-Helfer und Tutorial

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Ein Häkchen setzt nur, wer den Punkt selbst gesehen hat. Offene Punkte bleiben offen und bekommen den Grund dazu.

Stand: 30.12.2026. Abgehakt ist, was der Nutzer selbst in der VM gesehen hat (verwendeter Build nicht notiert). Alle anderen Punkte sind offen.

## Prüfung 1: Website-Sperre

- [x] Chrome, Edge, Firefox und Brave: Auf einer gesperrten Domain und einer Subdomain startet keine Geste.
- [x] Dasselbe in einem privaten Fenster jedes Browsers.
- [x] Der Rechtsklick öffnet dort das Kontextmenü, Ziehen mit der rechten Taste geht an die Seite.
- [x] Nach einem Tab-Wechsel und nach einer Navigation gilt spätestens beim zweiten Strich die neue Seite.
- [x] Tab-Wechsel mit Fokus in der Adressleiste: Der Stand ändert sich trotzdem, sobald die Seite wieder im Fokus ist.
- [x] Zwei Fenster desselben Browsers, auf verschiedenen Seiten: Jedes Fenster folgt seiner eigenen Seite.
- [x] Tippen in der Adressleiste ändert den Stand nicht, bis die Seite geladen ist.
- [x] Frisch gesperrte Domain bei Fokus in der Adressleiste: Der bisherige Stand gilt, bis die Leiste verlassen wird.
- [x] Adresse mit `?next=https://…` auf einer nicht gesperrten Seite: Gesten gehen, die Adresse im Parameter zählt nicht.
- [x] Neuer, leerer Tab: Gesten gehen.
- [ ] CPU von `gesto.exe` und Browser bei einer Seite, die ihren Titel jede Sekunde ändert: Werte notieren, mit leerer und mit gefüllter Liste.
- [x] Browser angehalten (Ressourcenmonitor, „Prozess anhalten“): Die Maus bleibt flüssig.

## Prüfung 2: Domains im Einstellungsfenster

- [x] Eine Adresse aus dem Browser kopieren und mit Strg+V einfügen: Gespeichert wird nur die Domain.
- [x] Leere und ungültige Eingaben zeigen einen Hinweis, doppelte entstehen nicht.
- [x] Hinzufügen und Entfernen wirken ohne Neustart. Eine lange Liste scrollt.

## Prüfung 3: Update-Prüfung und Hinweis

- [x] Nach der Installation ist der Schalter aus und „Jetzt prüfen“ grau.
- [x] Schalter an: „Jetzt prüfen“ zeigt ein Ergebnis, ohne Netz einen verständlichen Fehler.
- [ ] Neue Version beim Start: Benachrichtigung und Tray-Eintrag. Beide öffnen den Update-Abschnitt.
- [ ] Nach einem zweiten Start kommt keine zweite Benachrichtigung, der Tray-Eintrag bleibt.
- [ ] Klick auf die Meldung im Benachrichtigungscenter: Verhalten notieren.

## Prüfung 4: Echtes Update

- [x] „Jetzt installieren“: Fortschritt, Rückfrage, danach läuft die neue Version. *31.12.2026: von 0.1.0 (mit der Behebung aus #96) auf das veröffentlichte 0.2.0.*
- [ ] Einstellungen und Autostart sind unverändert.
- [ ] Abbrechen beim Laden: Die alte Version läuft weiter, es bleibt keine Datei zurück.
- [ ] Falsche Signatur: Es wird nichts installiert, die Meldung nennt die Release-Seite.
- [ ] Gesto läuft als Administrator: verständliche Meldung, nichts ist verändert.
- [ ] Die Neuerungen erscheinen danach genau einmal.

## Prüfung 5: Tutorial

Die Häkchen hier stammen vom 30./31.12.2026 und gelten für das alte Design. Seit PR #97 sieht das Tutorial anders aus: Aussehen in Deutsch und Englisch, hell und dunkel, ist neu zu prüfen.

- [x] Neuinstallation ohne `%APPDATA%\Gesto`: Das Tutorial erscheint von selbst.
- [x] Alle Übungen mit rechter, mittlerer und einer Seitentaste und mit einer Zusatztaste, auch Alt.
- [x] Während der Übung passiert in anderen Fenstern nichts, nach dem Wechsel dorthin gehen Gesten.
- [x] Übungsfenster sichtbar, aber nicht vorne: Der Hinweis „Klick zuerst in dieses Fenster.“ erscheint, und Ziehen im Fenster dahinter löst nichts aus.
- [x] Gesto pausiert oder beendet: Der Hinweis mit Knopf erscheint, der Knopf wirkt.
- [x] Der Schalter für Updates im Rundgang wirkt.
- [x] Überspringen und Schließen: Das Tutorial kommt nicht wieder. In „Allgemein“ lässt es sich neu starten.
- [x] Update von v0.1.0 mit unveränderten Einstellungen: kein Tutorial, die Neuerungen erscheinen einmal.
- [x] Deutsch und Englisch.

## Ergebnis

Abweichungen melden, bevor weitergemacht wird. Jede offene Stelle nennt den Grund.
