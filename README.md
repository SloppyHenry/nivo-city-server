# Nivo City Server

Verwaltungsdienst für den Nivo-City-Spielserver (Rust, axum, MariaDB): Weboberfläche für Einstellungen, Benutzer, SMTP, Dashboard, Logs, Karten und Chat.

- Prüfen: `./tools/check.sh`
- Ausprobieren ohne Datenbank: `tools/server/verwaltung_dev.sh`
- Docker: `deploy/`, Doku: `docs/SERVER_VERWALTUNG.md`, `docs/SERVER.md`
- Farben der Oberfläche: `tools/server/palette_css.py` liest die Palette aus dem Spiel-Repo (`../nivo-city` oder `NIVO_GAME`).

## Installation auf einem Linux-Server

Ein Befehl, der die Eckdaten abfragt (Servername, Beschreibung, Höchstzahl Spieler, Karte, Registrierung, Domain für HTTPS, Eintrag in der Serverliste, Admin-Konto), Docker bei Bedarf installiert und alles als systemd-Dienst `nivo-city-server` startet:

```bash
curl -fsSL https://raw.githubusercontent.com/SloppyHenry/nivo-city-server/main/deploy/setup.sh | sudo bash
```

Solange das Repo privat ist, braucht der Download ein GitHub-Token mit Leserecht:

```bash
curl -fsSL -H "Authorization: Bearer $GITHUB_TOKEN" https://raw.githubusercontent.com/SloppyHenry/nivo-city-server/main/deploy/setup.sh | sudo GITHUB_TOKEN="$GITHUB_TOKEN" bash
```

Ohne Fragen (z. B. für Skripte) die Werte vorgeben und `NIVO_JA=1` setzen:

```bash
curl -fsSL https://raw.githubusercontent.com/SloppyHenry/nivo-city-server/main/deploy/setup.sh | sudo NIVO_JA=1 NPV_VORGABE_NAME="Mein Server" NPC_MAX=24 NIVO_DOMAIN=spiel.example.org NIVO_LISTE=j bash
```

- Installiert nach `/opt/nivo-city-server`, Geheimnisse und Angaben stehen in `deploy/.env` (nur root lesbar).
- Datenbank und Chats liegen verschlüsselt. **`deploy/.env` und `deploy/geheim/mariadb.key` mit sichern:** ohne sie sind Datenbank und Sicherungen unlesbar (Einzelheiten: `docs/SERVER.md`, Abschnitt 6).
- Die Angaben sind Vorgaben: Was später in der Weboberfläche (`/admin`) geändert wird, gilt.
- Server in der Serverliste melden sich beim zentralen Listendienst `https://nivo-game.de`.
- **Fernzugang ohne Portfreigabe** (`nivo-city/docs/server/RELAY.md`): Der Dienst hat ein
  iroh-Schlüsselpaar (`daten/server/iroh.key`, verschlüsselt mit `NPV_SCHLUESSEL`, mitsichern),
  meldet sich beim Koordinator an und bekommt einen Einladungscode `NIVO-XXXX-XXXX`
  (`/admin` → „Freunde einladen“). Spieler verbinden sich per QUIC direkt oder übers Relay;
  jeder Strom geht an den Spielserver (`NPV_SPIEL_WS`) bzw. an `/api/spiel`. Optional ein
  Serverpasswort (Argon2id, 5 Fehlversuche → 10 min Sperre, Zugangstoken 30 Tage).
  Variablen: `NPV_FERN` (UDP-Adresse oder `aus`), `NPV_VERMITTLUNG` (Standard
  `https://nivo-game.de`, `aus`), `NPV_RELAY_URL` (Standard `https://relay.nivo-game.de`, `aus`).
  Bei mehreren Instanzen den Fernzugang nur auf einer einschalten (gleicher Schlüssel).
- Der Spielserver kommt als fertiges Image `ghcr.io/sloppyhenry/nivo-city-spielserver` aus der CI des Spiel-Repos (privat: Token mit `read:packages`).
- Schon ausgecheckt: `sudo deploy/install.sh [--domain …] [--spiel]`, entfernen mit `sudo deploy/install.sh --entfernen [--daten-loeschen]`.
