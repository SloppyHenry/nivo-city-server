# Lowlight Server

Verwaltungsdienst für den Lowlight-Spielserver (Rust, axum, MariaDB): Weboberfläche für Einstellungen, Benutzer, SMTP, Dashboard, Logs, Karten und Chat.

- Prüfen: `./tools/check.sh`
- Ausprobieren ohne Datenbank: `tools/server/verwaltung_dev.sh`
- Docker: `deploy/`, Doku: `docs/SERVER_VERWALTUNG.md`, `docs/SERVER.md`
- Farben der Oberfläche: `tools/server/palette_css.py` liest die Palette aus dem Spiel-Repo (`../lowlight` oder `LOWLIGHT_GAME`).

## Installation auf einem Linux-Server

Ein Befehl, der die Eckdaten abfragt (Servername, Beschreibung, Höchstzahl Spieler, Karte, Registrierung, Domain für HTTPS, Eintrag in der Serverliste, Admin-Konto), Docker bei Bedarf installiert und alles als systemd-Dienst `lowlight-server` startet:

```bash
curl -fsSL https://raw.githubusercontent.com/SloppyHenry/lowlight-server/main/deploy/setup.sh | sudo bash
```

Solange das Repo privat ist, braucht der Download ein GitHub-Token mit Leserecht:

```bash
curl -fsSL -H "Authorization: Bearer $GITHUB_TOKEN" https://raw.githubusercontent.com/SloppyHenry/lowlight-server/main/deploy/setup.sh | sudo GITHUB_TOKEN="$GITHUB_TOKEN" bash
```

Ohne Fragen (z. B. für Skripte) die Werte vorgeben und `LOWLIGHT_JA=1` setzen:

```bash
curl -fsSL https://raw.githubusercontent.com/SloppyHenry/lowlight-server/main/deploy/setup.sh | sudo LOWLIGHT_JA=1 NPV_VORGABE_NAME="Mein Server" NPC_MAX=24 LOWLIGHT_DOMAIN=spiel.example.org LOWLIGHT_LISTE=j bash
```

- Installiert nach `/opt/lowlight-server`, Geheimnisse und Angaben stehen in `deploy/.env` (nur root lesbar).
- Datenbank und Chats liegen verschlüsselt. **`deploy/.env` und `deploy/geheim/mariadb.key` mit sichern:** ohne sie sind Datenbank und Sicherungen unlesbar (Einzelheiten: `docs/SERVER.md`, Abschnitt 6).
- Die Angaben sind Vorgaben: Was später in der Weboberfläche (`/admin`) geändert wird, gilt.
- Server in der Serverliste melden sich beim zentralen Listendienst `http://nahero.de:24570`.
- Der Spielserver kommt als fertiges Image `ghcr.io/sloppyhenry/lowlight-spielserver` aus der CI des Spiel-Repos (privat: Token mit `read:packages`).
- Schon ausgecheckt: `sudo deploy/install.sh [--domain …] [--spiel]`, entfernen mit `sudo deploy/install.sh --entfernen [--daten-loeschen]`.
