# Server-Verwaltung: Web-Oberfläche (Konzept)

Stand 2026-11-30. **Nichts davon ist gebaut.** Gehört zum Multiplayer (Etappe G12). Konten, Einladungen und Datenschutz: `docs/ANMELDUNG.md`.

## 1. Entschieden

Eine Web-Oberfläche, in der man den Server einstellt und Benutzer, Auslastung, Zahl der Spieler online usw. sieht. Alles Weitere ist **Vorschlag**.

## 2. Seiten

| Seite | Inhalt |
|---|---|
| Übersicht | Spieler online (Zahl und Liste), Höchststand heute, Laufzeit, CPU, Arbeitsspeicher, Zeit je Server-Frame, Netzverkehr, freier Plattenplatz, letzte Fehler; Verlauf der letzten 24 Stunden |
| Benutzer | Suchen und filtern; Konto mit Figuren, Geld, Buchungen, zuletzt online; trennen, sperren, Rücksetz-Code, Datenauskunft, löschen |
| Einladungen | Codes erzeugen, Ablauf, verbraucht von, widerrufen |
| Einstellungen | Servername, Höchstzahl Spieler, Registrierung (`einladung`/`offen`), Figuren je Konto, E-Mail (SMTP, mit Testmail), Datenschutzhinweis, Aufbewahrungsfristen |
| Protokoll | Anmeldungen, Fehlversuche, Aktionen der Verwaltung, Serverlog |
| Betrieb | Jetzt speichern, Sicherung, Nachricht an alle, Wartungsmodus, geordnet herunterfahren |

## 3. Sicherheit

- Eigene Verwalter-Konten, getrennt von Spielerkonten, mit zweitem Faktor (TOTP).
- Standardmäßig nur vom Server selbst und aus dem Heimnetz erreichbar; von außen nur über HTTPS und bewusst freigeschaltet.
- Schutz gegen CSRF, Begrenzung der Anmeldeversuche, Sitzungen laufen ab.
- Nie anzeigen: Passwörter, Hashes, Tokens, das gespeicherte SMTP-Passwort.
- Geld ändert auch die Verwaltung nur über `Wallet` mit Grund `verwaltung`; jede Aktion steht mit Verwalter und Zeit im Protokoll.
- Löschen und Herunterfahren verlangen eine Bestätigung.

## 4. Aufbau

**Vorschlag: ein eigener Verwaltungsdienst neben dem Spielserver.**

```
Browser ── HTTPS ──► Verwaltungsdienst ── lokale Verbindung ──► Spielserver (Godot ohne Grafik)
                     Konten, Passwort-Hash, E-Mail,             Spielregeln, Figuren, Messwerte
                     Einladungen, Web-Oberfläche
Spiel   ── verschlüsselt ──► Anmeldung beim Dienst (Token) ──► Verbindung zum Spielserver mit Token
```

- Argon2id, SMTP, HTTPS und Sitzungen sind in üblichen Web-Sprachen fertig vorhanden; in Godot müsste man HTTP-Server und Mailversand selbst schreiben und das Hashen nachrüsten.
- Das Hashen bremst die Spielschleife nicht.
- Preis: zwei Programme, eine zweite Sprache, eine Schnittstelle dazwischen.

**Alternative:** alles im Godot-Server (ein Programm), mit GDExtension für Argon2id und eigenem HTTP und SMTP.

Der Vorschlag ändert gegenüber `ANMELDUNG.md` Abschnitt 3, wer Passwörter prüft: Das Spiel meldet sich beim Dienst an und zeigt dem Spielserver nur das Token. Wird er angenommen, ziehen Konten und Einstellungen zum Dienst; die Figuren bleiben beim Spielserver.

## 5. Vorgeschlagene Schritte innerhalb G12

| Schritt | Inhalt |
|---|---|
| G12a | Dedizierter Server, `NetLink` verschlüsselt |
| G12b | Konten, Einladungen, Anmeldung, Figurenwahl, Passwort zurücksetzen |
| G12c | Web-Oberfläche, E-Mail, Datenschutz-Funktionen |
| G12d | Mehrere Spieler in einer Welt |

Öffentlich betrieben wird der Server erst, wenn G12b und G12c fertig sind.

## 6. Offen

1. Eigener Verwaltungsdienst (Vorschlag) oder alles in Godot?
2. Sprache des Dienstes und wo er läuft.
3. Gibt es neben dem Betreiber weitere Rollen (z. B. Moderator ohne Servereinstellungen)?
