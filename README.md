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

## Raspberry Pi 3

Der Pi 3 (Cortex-A53, 4 Kerne, **1 GB RAM**) reicht für einen kleinen Server unter Freunden.
Eine Portfreigabe ist wie überall nicht nötig (iroh, Relay über nivo-game.de).

**Betriebssystem: 64-Bit voraussetzen.** Raspberry Pi OS Lite **(64-bit)** oder Ubuntu
Server arm64. Die Images gibt es nur für `linux/amd64` und `linux/arm64`. Das 32-Bit-OS
(armv7) wird nicht unterstützt: Godot 4 bietet keinen fertigen armv7-Server, die
Rust-Erweiterung müsste zusätzlich gebaut werden, und viel Speicher sparen würde es nicht.
`install.sh` bricht auf armv7 mit einem Hinweis ab. Ohne Bildschirm einrichten, keinen
Desktop installieren (spart ~200 MB RAM). Eine gute SD-Karte (A1/A2) oder eine USB-SSD verwenden.

**Swap einrichten** (1–2 GB; ohne Swap beendet der Kernel bei Lastspitzen Container):

```bash
sudo dphys-swapfile swapoff && sudo sed -i 's/^#\?CONF_SWAPSIZE=.*/CONF_SWAPSIZE=1024/' /etc/dphys-swapfile && sudo dphys-swapfile setup && sudo dphys-swapfile swapon
```

Unter Ubuntu stattdessen `fallocate -l 1G /swapfile`, `mkswap`, `swapon` und einen Eintrag
in `/etc/fstab`. Wenn die SD-Karte geschont werden soll, `zram-tools` statt Swapdatei.

**Installation**: derselbe Befehl wie oben (`setup.sh`). Auf arm64 mit weniger als 1,5 GB
RAM wählt `install.sh` das **Pi-Profil** von selbst (oder `--pi`, abschalten mit `--kein-pi`):

- **nichts wird auf dem Pi gebaut.** Die Verwaltung kommt fertig aus
  `ghcr.io/sloppyhenry/nivo-city-verwaltung` (CI dieses Repos, amd64 + arm64), der
  Spielserver aus `ghcr.io/sloppyhenry/nivo-city-spielserver`. Ein Rust-Bau würde mehr als
  1 GB RAM brauchen. Solange die Pakete privat sind, `GITHUB_TOKEN` mit `read:packages`
  mitgeben. `--ohne-bauen` lädt das fertige Image auch auf anderen Rechnern.
- `deploy/docker-compose.pi.yml` wird über `COMPOSE_FILE` in `deploy/.env` eingebunden
  (gilt auch für `docker compose …` von Hand). Es setzt Speichergrenzen (Spielserver
  480 MB, MariaDB 200 MB, Verwaltung 160 MB, Caddy 64 MB, mit etwas Swap darüber;
  anpassbar über `PI_RAM_*`/`PI_SWAP_*` in `.env`) und
  eine kleine MariaDB-Konfiguration (`deploy/mariadb/klein.cnf`: 32 MB Pufferpool, ohne
  `performance_schema`). Die Verwaltung bekommt 2 tokio-Fäden.
- Der Spielserver läuft mit **30 Hz** statt 60 Hz (`NPC_FPS`, 10–120). Die Simulation
  rechnet mit der Framezeit, deshalb läuft sie gleich schnell. Ruckelt es trotzdem,
  `NPC_FPS=20` in `deploy/.env`.
- Vorgabe **6 Spieler** (`NPC_MAX`; in `/admin` änderbar).

Von Hand ohne `install.sh`:

```bash
cd deploy && echo 'COMPOSE_FILE=docker-compose.yml:docker-compose.pi.yml' >> .env
docker pull ghcr.io/sloppyhenry/nivo-city-verwaltung:latest && docker tag ghcr.io/sloppyhenry/nivo-city-verwaltung:latest nivo-city-verwaltung:latest
docker pull ghcr.io/sloppyhenry/nivo-city-spielserver:latest && docker tag ghcr.io/sloppyhenry/nivo-city-spielserver:latest nivo-city-server:latest
docker compose --profile spiel up -d
```

**Was zu erwarten ist** (Schätzung, noch nicht auf echter Pi-Hardware gemessen): Auf x86
braucht der Spielserver ohne Gäste ≈ 290 MB RAM und ≈ 48 % eines Kerns bei 60 Hz. Ein
A53-Kern ist pro Takt etwa 3–4-mal langsamer. Mit 30 Hz liegt die Last grob bei 60–100 %
eines Pi-Kerns. Damit sind **2–4 gleichzeitige Spieler** realistisch, mit 20 Hz eher bis 6.
Der Speicher reicht: Verwaltung und MariaDB brauchen zusammen etwa 150–250 MB, das System
ohne Desktop etwa 150 MB. HTTPS per Caddy (`--domain`) geht, braucht aber Portfreigaben
80/443. Ein Pi 4/5 mit 2 GB oder mehr ist deutlich entspannter: dort `--kein-pi` und nur
`--ohne-bauen`.

Prüfen: `docker stats --no-stream`, `vcgencmd measure_temp` (ab 80 °C taktet der Pi 3
herunter, Kühlkörper empfohlen).
