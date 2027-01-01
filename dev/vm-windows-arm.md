# Windows-11-ARM-VM auf dem Mac einrichten

Diese Anleitung richtet eine Windows-11-ARM-VM auf einem Apple-Silicon-Mac für Hook- und Overlay-Tests ein (Issue #2). Die VM ist die Testumgebung für Gesto-Windows.

## Voraussetzungen

- Mac mit Apple Silicon (M-Chip)
- mindestens 80 GB freier Speicher (die VM-Datei ist 64 GB groß)
- Empfehlung: 8 GB RAM für die VM, 4 CPU-Kerne

## 1. UTM installieren

UTM ist ein kostenloses Programm für virtuelle Maschinen auf dem Mac: <https://mac.getutm.app>

UTM herunterladen, in den Programme-Ordner ziehen und starten.

## 2. Windows-11-ARM64-ISO laden

Die ISO liegt auf <https://www.microsoft.com/software-download/windows11arm64>. Wähle die Sprache und lade die ARM64-Version herunter.

Die ISO ist für Apple Silicon. Eine x64-ISO läuft auf dem Mac nicht vernünftig.

Alternativ kannst du eine Evaluierungsversion (90 Tage) im Microsoft Evaluation Center herunterladen, ebenfalls als ARM64-ISO.

> Hinweis: Die Adresse und die Oberfläche der Seiten können sich ändern. Passt die Adresse nicht mehr, suche auf microsoft.com nach „Windows 11 ARM64 ISO“.

## 3. VM in UTM anlegen

1. In UTM auf „+“ klicken und „Virtualize“ wählen.
2. „Windows“ wählen.
3. „Boot from ISO“ aktivieren und die heruntergeladene ISO auswählen.
4. Hardware: 8 GB RAM, 4 CPU-Kerne.
5. Speicher: 64 GB.
6. Einen Namen vergeben, zum Beispiel `Gesto-Win11-ARM`, und speichern.

> Hinweis: Die Menüpunkte können je nach UTM-Version abweichen.

## 4. Windows installieren

1. VM starten.
2. Falls „Press any key to boot from CD or DVD“ erscheint, sofort eine Taste drücken.
3. Falls nur eine UEFI-Shell erscheint (`Shell>`), kann das Setup nicht starten. Nimm dann das Boot-Menü im UEFI: `exit` eingeben, „Boot Manager“ wählen und den CD-Eintrag auswählen.
4. Bei der Produktschlüssel-Frage „Ich habe keinen Product Key“ wählen. Die Installation läuft dann unaktiviert weiter. Für Tests reicht das. Einen Schlüssel aus dem Internet nicht verwenden.
5. Edition: „Windows 11 Pro“ wählen.
6. Benutzerdefiniert installieren und das Laufwerk mit dem nicht zugewiesenen Speicher auswählen.
7. Nach den Neustarts nicht die Taste für „Boot from CD“ drücken. Die VM startet dann von der Festplatte.
8. Konto- und Datenschutzfragen nach Wunsch beantworten.

## 5. Eingaben prüfen

- **Maus:** In der VM Maus bewegen und klicken. Die Maus wird von der VM eingefangen. Die Freigabe steht im UTM-Menü oben am Fenster.
- **Tastatur:** Tippe Doppelpunkt, Klammern und Zahlen. Passt das Layout nicht, stelle in Windows die Tastatur auf das Layout deines Macs ein.

## Tastaturlayout

Auf der UEFI-Shell kann der Doppelpunkt anders liegen als in Windows. Im Windows-Setup stellst du die Tastatur ein. Danach stimmen die Zeichen mit deinem Mac überein.

## Nicht eingerichtet

- Keine Ordnerfreigabe zwischen Mac und VM. Nur bei Bedarf einrichten, und nur für einen eigenen Ordner, nicht für den Benutzerordner.
- Keine Zugangsdaten im Repo. Für eine spätere Verbindung wird ein eigener Schlüssel angelegt.

## Stand

Diese Anleitung ist nach einer erfolgreichen Einrichtung geschrieben. Die Oberflächen-Schritte und Adressen habe ich nicht gegen die jeweils aktuelle Version geprüft.
