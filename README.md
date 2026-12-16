# Nivo City Server

Your own always-on city for [Nivo City](https://github.com/SloppyHenry/nivo-city): the game server
in Docker plus an admin web UI (Rust, axum, MariaDB) for settings, weather, players, maps, chat,
logs and e-mail. Friends join via invite code – no port forwarding.

| | |
|---|---|
| ![Admin overview](docs/screenshots/overview.png) | ![Settings](docs/screenshots/settings.png) |

## Install (Linux, also Raspberry Pi)

```bash
curl -fsSL https://raw.githubusercontent.com/SloppyHenry/nivo-city-server/main/deploy/setup.sh | sudo bash
```

Asks for name, player limit, map, domain and admin account, installs Docker if needed and runs
everything as the systemd service `nivo-city-server`. The web UI is at `/admin`.

- Pulls ready-made images from ghcr.io (`nivo-city-spielserver`, `nivo-city-verwaltung`).
- Database and chats are encrypted: **back up `deploy/.env` and `deploy/geheim/mariadb.key`**.
- Unattended: `NIVO_JA=1` plus values, e.g. `NPV_VORGABE_NAME="My server" NIVO_DOMAIN=play.example.org`.
- Raspberry Pi 3 (64-bit OS, 1 GB RAM) gets a lean profile automatically.

More: [self-hosting & Pi](docs/SELF_HOSTING.md) · [admin service](docs/ADMIN_SERVICE.md) ·
[remote access](docs/REMOTE_ACCESS.md) · server list and accounts:
[coordinator](https://github.com/SloppyHenry/nivo-city-coordinator)

## Development

`./tools/check.sh` must print `ALL GREEN`. Try the web UI without a database:
`tools/verwaltung_dev.sh`.

## License

[MIT](LICENSE). Bundled fonts keep their own licenses (SIL OFL, see `assets/fonts/`).
