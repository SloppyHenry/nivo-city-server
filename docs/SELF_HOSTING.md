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
available for `linux/amd64` and `linux/arm64`.

## Required values in `deploy/.env`

Never commit this file.

- `NPV_GEHEIMNIS` and `NPV_SCHLUESSEL`: at least 32 random characters each (`openssl rand -hex 32`)
- `MARIADB_PASSWORD`, `MARIADB_ROOT_PASSWORD`
- optional `NPV_ADMIN_NAME` and `NPV_ADMIN_PASSWORT` for the first operator account; without them a
  one-time setup code is printed to the log (`docker compose logs verwaltung`)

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
| `NPV_KOORDINATOR_URL` | Use central accounts from the coordinator; empty = local accounts | empty |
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
operator account or the setup code from the log.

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
