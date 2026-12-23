# Self-hosting

How to run a dedicated Nivo City server with Docker. The quick way is `deploy/setup.sh` (see the
[README](../README.md)); this page explains what it sets up and how to do it by hand.

## Components

`deploy/docker-compose.yml` starts:

| Service | Image | Purpose |
|---|---|---|
| `spielserver` (profile `spiel`) | `nivo-city-server:latest` | The headless Godot game server |
| `verwaltung` | `nivo-city-verwaltung:latest` | Admin service: web UI, game API, remote access ([ADMIN_SERVICE.md](ADMIN_SERVICE.md)) |
| `mariadb` | `mariadb:11` | Database of the admin service |
| `caddy` (profile `wss`) | `caddy:2` | TLS for `wss://` and `https://` |

The game server image is built in the game repository ([nivo-city](https://github.com/SloppyHenry/nivo-city):
`tools/server/export.sh`, `deploy/Dockerfile`); its CI publishes
`ghcr.io/sloppyhenry/nivo-city-spielserver`. The admin service image is built from this repository
(`deploy/Dockerfile.verwaltung`, CI image `ghcr.io/sloppyhenry/nivo-city-verwaltung`). Both are
available for `linux/amd64` and `linux/arm64`. `latest` is always the newest version tag; builds between
releases are published as `probe`.

## Required values in `deploy/.env`

Never commit this file.

- `NPV_GEHEIMNIS` and `NPV_SCHLUESSEL`: at least 32 random characters each (`openssl rand -hex 32`)
- `MARIADB_PASSWORD`, `MARIADB_ROOT_PASSWORD`
- optional `NPV_ADMIN_NAME` and `NPV_ADMIN_PASSWORT` for the first operator account; without them the
  web interface asks for name and password on first visit, two-factor can be added right after

## Game server settings

| Variable | Default | Meaning |
|---|---|---|
| `NPC_PORT` | `24560` | Port in the container and on the host |
| `NPC_MAP` | `neontal` | Map: `neontal` or a folder name under `karten/` in the volume |
| `NPC_WORLD` | same as the map | Name of the saved world |
| `NPC_MAX` | `16` | Maximum number of players |
| `NPC_BIND` | `0.0.0.0` | Host address; `127.0.0.1` if only the proxy should reach it |
| `NPC_DOMAIN` | `spiel.example.org` | Domain for Caddy |
| `NPC_FPS` | `60` | Server tick rate (10–120); the Pi profile uses 30 |

The volume `weltstand` is mounted at `/data`. Under `godot/app_userdata/Nivo City/` it holds:

- `server/<world>/welt.json`: clock, players, money, positions, token hashes
- `karten/<name>/`: custom maps. Players without the map download it from the server when joining.

The container runs as uid 10001, restarts on failure and counts as healthy once it answers a
WebSocket handshake.

## Admin service settings

| Variable | Meaning | Default |
|---|---|---|
| `NPV_WEB` | Web UI and APIs | `127.0.0.1:24561` (`0.0.0.0:24561` in the image) |
| `NPV_BIND`, `NPV_PORT` | Host address and port of the web UI in compose | `127.0.0.1`, `24561` |
| `NPV_KOPPLUNG` | Link to the game server (never expose it) | `127.0.0.1:24562` |
| `NPV_DB` / `NPV_DB_LESEN` | `mysql://…` (or `datei:<path>` for development); read URL for a replica | – / same as `NPV_DB` |
| `NPV_DATEN` | User data folder of the game server (maps, `server/einstellungen.json`) | `daten` |
| `NPV_INSTANZ` | Instance ID in logs and for the leader lease | random |
| `NPV_LOG` | `json` or `text` | `json` |
| `NPV_PROXY` | `1`: trust `X-Forwarded-For` from the proxy | `0` (`1` in the image) |
| `NPV_KOORDINATOR_URL` | Coordinator for central accounts (always on); empty = default | `https://nivo-game.de` |
| `NPV_FERN` | UDP address for remote access, or `aus` | `0.0.0.0:24563` |
| `NPV_VERMITTLUNG` | Coordinator for invite codes, or `aus` | `https://nivo-game.de` |
| `NPV_RELAY_URL` | iroh relay, or `aus` | `https://relay.nivo-game.de` |
| `NPV_SPIEL_WS` | Where remote players are forwarded to | `ws://spielserver:24560` |
| `NPV_VORGABE_*` | Initial server settings (name, description, map, …); the web UI wins afterwards | empty |

## Home network

No TLS needed. Players enter the host's address, e.g. `192.168.1.5`, plus the port if it is not
the default. A listen server (Multiplayer → Host in the game) works the same way.

Without port forwarding, friends outside your network can join with the invite code shown in the
web UI (see [Remote access](../README.md#remote-access)).

## Internet with TLS

The game server itself speaks plain WebSocket; TLS ends at a reverse proxy with a regular
certificate. Players enter `wss://spiel.example.org`.

With Caddy (`deploy/Caddyfile`; the domain must point to the host, ports 80 and 443 open):

```bash
cd deploy && NPC_DOMAIN=spiel.example.org NPC_BIND=127.0.0.1 docker compose --profile spiel --profile wss up -d
```

With Traefik, a router for the domain with TLS and a service on `NPC_PORT` is enough; WebSockets
pass through without extra configuration.

The game server flag `--tls` (self-signed) is for tests only.

## Setup

Open `http://127.0.0.1:24561/admin/` on the server (or `https://<domain>/admin/` with the `wss`
profile; from another machine use `ssh -L 24561:127.0.0.1:24561 <server>`). Sign in with the first
operator account, or set name and password on the setup page.

- **E-mail:** SMTP access under "E-Mail" (the password is stored encrypted and never shown again).
- **Maps:** "Export" in the game's build mode creates `<name>.npkarte`; upload it under "Karten" and
  set it active (takes effect after a restart).
- **Server list:** set `oeffentlich`, `oeffentliche_adresse` (`wss://…`) and `listendienst` under
  "Einstellungen" to appear in the public list.
- **Old account files:** `docker compose run --rm verwaltung konten-uebernehmen <konten.json>`
  imports accounts from the old file format; passwords stay valid.

## Stopping and backups

`docker compose stop` ends the game server without a goodbye round; it saves whenever a player
leaves and at least every 5 seconds. A backup means copying the volumes `weltstand` and `datenbank`.

### Encryption

- **Database at rest:** MariaDB `file_key_management` (`deploy/mariadb/verschluesselung.cnf`)
  encrypts tables, redo log, temporary files, Aria and binlog. The key `deploy/geheim/mariadb.key`
  (format `1;<64 hex>`) is created by `install.sh` on the first run and never changes afterwards.
  Check with `SELECT * FROM information_schema.INNODB_TABLESPACES_ENCRYPTION`.
- **Application level:** the admin service derives one AES-256-GCM key per purpose from
  `NPV_SCHLUESSEL` via HKDF-SHA256 (`verwaltung/src/tresor.rs`). Encrypted are the file store
  (`NPV_DB=datei:…`), chat names and texts in MariaDB (columns with an `e1:` prefix), the server
  list token, the SMTP password and the iroh key. Maps and `server/einstellungen.json` stay readable
  because the game server reads them.
- **Back up both keys**, separately from the data: without `deploy/geheim/mariadb.key` the database
  and its backups are unreadable, without `NPV_SCHLUESSEL` the chats, the file store and the
  remote access key. Do not change them while data is encrypted with them.

## Operations

- `/health` (process alive), `/ready` (database reachable), `/metrics` (Prometheus)
- SIGTERM writes pending changes and exits.
- Scaling test with two instances behind Caddy:
  `docker compose -f docker-compose.skalierung.yml up -d --build`, then `tools/skalierung_probe.sh`.

## Updating: rebuild the game server too

Game rules live in the game's native library (`native/rust` in nivo-city). An update of the
admin service alone is not enough when a release adds messages (e.g. companion features):

1. Rebuild the library (`tools/native_build.sh` in nivo-city) and export the game server again
   (`tools/server/export.sh`), or pull the matching server image.
2. Restart game server and admin service together.

Without the new library the server runs, but shifts, phones, apps and messages refuse changes.

### Before the update: back up

A newer game server may convert the stored homes on its first start, and an older one cannot read
the result. Going back therefore needs a copy from before the update:

1. `docker compose stop`, so the world is saved and nothing changes any more.
2. Copy the volumes `weltstand` and `datenbank`, and both keys (see "Encryption").
3. Update the game server, then the games. Both need the same version; the server asks older
   games to update.

Before converting homes or moving them to other houses (after a map change) the game server also
keeps the old world next to the new one, in `server/<world>/` of the game data: as
`welt.sqlite.vor_masse_2` and `welt.sqlite.vor_umzug_<date>`. These cover only the world, not the
accounts, and `install.sh` itself makes no backup.

### Going back

1. `docker compose stop`.
2. Put the copies of both volumes back. Everything played since the update is lost.
3. Set the earlier game server image, e.g. `NIVO_SPIEL_IMAGE=ghcr.io/sloppyhenry/nivo-city-spielserver:0.7.2.1`,
   for `install.sh`; without it the script pulls `latest` again.

Without a copy of the volumes the world alone can still go back, with the server stopped: delete
`welt.sqlite`, `welt.sqlite-wal` and `welt.sqlite-shm`, then copy `welt.sqlite.vor_masse_2` to
`welt.sqlite`.

## Raspberry Pi 3

A Pi 3 (Cortex-A53, 4 cores, **1 GB RAM**) is enough for a small server among friends.

**Use a 64-bit OS**: Raspberry Pi OS Lite (64-bit) or Ubuntu Server arm64. The images only exist
for `linux/amd64` and `linux/arm64`; `install.sh` stops on armv7. Run it headless without a desktop
(saves about 200 MB RAM) and use a good SD card (A1/A2) or a USB SSD.

**Set up swap** (1–2 GB; without it the kernel kills containers under load):

```bash
sudo dphys-swapfile swapoff && sudo sed -i 's/^#\?CONF_SWAPSIZE=.*/CONF_SWAPSIZE=1024/' /etc/dphys-swapfile && sudo dphys-swapfile setup && sudo dphys-swapfile swapon
```

On Ubuntu use `fallocate -l 1G /swapfile`, `mkswap`, `swapon` and an entry in `/etc/fstab`
instead. To spare the SD card, use `zram-tools`.

**Installation** works with the same `setup.sh` command. On arm64 with less than 1.5 GB RAM,
`install.sh` picks the **Pi profile** by itself (force with `--pi`, disable with `--kein-pi`):

- Nothing is built on the Pi. Both images are pulled ready-made
  (`ghcr.io/sloppyhenry/nivo-city-verwaltung`, `ghcr.io/sloppyhenry/nivo-city-spielserver`);
  building Rust would need more than 1 GB RAM. Every other machine pulls the same images by default;
  `--bauen` builds the admin service locally instead.
- `deploy/docker-compose.pi.yml` is added via `COMPOSE_FILE` in `deploy/.env`. It sets memory
  limits (game server 480 MB, MariaDB 200 MB, admin service 160 MB, Caddy 64 MB, plus some swap;
  adjustable with `PI_RAM_*`/`PI_SWAP_*`) and a small MariaDB configuration
  (`deploy/mariadb/klein.cnf`).
- The game server runs at **30 Hz** instead of 60 (`NPC_FPS`). The simulation uses the frame time,
  so the game runs at the same speed. If it still stutters, set `NPC_FPS=20`.
- Default limit of **6 players** (`NPC_MAX`, changeable in `/admin`).

By hand, without `install.sh`:

```bash
cd deploy && echo 'COMPOSE_FILE=docker-compose.yml:docker-compose.pi.yml' >> .env
docker pull ghcr.io/sloppyhenry/nivo-city-verwaltung:latest && docker tag ghcr.io/sloppyhenry/nivo-city-verwaltung:latest nivo-city-verwaltung:latest
docker pull ghcr.io/sloppyhenry/nivo-city-spielserver:latest && docker tag ghcr.io/sloppyhenry/nivo-city-spielserver:latest nivo-city-server:latest
docker compose --profile spiel up -d
```

**What to expect** (measured on a Pi 3 Model B with 8 test clients, game 0.3.0 with the city
simulation in Rust): the game server idles at about 10 % of one core and needs about 30–45 % of one
core with **8 players**, about 200 MB RAM. Starting the server takes about a minute. A Pi 4/5 with
2 GB or more is much more relaxed: use `--kein-pi` there.

Monitor with `docker stats --no-stream` and `vcgencmd measure_temp` (the Pi 3 throttles from
80 °C, a heat sink helps).
