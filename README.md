# Nivo City Server

Dedicated server setup for [Nivo City](https://github.com/SloppyHenry/nivo-city): Docker deployment
and the admin service (Rust, axum, MariaDB) with a web UI for settings, users, e-mail, dashboard,
logs, maps and chat, plus remote access for friends without port forwarding.

- Check: `./tools/check.sh`
- Try the web UI without a database: `tools/verwaltung_dev.sh`
- Docs: [self-hosting](docs/SELF_HOSTING.md), [admin service](docs/ADMIN_SERVICE.md),
  [remote access](docs/REMOTE_ACCESS.md); accounts and server list live in the
  [coordinator](https://github.com/SloppyHenry/nivo-city-coordinator)
- UI colors: `tools/palette_css.py` reads the palette from the game repository (`../nivo-city` or
  `NIVO_GAME`).

## Installation on a Linux server

One command that asks for the basics (server name, description, player limit, map, registration,
domain for HTTPS, public server list, admin account), installs Docker if needed and runs everything
as the systemd service `nivo-city-server`:

```bash
curl -fsSL https://raw.githubusercontent.com/SloppyHenry/nivo-city-server/main/deploy/setup.sh | sudo bash
```

Without questions (e.g. for scripts), pass the values and set `NIVO_JA=1`:

```bash
curl -fsSL https://raw.githubusercontent.com/SloppyHenry/nivo-city-server/main/deploy/setup.sh | sudo NIVO_JA=1 NPV_VORGABE_NAME="My server" NPC_MAX=24 NIVO_DOMAIN=play.example.org NIVO_LISTE=j bash
```

If the repository or the container images are private, pass a GitHub token with `read:packages`
as `GITHUB_TOKEN`.

- Installs to `/opt/nivo-city-server`; secrets and settings are in `deploy/.env` (readable by root
  only).
- The database and chats are encrypted. **Back up `deploy/.env` and `deploy/geheim/mariadb.key`**:
  without them the database and its backups are unreadable (see
  [self-hosting](docs/SELF_HOSTING.md#encryption)).
- The values you enter are defaults: whatever is changed later in the web UI (`/admin`) wins.
- Public servers report to the central server list at `https://nivo-game.de`.
- The game server image `ghcr.io/sloppyhenry/nivo-city-spielserver` comes from the game
  repository's CI.
- Already cloned: `sudo deploy/install.sh [--domain …] [--spiel]`; remove with
  `sudo deploy/install.sh --entfernen [--daten-loeschen]`.

## Remote access

No port forwarding needed. The admin service registers with the coordinator and gets an invite
code `NIVO-XXXX-XXXX` (`/admin` → "Freunde einladen"). Players enter the code in the game and
connect via QUIC, directly or through the relay. An optional server password keeps strangers out.
Details and settings: [remote access](docs/REMOTE_ACCESS.md).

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

## License

[MIT](LICENSE). The bundled fonts keep their own licenses (SIL OFL, see `assets/fonts/`).
