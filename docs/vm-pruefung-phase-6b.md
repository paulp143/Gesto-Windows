# VM-Prüfung Phase 6b: HUD beim Zeichnen

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Geprüft wird der Release-Build aus der CI (Artefakt `gesto-aarch64-pc-windows-msvc`), beide Programme liegen im selben Ordner. Gesto ignoriert künstliche Mausereignisse, deshalb braucht jeder Punkt eine echte Maus. Ein Häkchen setzt nur, wer den Punkt selbst gesehen hat.

## Stand

Noch nicht geprüft.

## Prüfung 1: Aussehen und Ort

- [ ] Das HUD steht unten in der Mitte über der Taskleiste und verdeckt sie nicht.
- [ ] Helles und dunkles Design: Kasten und Text passen, die Ecken sind sauber, der Text ist über hellem und dunklem Hintergrund lesbar.
- [ ] Bei 100 %, 150 % und 200 % Skalierung ist der Text scharf und nichts abgeschnitten.
- [ ] Windows auf Englisch: Aktionsnamen und „Too many directions“ sind englisch.

## Prüfung 2: Inhalt

- [ ] ↑← in einer App ohne Profil: erst `↑` mit drei Vorschlägen, dann `↑ ←` mit „Rückgängig“.
- [ ] ↑← in einem Browser: Das HUD nennt die Aktion des Browser-Profils.
- [ ] Eine Geste ohne Aktion zeigt ihre Pfeile ohne Aktionsnamen. Vorschläge stehen nur darunter, wenn es Fortsetzungen gibt.
- [ ] Eine abgeschaltete Aktion erscheint weder als Name noch als Vorschlag.
- [ ] Zu viele Richtungen: Der Hinweis erscheint und verschwindet beim Loslassen sofort.
- [ ] Ein Kürzel mit sehr langem Namen wird mit „…“ gekürzt, der Kasten bleibt im Bild.

## Prüfung 3: Ablauf

- [ ] Nach dem Loslassen bleibt das HUD gut eine halbe Sekunde, ohne Vorschläge.
- [ ] Ein neuer Strich in dieser Zeit ersetzt den Inhalt sofort.
- [ ] Ein Klick ohne Strich zeigt kein HUD, das Kontextmenü erscheint.
- [ ] Ein Klick auf die Stelle des HUD geht an die App darunter.
- [ ] Die aktive App behält den Fokus, das Kürzel kommt an.

## Prüfung 4: Schalter

- [ ] HUD in „Darstellung“ aus: Der nächste Strich zeigt nur die Spur, die Aktion läuft.
- [ ] Wieder an: Der nächste Strich zeigt das HUD. Der Stand übersteht einen Neustart von Gesto.
- [ ] Das Symbol des Abschnitts „HUD“ zeigt einen Bildschirm.

## Prüfung 5: Verbrauch

Werte aus dem Task-Manager, Seite „Details“, für `gesto.exe`. Der Vergleich ist derselbe Build mit ausgeschaltetem HUD nach einem Neustart von Gesto.

| Messwert | HUD aus | HUD an |
|---|---|---|
| Arbeitsspeicher nach dem Start | | |
| Arbeitsspeicher nach zehn Gesten | | |
| CPU im Leerlauf, eine Minute | | |
| CPU beim durchgehenden Zeichnen | | |

- [ ] Im Leerlauf verbraucht Gesto mit HUD keine messbare CPU-Zeit.
- [ ] Beim Zeichnen ist keine Verzögerung der Spur oder der Aktion zu spüren.

## Ergebnis

Abweichungen melden, bevor weitergemacht wird. Jede offene Stelle nennt den Grund. Mehrere Monitore mit verschiedener Skalierung sind in der VM nicht prüfbar (Issue #17).
