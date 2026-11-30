# Server-Verwaltung: Web-Oberfläche (Konzept)

Stand 2026-11-30. **Nichts davon ist gebaut.** Gehört zum Multiplayer (Etappe G12). Konten, Einladungen und Datenschutz: `docs/ANMELDUNG.md`.

## 1. Entschieden

- Eine Web-Oberfläche, in der man den Server einstellt und Benutzer, Auslastung, Zahl der Spieler online usw. sieht.
- Sie kommt aus einem **eigenen Verwaltungsdienst** neben dem Spielserver (Abschnitt 4).

Alles Weitere ist **Vorschlag**.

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

```
Browser ── HTTPS ──► Verwaltungsdienst ── lokale Verbindung ──► Spielserver (Godot ohne Grafik)
Spiel   ── HTTPS ──► Konten, Passwörter, E-Mail,               Spielregeln, Figuren, Messwerte
                     Einladungen, Web-Oberfläche
Spiel   ── verschlüsselt, mit Token ──────────────────────────► Spielserver
```

- **Dienst:** Konten, Argon2id, Tokens, Einladungen, E-Mail, Datenschutz-Funktionen, Verwalter-Konten, Web-Oberfläche.
- **Spielserver:** Regeln, Welt, Figuren, Geld. Er liefert dem Dienst Messwerte und Figurendaten und führt dessen Aufträge aus (trennen, löschen, speichern, herunterfahren).
- Die Schnittstelle zwischen beiden ist nur lokal erreichbar und durch ein gemeinsames Geheimnis geschützt. Nachrichten wie im Spiel: JSON mit Feld `typ`.
- Spieleinstellungen speichert der Spielserver, Konto-Einstellungen der Dienst; bearbeitet wird beides in der Web-Oberfläche.
- Konto löschen: Der Dienst sperrt sofort und löscht die Figuren beim Spielserver; ist der nicht erreichbar, holt er es nach.
- Der Dienst liegt im selben Repository (Vorschlag: `server/verwaltung/`) und startet zusammen mit dem Spielserver.

Wie sich das Spiel anmeldet: `ANMELDUNG.md` Abschnitt 3.

## 5. Vorgeschlagene Schritte innerhalb G12

| Schritt | Inhalt |
|---|---|
| G12a | Dedizierter Server, `NetLink` verschlüsselt |
| G12b | Konten, Einladungen, Anmeldung, Figurenwahl, Passwort zurücksetzen |
| G12c | Web-Oberfläche, E-Mail, Datenschutz-Funktionen |
| G12d | Mehrere Spieler in einer Welt |

Öffentlich betrieben wird der Server erst, wenn G12b und G12c fertig sind.

## 6. Offen

1. Sprache und Datenbank des Dienstes.
2. Wo Dienst und Spielserver laufen (eigener Rechner im Heimnetz oder gemietet), davon hängen Zertifikat und Erreichbarkeit ab.
3. Gibt es neben dem Betreiber weitere Rollen (z. B. Moderator ohne Servereinstellungen)?
