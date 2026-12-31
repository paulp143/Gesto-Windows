# Signatur der Updates

Das Setup wird im Release-Ablauf mit einem eigenen Schlüssel signiert. „Jetzt installieren“ startet nur ein Setup, dessen Signatur zum öffentlichen Schlüssel der laufenden Installation passt. Die Signatur ersetzt kein Zertifikat: Beim ersten Download von Hand warnt Windows weiterhin.

## Format

- ECDSA P-256 mit SHA-256.
- Signiert werden drei Zeilen: `Gesto-Setup`, die Version `X.Y.Z` und der SHA-256 des Setups in kleinen Hex-Zeichen, jede mit Zeilenende. Weil die Version dazugehört, geht ein altes Setup nicht als neues durch.
- `Gesto-Setup-X.Y.Z.exe.sig` enthält genau 64 Byte: `r` und `s` mit je 32 Byte.
- `installer/update-key.hex` enthält den öffentlichen Schlüssel als 130 Hex-Zeichen (`04`, X, Y).

## Der private Schlüssel

- Er liegt verschlüsselt an zwei Orten außerhalb des Repos, die Passphrase im Passwortmanager.
- Bei GitHub liegen beide als Secrets der Umgebung `release`: `UPDATE_SIGNING_KEY` und `UPDATE_SIGNING_KEY_PASSPHRASE`. Die Umgebung gilt nur für Tags `vX.Y.Z`, und jeder Zugriff braucht eine Freigabe.
- Vor der Freigabe prüfen: Stimmt das Tag, zeigt es auf den erwarteten Commit von `main`, und sind die übrigen Jobs grün?

## Schlüssel verloren

Installierte Versionen können sich nicht mehr selbst aktualisieren, denn sie kennen nur den alten Schlüssel. Es braucht einen neuen Schlüssel und einen Hinweis in den Release-Notizen, dass diese eine Version von Hand installiert werden muss.

## Schlüssel in fremden Händen

1. Beide Secrets löschen und keine Freigabe mehr erteilen.
2. Prüfen, ob ein fremdes Release oder eine ausgetauschte Datei auf der Release-Seite liegt. Der Schlüssel allein genügt für einen Angriff nicht, die Datei muss auch dort erscheinen.
3. Neuen Schlüssel erzeugen und eine Version damit veröffentlichen. Signiert man genau diese Version noch einmal mit dem alten Schlüssel, aktualisieren sich installierte Versionen selbst und kennen danach nur noch den neuen. Ob das vertretbar ist, hängt vom Vorfall ab.

## Grenzen

- Der Helfer folgt bei der Abfrage keiner Weiterleitung. Wird das Repo umbenannt oder verschoben, finden installierte Versionen keine Updates mehr.
- Wer Zugriff auf die Releases hat, kann eine ältere, aber echte Zwischenversion als neueste ausgeben. Die Signatur zeigt, dass das Setup von uns stammt, nicht, dass es die neueste Version ist.

## Von Hand prüfen

Im Ordner des Repos, mit Setup und `.sig` im selben Ordner:

    scripts/release/verify-setup-signature.sh 0.2.0 target/draft/Gesto-Setup-0.2.0.exe installer/update-key.hex
