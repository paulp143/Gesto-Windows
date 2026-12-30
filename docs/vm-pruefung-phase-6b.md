# VM-Prüfung Phase 6b: HUD beim Zeichnen

Manuelle Prüfung in der Windows-11-ARM-VM. Die VM ist in [vm-windows-arm.md](vm-windows-arm.md) beschrieben. Geprüft wird der Release-Build aus der CI (Artefakt `gesto-aarch64-pc-windows-msvc`), beide Programme liegen im selben Ordner. Striche wurden per UTM-Befehl `input mouse click` ausgelöst. Windows wertet das als Hardware-Eingabe, Gesto reagiert darauf. Der SPICE-Dienst war dabei aus. Ein Häkchen setzt nur, wer den Punkt selbst gesehen hat.

## Stand

Geprüft am 29. und 30.12.2026 in der VM mit dem Build von `b444856`, außer der Lesbarkeit über unruhigem Hintergrund. Die wurde mit dem Build von `86421f8` am 30.12.2026 geprüft. Zwischen beiden liegen nur Doku, ein Test und die Deckkraft des HUD, die von 85 % auf 95 % erhöht wurde. Die Striche kamen per UTM-Befehl, jeweils nur Sekundenbruchteile lang. Das HUD wurde per Bildschirmaufnahme beobachtet. Das Gefühl beim Zeichnen wurde am 30.12.2026 mit dem Build von `86421f8` von Hand in der VM geprüft.

Offen sind: Skalierung über 100 % und Englisch. Die Gründe stehen jeweils bei den Punkten.

## Prüfung 1: Aussehen und Ort

- [x] Das HUD steht unten in der Mitte über der Taskleiste und verdeckt sie nicht.
- [x] Helles und dunkles Design: Kasten und Text passen, die Ecken sind sauber, der Text ist über hellem und dunklem Hintergrund lesbar.
  - Anmerkung: Auf reinem Weiß und Schwarz lesbar, Kasten und Ecken passen in beiden Designs (Build `b444856`, 85 % Deckkraft). Über unruhigen Seiten in Edge waren die Vorschläge damit schwer zu lesen. Mit 95 % (Build `86421f8`, 30.12.2026) sind sie dort in beiden Designs gut lesbar, der Hintergrund ist nur noch schwach zu sehen.
- [ ] Bei 100 %, 150 % und 200 % Skalierung ist der Text scharf und nichts abgeschnitten.
  - Offen: Nur 100 % geprüft. In der VM ist eine benutzerdefinierte Skalierung gesetzt, die sich nur mit Abmelden aufheben lässt.
- [ ] Windows auf Englisch: Aktionsnamen und „Too many directions“ sind englisch.
  - Offen: Nicht geprüft, in der VM ist nur Deutsch eingerichtet.

## Prüfung 2: Inhalt

- [x] ↑← in einer App ohne Profil: erst `↑` mit drei Vorschlägen, dann `↑ ←` mit „Rückgängig“.
- [x] ↑← in einem Browser: Das HUD nennt die Aktion des Browser-Profils.
  - Anmerkung: In Edge steht bei ↑← „Previous Tab“. Titel aus App-Profilen sind englisch, auch bei deutschem Windows.
- [x] Eine Geste ohne Aktion zeigt ihre Pfeile ohne Aktionsnamen. Vorschläge stehen nur darunter, wenn es Fortsetzungen gibt.
- [x] Eine abgeschaltete Aktion erscheint weder als Name noch als Vorschlag.
- [x] Zu viele Richtungen: Der Hinweis erscheint und verschwindet beim Loslassen sofort.
- [x] Ein Kürzel mit sehr langem Namen wird mit „…“ gekürzt, der Kasten bleibt im Bild.

## Prüfung 3: Ablauf

- [x] Nach dem Loslassen bleibt das HUD gut eine halbe Sekunde, ohne Vorschläge.
  - Anmerkung: Die Nachanzeige dauerte rund 0,6 s.
- [x] Ein neuer Strich in dieser Zeit ersetzt den Inhalt sofort.
- [x] Ein Klick ohne Strich zeigt kein HUD, das Kontextmenü erscheint.
- [x] Ein Klick auf die Stelle des HUD geht an die App darunter.
  - Anmerkung: Der Klick auf das sichtbare HUD kam im Fenster darunter an.
- [x] Die aktive App behält den Fokus, das Kürzel kommt an.

## Prüfung 4: Schalter

- [x] HUD in „Darstellung“ aus: Der nächste Strich zeigt nur die Spur, die Aktion läuft.
- [x] Wieder an: Der nächste Strich zeigt das HUD. Der Stand übersteht einen Neustart von Gesto.
- [x] Das Symbol des Abschnitts „HUD“ zeigt einen Bildschirm.

## Prüfung 5: Verbrauch

Werte aus PowerShell (`Get-Process`: `WorkingSet64`, `PrivateMemorySize64`, `TotalProcessorTime`) für `gesto.exe`. Der Vergleich ist derselbe Build mit ausgeschaltetem HUD nach einem Neustart von Gesto.

| Messwert | HUD aus | HUD an |
|---|---|---|
| Arbeitsspeicher nach dem Start | 13,3 MB | 13,2 MB |
| Arbeitsspeicher nach zehn Gesten | 21,9 MB (davon privat 4,7 MB) | 25,1 MB und 25,6 MB in zwei Läufen (davon privat 7,2 MB) |
| CPU im Leerlauf, eine Minute | nicht gemessen | 0 ms in 40 s |
| CPU beim durchgehenden Zeichnen | 516 ms in 12,1 s (rund 4 % eines Kerns) | 750 ms in 12,3 s (rund 6 %) |

Zum Vergleich, Build `main` vor dem HUD: 13,0 MB nach dem Start, 21,7 MB nach zehn Gesten (davon privat 4,6 MB).

Die CPU beim Zeichnen stammt aus je einem Lauf mit rund fünf kurzen Strichen pro Sekunde.

- [x] Im Leerlauf verbraucht Gesto mit HUD keine messbare CPU-Zeit.
- [x] Beim Zeichnen ist keine Verzögerung der Spur oder der Aktion zu spüren.
  - Anmerkung: Am 30.12.2026 mit dem Build von `86421f8` von Hand in der VM gezeichnet. Spur und HUD wirken flüssig.

## Ergebnis

Abweichungen melden, bevor weitergemacht wird. Jede offene Stelle nennt den Grund. Mehrere Monitore mit verschiedener Skalierung sind in der VM nicht prüfbar (Issue #17).
