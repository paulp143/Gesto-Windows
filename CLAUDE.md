# CLAUDE.md – Gesto für Windows

Rust-Rewrite von Gesto für Windows 11 (x86_64 und aarch64). Eine Geste mit der Maus zeichnen, in jeder App eine Aktion auslösen, ohne Tastatur. Die Referenz für Gesten, Profile und Formate ist das Swift-Projekt Gesto (macOS und Linux).

**Status:** Phase 8 und 9 (v0.2.0), VM-Prüfung siehe `dev/vm-pruefung-phase-8.md`. Der Umfang steht in den Issues #70 und #81 mit Sub-Issues. Die Spec liegt lokal im Ordner `tasks/` und ist nicht im Repo.

## Priorität

1. **Performance vor Features.** Die App muss mit sehr wenig RAM und CPU auskommen. Der Hook-Pfad bleibt unter 1 ms: Der `WH_MOUSE_LL`-Hook tut nur drei Dinge: die Taste des Auslösers runter und hoch verschlucken (Standard rechts, einstellbar), das Ereignis in einen Ringpuffer schreiben und den Erkennungs-Thread wecken. Gelesen werden alle Maustasten, die Seitentasten über `mouseData`. Bewegung, injizierte und alle anderen Ereignisse gehen unverändert durch. Erkennung und `SendInput` laufen im Erkennungs-Thread. Die Spur zeichnet ein eigener Overlay-Thread, auf den der Hook nie wartet. Das HUD zeichnet ein weiterer Thread, auf den auch die Erkennung nie wartet.
2. Bei jeder Entscheidung zuerst prüfen, ob sie Performance kostet. Keine unnötigen Timer, keine Polling-Schleifen, wenn Events reichen.
3. Das Release-Profil ist auf Geschwindigkeit und kleine Binärgröße ausgelegt (LTO, `panic = "abort"`). Die Größe wird in der CI in die Step Summary geschrieben. Für `gesto-settings.exe` gilt eine Grenze von 10 MB, die CI scheitert darüber.

## Repo-Struktur

```
crates/gesto-core/  Bibliothek: Gestenerkennung, Profile, Aktionsmodell (plattformunabhängig)
crates/gesto-core/profiles/  Mitgelieferte App-Profile, einkompiliert
crates/gesto-core/tests/conformance/  Ein Test-Crate, das den Kern gegen die Originaldateien aus Gesto prüft
crates/gesto/       Win32-Adapter und Binary, ergibt gesto.exe (Hintergrundprozess)
crates/gesto/build.rs, icons/  Bettet die Icons beim Windows-Build in gesto.exe ein
crates/gesto-settings/  Einstellungsfenster mit egui, ergibt gesto-settings.exe (läuft nur, solange es offen ist)
crates/gesto-update/  Update-Helfer, ergibt gesto-update.exe (einziges Programm mit Netzwerkcode, läuft nur beim Prüfen und Installieren)
installer/          Inno-Setup-Skript, ergibt Gesto-Setup-X.Y.Z.exe für x64 und ARM64
scripts/            Messung, Installationstest, Lizenztexte, Release-Entwurf, Website-Prüfung
rust-toolchain.toml Fest gepinnte Toolchain
.github/workflows/  CI
dev/                Interne Doku (deutsch)
docs/               Website (GitHub Pages) und Doku für Nutzer (englisch), alles darin ist öffentlich abrufbar
```

## Architekturregeln

- **`gesto-core` darf nicht von Win32 abhängen** (kein `windows`-Crate), führt keine I/O aus und hat keinen Netzwerkzugriff. Der Kern läuft mit `cargo test` auf jeder Plattform, auch unter Linux in der CI.
- **Plattformschnittstellen hinter Traits**, aber erst, wenn ein zweiter Adapter (etwa ein Fake für Tests) existiert. Ein Trait ohne zweite Implementierung ist ein hypothetischer Seam.
- **Profile sind reine Daten** im Gesto-Format. Im Feld `bundleIdentifier` steht der kleingeschriebene EXE-Name, zum Beispiel `chrome.exe`.
- **Fixtures** aus Gesto werden bei einem festen Tag eingelesen, nie kopiert.
- **Kernänderungen** an GestoCore laufen im Gesto-Repo über Pull Requests, das neue Repo folgt ihnen nach.
- **Netzwerkcode nur im Update-Helfer.** Der Daemon bleibt ohne Netzwerkzugriff. Die CI prüft, dass nur `gesto-update.exe` `winhttp.dll` einbindet.
- **`unsafe` nur in der Win32-Schicht** (`crates/gesto` und `crates/gesto-update`), jeder Block mit einem `// SAFETY:`-Kommentar. `gesto-core` hat `#![forbid(unsafe_code)]`.
- **`eframe` und `wgpu` nur in `gesto-settings`**, nie in `gesto` oder `gesto-core`. Neue Win32-Aufrufe für das Fenster stehen als Module in `crates/gesto`, `gesto-settings` hat `#![forbid(unsafe_code)]`.

## Rust und Code-Stil

- Toolchain fest auf 1.100.1 (`rust-toolchain.toml`). Ein Update ist ein eigener PR, dabei wird `rust-version` angehoben.
- Edition 2024, Formatierung mit `rustfmt` (Standardeinstellungen).
- **Keine Abkürzungen durch Unterdrücken:** kein `#[allow]`, kein `#[expect]`, kein `#![allow]`, kein `#[ignore]` bei Tests. Warnungen sind Fehler (`-D warnings`). Ursachen beheben.
- Keine `dbg!`, `todo!`, `unimplemented!` und keine `print!`-Makros im Code. Der Hintergrundprozess hat keine Konsole, und Eingaben dürfen nie ausgegeben werden.
- **Sprache:** Quellcode, Tests, Kommentare, Bezeichner, Workflows und Konfigurationsdateien sind englisch. Diese `CLAUDE.md` und die interne Doku sind deutsch. `README.md` und öffentliche Doku sind englisch.
- Bestehende Kommentare, Docstrings und Tests nicht ohne Grund löschen oder kürzen.
- Die Visual-C++-Laufzeit ist fest eingebaut (`.cargo/config.toml`). Ein gesetztes `RUSTFLAGS` hebt das auf, die CI prüft es.

## Befehle

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked
cargo build --workspace --release --locked
```

Die Integrationstests von `gesto-core` vergleichen den Kern mit den Originaldateien aus Gesto v1.6.0. Sie lesen sie aus `GESTO_REFERENCE_DIR` (absoluter Pfad zur Wurzel des Gesto-Repos). Fehlt die Variable, schlagen die Tests fehl, sie werden nicht übersprungen. Lokal genügt ein Export des Tags nach `target/`, das Gesto-Repo bleibt dabei unverändert:

```bash
mkdir -p target/gesto-reference
git -C <Pfad-zum-Gesto-Repo> archive v1.6.0 | tar -x -C target/gesto-reference
export GESTO_REFERENCE_DIR="$PWD/target/gesto-reference"
```

In der CI checkt `ci.yml` Gesto zusätzlich aus. Der gepinnte Commit steht dort einmal als `GESTO_REFERENCE_SHA`.

Auf dem Mac liegt Rust unter `~/.cargo/bin`. Die Befehle oben laufen dort für den plattformunabhängigen Code. Windows-Code wird über die CI oder in der Windows-ARM-VM geprüft (siehe Issue #2).

## Verifikation

- Ergebnisse erst melden, wenn die CI für den betroffenen Stand grün ist. Fehlschläge mit Ausgabe nennen.
- Wenn etwas nicht gebaut oder ausgeführt werden kann, das klar sagen und nur die Teile als geprüft melden, die gelesen oder getestet wurden.
- Win32-Änderungen (Hook, Overlay, SendInput, Tray) werden in der VM und auf dem x64-PC manuell geprüft, weil sie keine automatische Naht haben.

## Bekannte Grenzen

- **Administratorfenster:** Windows verwirft die Tastenkürzel eines nicht erhöht laufenden Gesto dort und meldet das nicht. „Als Administrator starten“ hebt die Grenze auf, ist aber ein Sicherheitsrisiko.
- **Ziehen mit der rechten Taste** (etwa im Explorer oder in Spielen) geht nicht, solange sie ohne Zusatztaste der Auslöser ist, weil sonst jeder Strich als Geste gilt. Abhilfe: anderer Auslöser, App sperren oder pausieren.
- **Gehaltene Modifier:** Ist ein Modifier gedrückt, der nicht zum Kürzel gehört, wird nichts gesendet.
- **Injizierte Klicks** (Fernwartung, Automatisierung, Test per `SendInput`) lösen keine Gesten aus.
- **Spur auf einem Monitor:** Die Spur erscheint nur auf dem Monitor, auf dem der Strich beginnt, und endet an dessen Rand. Die Erkennung läuft weiter. Gemischte Skalierung ist auf echter Hardware ungeprüft (Issue #17).
- **Verlorenes Loslassen:** Kommt das Loslassen der rechten Taste nie bei Gesto an, bleibt der Strich offen, und die Spur kann bis zum nächsten Rechtsklick stehen bleiben. Das ist aus dem Code abgeleitet. Beim Sperren mit Win+L mitten im Strich trat es in der VM nicht auf: Nach dem Entsperren war die Spur weg.
- **Task-Manager-Sperre:** Ein dort deaktivierter Autostart wird nicht erkannt. Das Häkchen bleibt gesetzt, Gesto startet aber nicht bei der Anmeldung.
- **Pause mitten im Strich:** Das folgende Loslassen der rechten Taste geht an das Fenster darunter und kann ein Kontextmenü öffnen. Das ist aus dem Code abgeleitet.
- **Fokus nach dem Menü:** Wird das Tray-Menü mit Esc geschlossen, bleibt das unsichtbare Fenster von Gesto im Vordergrund. Nach der Wahl eines Eintrags gilt das vermutlich auch (aus dem Code abgeleitet). Kürzel erreichen die App darunter vermutlich erst nach einem Klick in ihr Fenster.
- **`taskkill` bei offenem Menü:** `taskkill` ohne `/F` schließt dann nur das Menü. Erst ein zweiter Aufruf beendet Gesto. Der Installer ist nicht betroffen, er schickt `WM_CLOSE` direkt an das Tray-Fenster.
- **Autostart-Format:** Wert `Gesto` unter `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, `REG_SZ`, voller Pfad in Anführungszeichen, höchstens 260 Zeichen einschließlich der Anführungszeichen. Der Installer schreibt genau das. Wer das Format ändert, muss auch `installer/gesto.iss` anpassen.
- **Autostart mit fremdem Administratorkonto:** Den Autostart nicht aus einer Instanz einschalten, die mit den Zugangsdaten eines anderen Kontos als Administrator gestartet wurde. Der Eintrag landet sonst in dessen Konto. Das ist aus dem Code abgeleitet.
- **Alt als Auslöser:** Die Maske `0xE8` hält das Menü geschlossen, in klassischen Programmen und im Explorer. Im neuen Windows-Editor bleiben die Tastenhinweise der Menüleiste offen. Das ist akzeptiert (Phase 5, Task 13).
- **Strg beim Klick:** Wer Strg vor der Maustaste loslässt, macht aus Strg+Klick einen einfachen Klick.
- **Store-Apps:** Sie können als `applicationframehost.exe` erscheinen. Ausnahmen für eine solche App greifen dann nicht, sie muss unter diesem Namen eingetragen werden.
- **Ausnahmen beim Wechsel:** Der erste Druck auf eine ausgenommene App kurz nach dem Wechsel zählt noch für die App davor.
- **Website-Sperre:** Der erste Druck direkt nach dem Wechsel von Browser, Tab oder Seite kann noch für den Stand davor zählen. Solange der Cursor in der Adressleiste steht, gilt der bisherige Stand. Wer die Leiste auf einer gesperrten Seite ganz leert, hat dort Gesten, bis die Seite neu geladen oder gewechselt wird. Ändert ein Browser den Aufbau seiner Adressleiste, greift die Website-Sperre dort nicht mehr. `www.` wird weggelassen, deshalb deckt `www.gov.uk` ganz `gov.uk` ab. Umlautdomains stehen in ihrer technischen Form (Punycode) in der Liste.
- **Einstellungen beim Speichern:** Tray, Einstellungsfenster und Editor schreiben dieselbe Datei. Eine Änderung, die genau zwischen Lesen und Schreiben eines anderen gespeichert wird, geht verloren. Die nächste Änderung wird übernommen.
- **Bildschirmleser:** Das Einstellungsfenster unterstützt keine. Die `eframe`-Funktion `accesskit` ist aus, weil sie die Programmdatei vergrößert. `settings.json` bleibt der Weg ohne Fenster.
- **Kürzelaufnahme:** Kombinationen, die Windows selbst abfängt (etwa Win+L), kommen im Einstellungsfenster nicht an.
- **Beide Programme nebeneinander:** Das Tray sucht `gesto-settings.exe` im Ordner von `gesto.exe`, und der Autostart aus dem Fenster zeigt auf `gesto.exe` im selben Ordner. Der Installer legt beide in denselben Ordner.
- **Namen im Installer:** `installer/gesto.iss` kennt Mutexe (auch `Local\Gesto.Update.Running` des Update-Helfers), die Fensterklasse des Trays und beide Fenstertitel der Einstellungen. Wer sie im Rust-Code ändert, muss sie dort nachziehen. Den deutschen Titel prüft kein CI-Test.
- **Setup als Administrator:** Das Setup lehnt „Als Administrator ausführen“ ab, weil Gesto sonst erhöht aus einem Ordner liefe, in den jedes Programm des Nutzers schreiben kann. Nicht erkannt wird es, wenn ein Standardnutzer dabei die Zugangsdaten des eingebauten Administratorkontos eingibt. Das Konto ist ab Werk aus. Das ist aus dem Code abgeleitet.
- **Zusatztaste:** Sie kann in einem sehr kurzen Zeitfenster hängen bleiben, bis man sie antippt. Das ist aus dem Code abgeleitet.
- **Fenster schließen per Geste:** Es trifft das aktive Fenster, nicht unbedingt das unter dem Strich. Programme ohne Rückfrage (etwa ein Terminal) sind dann sofort zu. Administratorfenster bleiben offen. Ob Startmenü, Suche oder Info-Center auf die Meldung reagieren, ist ungeprüft.
- **Gesto-Einstellungen per Geste:** Fehlt `gesto-settings.exe`, passiert nichts und es erscheint keine Meldung.
- **AltGr:** Beim Loslassen von AltGr löst Windows auch Strg. Ein Kürzel mit Strg drückt Strg deshalb nach dem Loslassen neu.
- **HUD beim Wechsel der App:** Wechselt die App mitten im Strich, zeigen Name und Vorschläge noch die alte App. Nach dem Loslassen steht dort, was wirklich ausgelöst wurde. Das ist aus dem Code abgeleitet.
- **HUD und verlorenes Loslassen:** Kommt das Loslassen nie an, bleibt das HUD wie die Spur bis zum nächsten Druck stehen. Das ist aus dem Code abgeleitet.
- **HUD und Taskleiste:** Blendet Windows die Taskleiste automatisch aus, kann das HUD sie beim Einblenden überdecken. Das ist aus dem Code abgeleitet.
- **Signaturschlüssel:** Geht er verloren, können sich installierte Versionen nicht mehr selbst aktualisieren. Der öffentliche Teil liegt in `installer/update-key.hex`.
- **Repo-Name:** Der Update-Helfer folgt bei der Abfrage keiner Weiterleitung. Wird das Repo umbenannt oder verschoben, finden installierte Versionen keine Updates mehr.

## Datenschutz

- Gesto erhebt und überträgt **keine Daten**. Keine Telemetrie, keine Analytics-Bibliotheken.
- Tastencodes, Texte und Eingaben werden **nie gespeichert, protokolliert oder übertragen**.
- Der Hintergrunddienst hat keinen Netzwerkzugriff. Die Update-Prüfung ist standardmäßig aus und liegt nur im Helfer. Eingeschaltet fragt er per HTTPS bei GitHub nach, ohne Cookies und Kennungen. Ein Setup lädt er nur nach „Jetzt installieren“. Adressen aus dem Browser werden nur im Speicher verglichen. Die Zwischenablage liest das Einstellungsfenster nur bei Strg+V.
- Einstellungen liegen unter `%APPDATA%\Gesto`, nur für den Nutzer lesbar, atomar geschrieben.
- Dritt-Abhängigkeiten und fremde GitHub-Actions nur mit Nutzen, Performance-Kosten und Freigabe. Actions werden per SHA gepinnt.
- macOS-spezifische Funktionen (Wrapped, Such-Menü, Accessibility-Lesen) gehören nicht zum Umfang.

## Workflow

Entwicklungsaufgaben laufen über die Skills `/plan` → `/build auto` → `/review` → `/ship`.

- **Plan:** Vor dem ersten Codezeichen einen Plan mit Dateipfaden, Signaturen, Tests und Verifikationsbefehlen erstellen. Auf Freigabe warten.
- **Build:** Im Red-Green-Refactor-Takt. Nach jedem Schritt die CI prüfen. Saubere, atomare Commits.
- **Review:** Vor jedem Merge.
- **Ship:** GO/NO-GO mit Rollback-Plan. Bei Änderungen an UI, UX, Styling oder Abläufen zuerst eine Zusammenfassung vorlegen und auf Freigabe warten.
- **Release:** Versionen folgen SemVer mit `0.x`-Regeln. Neues Verhalten für Nutzer erhöht `MINOR`, reine Fehlerbehebungen `PATCH`. Release-Notizen liegen auf Deutsch und Englisch gleich aufgebaut vor. Ein Tag `vX.Y.Z` auf `main` startet `release.yml` und legt einen Entwurf an. Version in `Cargo.toml` und Abschnitt in beiden ReleaseNotes-Dateien müssen vorher stimmen. Veröffentlicht wird von Hand. Der Job `sign` läuft in der GitHub-Umgebung `release`, die der Nutzer freigibt. Schlüssel und Ablauf stehen in `dev/update-signatur.md`.
- **Website:** Sie liegt in `docs/` und geht mit jedem Merge nach `main` online: https://paulp143.github.io/Gesto-Windows/. Vor jedem Release prüfen und anpassen, in der Regel durch einen Agenten: Funktionen, Gesten, Installation, Datenschutz. Nur Funktionen nennen, die im Release sind. `scripts/site/check.py` prüft Gesten, Links und dass nichts von fremden Servern geladen wird.

## Git

- Hauptbranch: `main`. Arbeit in Branches `feat/…`, `fix/…` oder `chore/…`, nicht direkt auf `main`.
- Commit-Nachrichten kurz und im Imperativ, englisch: `Add app key derivation`.
- Nur committen oder pushen, wenn darum gebeten wird.
- Commit-Autor ist immer die GitHub-noreply-Adresse (`<ID>+<Login>@users.noreply.github.com`), nie eine private Adresse.

## Repo-Sichtbarkeit

Das Repo ist **öffentlich**. Alles im Repo, in Issues, PRs, Kommentaren und Commit-Nachrichten ist öffentlich: keine Geheimnisse, keine persönlichen Daten, keine absoluten Pfade wie `/Users/…`, keine Hostnamen oder Geräte-IDs. Persönliche Notizen stehen in `CLAUDE.local.md`, das per `.gitignore` ausgeschlossen ist.

## Offene Entscheidungen

Diese Punkte sind noch nicht entschieden. Vor der Umsetzung nachfragen, nicht selbst festlegen:

- **Signierung:** unsigniert bis 1.0, die SmartScreen-Warnung wird in der Anleitung erklärt.
