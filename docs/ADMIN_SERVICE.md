# Admin service

The admin service (`verwaltung/`, Rust with axum, sqlx and MariaDB) runs next to the game server.
It serves the web UI at `/admin/`, the game API at `/api/spiel`, and remote access via iroh.
Setup and configuration: [SELF_HOSTING.md](SELF_HOSTING.md).

## Architecture

```
Browser ── HTTPS ──► admin service ── local link (shared secret) ──► game server (headless Godot)
Game    ── HTTPS ──► /api/spiel            rules, world, characters, money, metrics
Game    ── ws:// / wss:// with token ───────────────────────────────► game server
Game    ── iroh (QUIC, direct or relay) ──► admin service ──────────► game server
```

- **Admin service:** player data, roles, bans, whitelist, mutes, invites, rules, maps, chat,
  logs, metrics, e-mail, admin accounts, web UI.
- **Game server:** rules, world, characters, money. It reports metrics to the admin service and
  carries out its commands (kick, delete, save, restart). The link (`NPV_KOPPLUNG`) is local only
  and protected by a shared secret; messages are JSON with a `typ` field.
- Sessions, rate limits, bans and the mail queue live in the database, so several instances can run
  side by side. Background jobs and the game server link belong to the leader instance only
  (lease table). Every instance offers `/health`, `/ready` and `/metrics`, shuts down cleanly on
  SIGTERM and writes JSON logs with its instance ID.

## Pages

| Page | Content | Minimum role |
|---|---|---|
| Übersicht (overview) | Players online, peak today, uptime, CPU, memory, frame time, traffic, disk space, recent errors | observer |
| Freunde einladen (invite friends) | Invite code, QR code, link, optional server password | observer |
| Einstellungen (settings) | Server name, player limit, map, world (AI car limit, taxis and their tariff), registration, server list and other rules | observer (read), admin (change) |
| Benutzer (users) | Search accounts; kick, ban, mute, whitelist, password reset code, delete | observer (read), moderator/admin (actions) |
| Einladungen (invites) | Create and revoke invite codes for registration | admin |
| Karten (maps) | Upload `.npkarte` files, set the active map, delete; per map its content (format version and needed features, terrain, rivers, lakes, built bridges and tunnels, street length; bridges and tunnels the game derives from heights are not counted). Uploading or choosing a map the running game server can't load is refused (see below) | observer (read), admin (change) |
| Chat | Read and delete chat messages | observer (read), moderator (delete) |
| Protokoll (log) | Sign-ins, failed attempts, admin actions | observer |
| E-Mail | SMTP access, test mail | operator |
| Verwalter (admins) | Create admin accounts, assign roles, reset two-factor | operator |
| Mein Konto (my account) | Change password, set up two-factor | everyone |

### Map versions

`karte.json` carries a format `version` and, from version 3, a list `braucht` of needed features
(`profil`, `bauart`, `gewaesser`; see `docs/tech/MAP_FORMAT.md` in the game repository). The game
server reports what it can load in its metrics (`kartenformat: {version, merkmale}`). Once known,
the service refuses uploading and choosing a map with a higher version or an unknown feature
(HTTP 409, for example „Die Karte braucht gewaesser; das kann der laufende Spielserver noch nicht.
Bitte erst den Spielserver aktualisieren.“). Older game servers report nothing; then every map is
accepted as before. Stored files are written byte for byte as uploaded; unknown keys stay.

## Roles

Every role has all rights of the roles below it. The service checks the role on every request.

| Role | Can additionally |
|---|---|
| Beobachter (observer) | See everything except e-mail settings and admin accounts |
| Moderator | Kick, ban, mute, delete chat messages, message all players |
| Administrator | Change settings and maps, manage invites and whitelist, password reset codes, delete accounts, restart the game server |
| Betreiber (operator) | E-mail settings, admin accounts, re-roll the invite code, set the server password |

## Sign-in and security

- Admin accounts are separate from player accounts. The first operator account comes from
  `NPV_ADMIN_NAME`/`NPV_ADMIN_PASSWORT` or the setup page (name, password, optional two-factor); there is no default
  password.
- Two-factor sign-in with TOTP and 10 one-time recovery codes. It is optional, but the UI shows a
  reminder on every page until it is set up. Operators can reset it for other admins.
- Passwords are hashed with Argon2id. Failed sign-ins are rate limited (5 free attempts, then a
  growing wait of up to 15 minutes).
- CSRF protection, sessions expire. Passwords, hashes, tokens and the stored SMTP password are never
  shown. Every admin action is logged with admin name and time.
- The web UI listens on `127.0.0.1` by default; reach it through SSH port forwarding or the HTTPS
  proxy.

## Accounts

Without `NPV_KOORDINATOR_URL` the server keeps its own player accounts (`/api/spiel/registrieren`,
`/api/spiel/anmelden`).

With `NPV_KOORDINATOR_URL` players use central accounts from the
[coordinator](https://github.com/SloppyHenry/nivo-city-coordinator) and the local sign-in endpoints
are disabled. `/api/spiel/info` then reports `anmeldung: "koordinator"` and the coordinator URL.

- The service checks coordinator tokens itself: Ed25519, `base64url(json).base64url(sig)` with
  `{sub, name, v, aud, exp}`. The public key comes from `GET /schluessel`.
- `aud` must match the server setting `oeffentliche_adresse` exactly; if that is empty, no token is
  accepted.
- Every minute the service fetches global bans and account versions from `GET /sperren`. Newly
  banned players are disconnected. The account version `v` may never go down, so after a password
  change an old token stops working within a minute.
- The local ID of a central account is `k<sub>`; bans, whitelist and mutes on this server use it.
