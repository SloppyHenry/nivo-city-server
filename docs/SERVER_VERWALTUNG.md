# Server-Verwaltung: Web-Oberfläche (Konzept)

Stand 2026-11-30. **Nichts davon ist gebaut.** Gehört zum Multiplayer (Etappe G12). Konten, Einladungen und Datenschutz: `docs/ANMELDUNG.md`.

## 1. Entschieden

- **2026-12-03:** Konten liegen zentral beim Koordinator, nicht mehr je Server (`ANMELDUNG.md`). Der Verwaltungsdienst je Server verwaltet Spielerdaten, Rollen, Bann, Whitelist, Regeln, Karten, Chat, Logs und Messwerte, aber keine Passwörter; Ausnahme lokale Konten im Offline-/LAN-Modus.

- Eine Web-Oberfläche, in der man den Server einstellt und Benutzer, Auslastung, Zahl der Spieler online usw. sieht.
- Sie kommt aus einem **eigenen Verwaltungsdienst** neben dem Spielserver (Abschnitt 4).
- Der Dienst wird in **Rust** geschrieben, die Datenbank ist **MariaDB** (oder verwandt).
- Betrieb **zuerst im Heimnetz, später auf gemieteten Servern**.
- Es gibt **mehrere Verwalter-Rollen** (Abschnitt 3).
- Am Server lassen sich **Name, Höchstzahl Spieler und weitere Regeln** einstellen (`docs/SERVERREGELN.md`).
- Die Verbindung zwischen Client und Server ist **verschlüsselt**.
- Zwei-Faktor gibt es **nur für die Verwaltung**, nicht für Spieler.
- Anmeldung im Browser zunächst mit **Benutzername und Passwort**. Zur **Zwei-Faktor-Anmeldung** wird man gedrängt: Sie ist freiwillig, ohne sie erinnert die Oberfläche regelmäßig.

Alles Weitere ist **Vorschlag**.

## 2. Seiten

| Seite | Inhalt |
|---|---|
| Übersicht | Spieler online (Zahl und Liste), Höchststand heute, Laufzeit, CPU, Arbeitsspeicher, Zeit je Server-Frame, Netzverkehr, freier Plattenplatz, letzte Fehler; Verlauf der letzten 24 Stunden |
| Benutzer | Suchen und filtern; Konto mit Figuren, Geld, Buchungen, zuletzt online; trennen, sperren, Rücksetz-Code, Datenauskunft, löschen |
| Einladungen | Codes erzeugen, Ablauf, verbraucht von, widerrufen |
| Einstellungen | E-Mail (SMTP, mit Testmail), Datenschutzhinweis, Aufbewahrungsfristen |
| Serverregeln | Name, Spielerzahl, Registrierung und alles Weitere aus `SERVERREGELN.md` |
| Rollen | Verwalter anlegen, Rolle vergeben, sperren |
| Protokoll | Anmeldungen, Fehlversuche, Aktionen der Verwaltung, Serverlog |
| Betrieb | Jetzt speichern, Sicherung, Nachricht an alle, Wartungsmodus, geordnet herunterfahren |

## 3. Rollen und Sicherheit

Vorschlag für die Rollen; die Rechte hängen an der Rolle und werden bei jeder Aktion vom Dienst geprüft.

| Recht | Betreiber | Administrator | Moderator | Beobachter |
|---|---|---|---|---|
| Übersicht sehen | ja | ja | ja | ja |
| Spieler trennen, sperren, Nachricht an alle | ja | ja | ja | – |
| Einladungen, Rücksetz-Code | ja | ja | – | – |
| Serverregeln, Betrieb (speichern, Wartung, Neustart) | ja | ja | – | – |
| Konten löschen, Datenauskunft, Geld buchen | ja | ja | – | – |
| E-Mail, Datenschutz, Verwalter und Rollen | ja | – | – | – |

### Verwalter-Konten

- Eigene Verwalter-Konten, getrennt von Spielerkonten.
- Beim Einrichten entsteht das erste Betreiber-Konto mit zufälligem Einmal-Passwort, das sofort geändert werden muss; es gibt kein Standardpasswort.

### Zwei-Faktor-Anmeldung

- Verfahren: TOTP (Authenticator-App), dazu 10 einmal nutzbare Wiederherstellungs-Codes. Passkeys später möglich.
- Ohne zweiten Faktor (Vorschlag für das „Nerven“): nach jeder Anmeldung ein Dialog „Jetzt einrichten“ / „Später“, danach alle 24 Stunden erneut; dauerhaft ein Hinweisband auf jeder Seite. Abschalten lässt sich das nur durch Einrichten.
- Die Benutzerliste zeigt, welche Verwalter ohne zweiten Faktor sind.
- Zurücksetzen: der Betreiber für andere; für den Betreiber selbst ein Befehl direkt am Server.
- Mit eingerichtetem Faktor wird er bei jeder neuen Anmeldung verlangt.

### Verschlüsselung

| Strecke | Schutz |
|---|---|
| Browser → Dienst | HTTPS, auch im Heimnetz; unverschlüsselte Aufrufe werden nur umgeleitet |
| Spiel → Dienst | HTTPS |
| Spiel → Spielserver | DTLS bzw. TLS (`NetLink`) |
| Dienst ↔ Spielserver und Datenbank | auf demselben Rechner lokal gebunden, über Rechnergrenzen mit TLS |

Es gibt keinen Rückfall auf unverschlüsselt. Die Rundfrage im Heimnetz (`SERVERLISTE.md`) ist offen lesbar, sie enthält nur öffentliche Angaben; ihnen wird erst nach der Zertifikatsprüfung beim Verbinden vertraut.

### Zugang und Schutz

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

### Technik

| Aufgabe | Vorschlag (Rust) |
|---|---|
| HTTP und Web-Oberfläche | `axum`, Seiten serverseitig erzeugt |
| Datenbank | MariaDB über `sqlx`, Schema in Migrationen im Repository |
| Passwörter, zweiter Faktor | `argon2`, `totp-rs` |
| E-Mail | `lettre` |
| TLS | `rustls` |

Versionen werden beim Bau festgelegt.

### Betrieb

| | Heimnetz (zuerst) | Gemieteter Server (später) |
|---|---|---|
| Zertifikat | eigenes Zertifikat; das Spiel merkt es sich beim ersten Verbinden und warnt bei Änderung | Domain mit Let's Encrypt |
| Erreichbar | nur im Heimnetz | Internet; Verwaltung nur über HTTPS, Datenbank nie von außen |
| Start | Dienst, MariaDB und Spielserver gemeinsam, z. B. mit Docker Compose | ebenso, damit der Umzug nur Konfiguration ändert |

**Skalierung (vorbereitet, betrieben zunächst auf einer Maschine):** Verwaltungsdienst und Koordinator laufen als zustandslose Instanzen; Sitzungen, Ratenbremse, Sperren und Mail-Warteschlange liegen in MariaDB. Dateien über eine Speicher-Schnittstelle (Verzeichnis jetzt, S3-kompatibel später). Hintergrundjobs und die Kopplung zum Spielserver übernimmt nur die Leader-Instanz (Lease-Tabelle in der Datenbank). Migrationen laufen einmal und idempotent, IDs sind UUIDs, Zeiten UTC, Lese- und Schreib-URL getrennt einstellbar. Jede Instanz bietet `/health`, `/ready`, `/metrics` (Prometheus), fährt bei SIGTERM geordnet herunter und schreibt JSON-Logs mit Instanz-ID. Probe: Compose-Variante mit zwei Instanzen hinter Caddy. Einzelheiten: `AUFTRAG_SPIELER.md`, Etappe G1e, „Skalierung“.

Adressen, Ports und Zugangsdaten stehen in einer Konfigurationsdatei bzw. Umgebungsvariablen, nie im Repository. Sicherungen von Datenbank und Spielständen gehören zum Betrieb.

## 5. Vorgeschlagene Schritte innerhalb G12

| Schritt | Inhalt |
|---|---|
| G12a | Dedizierter Server, `NetLink` verschlüsselt |
| G12b | Konten, Einladungen, Anmeldung, Figurenwahl, Passwort zurücksetzen |
| G12c | Web-Oberfläche, E-Mail, Datenschutz-Funktionen |
| G12d | Mehrere Spieler in einer Welt |

Öffentlich betrieben wird der Server erst, wenn G12b und G12c fertig sind.

## 6. Offen

1. Rollen und Rechte (Abschnitt 3) bestätigen.
