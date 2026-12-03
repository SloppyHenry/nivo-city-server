# Lowlight Server

Verwaltungsdienst für den Lowlight-Spielserver (Rust, axum, MariaDB): Weboberfläche für Einstellungen, Benutzer, SMTP, Dashboard, Logs, Karten und Chat.

- Prüfen: `./tools/check.sh`
- Ausprobieren ohne Datenbank: `tools/server/verwaltung_dev.sh`
- Docker: `deploy/`, Doku: `docs/SERVER_VERWALTUNG.md`, `docs/SERVER.md`
- Farben der Oberfläche: `tools/server/palette_css.py` liest die Palette aus dem Spiel-Repo (`../lowlight` oder `LOWLIGHT_GAME`).
