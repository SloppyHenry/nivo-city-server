# Remote access without port forwarding

Friends can join a server without open ports, a domain or a certificate. Many connections no
longer have a public IPv4 address of their own (DS-Lite, CGNAT), so this is the default way in.

The admin service uses [iroh](https://iroh.computer) 1.6: QUIC over UDP, end-to-end encrypted
with TLS 1.3 and bound to the server's key, hole punching for direct connections, and a relay as a
fallback when both sides sit behind strict NAT. The coordinator only resolves codes and hands out
addresses; game traffic never passes through it. Coordinator side:
[server list and invite codes](https://github.com/SloppyHenry/nivo-city-coordinator/blob/main/docs/SERVER_LIST.md).

```
Game ── iroh (QUIC, direct or via relay) ──► admin service ──ws──► game server :24560
  │                                                    └──http──► /api/spiel
  └── resolves the code ──► coordinator (code → server ID, addresses, relay)
```

## Server ID and invite code

- On first start the admin service creates an Ed25519 key pair (`daten/server/iroh.key`, encrypted
  with `NPV_SCHLUESSEL`). **Back it up**: a new key means a new server ID, and all invitations stop
  working.
- The public key is the **server ID** (52 characters Base32; hex is accepted too).
- The service registers with the coordinator every 60 seconds and gets an **invite code**
  `NIVO-XXXX-XXXX`, also printed to the log. The link `nivo://join/<code>` opens the game directly.
- `/admin` → "Freunde einladen" shows code, link and QR code, lets the operator re-roll the code
  (the old one stops working), set a server password and see who is connected (direct or relay).
- The game remembers servers by their full ID, so a re-rolled or hijacked code can never lead a
  player to a different server.

## Server password

Optional and separate from player accounts. It decides who may enter the server at all.

- Stored as an Argon2id hash and checked by the admin service, never by the coordinator (which only
  knows whether a password is set).
- 5 failed attempts per peer, then a 10 minute lock. Failed attempts show up in the log.
- After the first success the server hands out an access token (random, valid for 30 days) that
  the game stores per server ID. Changing the password invalidates all tokens.

## Wire protocol

Shared by the game and the admin service (`verwaltung/src/fern/rahmen.rs`; the game has a copy in
its GDExtension).

- ALPN `nivo-city/1`. Frame = 4 byte length (big endian) + UTF-8 JSON, at most 256 KiB.
- First stream: `{"typ":"zugang","passwort","token"}` → `{"ok":true,"token"}` or
  `{"ok":false,"grund":"passwort|falsch|gesperrt","text"}`.
- Every further stream starts with a header:
  - `{"typ":"spiel"}`: game messages, exactly as over WebSocket
  - `{"typ":"konto","methode","pfad":"/api/spiel/…","body"}` → `{"status","body"}`

## Guest IP addresses

The admin service opens one WebSocket connection to the game server per guest and appends
`fern_ip`, `fern_zeit` and `fern_mac` to the URL. `fern_mac` is HMAC-SHA256 with the shared secret
(`NPV_GEHEIMNIS` = `NPC_DIENST_GEHEIMNIS`) over `nivo-fern:<ip>:<time>`. The game server only
accepts it with a valid signature and at most 120 seconds of clock skew. If the connection still
runs over the relay after 1.5 seconds, the IP is reported as `iroh:<start of node ID>`.

## Settings

| Variable | Default | Meaning |
|---|---|---|
| `NPV_FERN` | `0.0.0.0:24563` | UDP address for iroh, or `aus` |
| `NPV_FERN_PORT` | `24563` | Published UDP port in compose |
| `NPV_VERMITTLUNG` | `https://nivo-game.de` | Coordinator, or `aus` |
| `NPV_RELAY_URL` | `https://relay.nivo-game.de` | Relay, or `aus` |
| `NPV_SPIEL_WS` | `ws://spielserver:24560` | Game server that streams are forwarded to |

With several admin service instances, enable remote access on one of them only (`NPV_FERN=aus` on
the others); they would share the same key.

## Privacy

- Neither the coordinator nor the relay can read passwords or game content.
- With a direct connection, player and server see each other's IP address, just like with a
  classic address.
- A server with an ID is reachable through its code, but only appears in the public list if the
  operator turns that on (off by default).

## Local end-to-end test

Everything on one machine, without a relay:

1. Coordinator: `NPL_PRIVAT_ERLAUBT=1 cargo run -p npv-liste --bin npv-liste` in the coordinator
   repository (port 24570).
2. Game server (headless Godot) on port 24560, see the game repository. With `--dienst` and
   `NPC_DIENST_GEHEIMNIS` equal to `NPV_GEHEIMNIS` it sees the real guest IPs.
3. Admin service:
   ```bash
   NPV_GEHEIMNIS=$(printf 'g%.0s' {1..32}) NPV_SCHLUESSEL=$(printf 's%.0s' {1..32}) NPV_DB=speicher \
   NPV_VERMITTLUNG=http://127.0.0.1:24570 NPV_RELAY_URL=aus NPV_FERN=0.0.0.0:24563 cargo run -p npv-verwaltung
   ```
   The log shows the invite code.
4. Start the game with `NIVO_KOORDINATOR=http://127.0.0.1:24570 NIVO_RELAY=aus` and enter the code
   under Multiplayer.

For a local relay: `cargo install iroh-relay@1.6.0 --features server`, then `iroh-relay --dev`
(`http://127.0.0.1:3340`).
