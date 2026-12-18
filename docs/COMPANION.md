# Companion app (NivOS)

The phone app connects like the game: iroh, access stream (server password or token), then a
stream with the header `{"typ":"companion","token":"…"}`. The token is the same one a player
joins with (coordinator token, or a session of local accounts) and is checked the same way,
again every 30 seconds.

Answer: `{"ok":true,"konto","nick"}` or `{"ok":false,"text"}`. Afterwards frames carry game
messages (see `docs/companion/PROTOCOL.md` in the game repository).

- No avatar and no player slot: the service talks to the game server over the coupling.
- Per connection: 5 requests per second (bursts of 15), 4096 bytes per request, closed after
  50 violations or 90 seconds of silence (send `ping`). At most 4 connections per account.
- Only the requests the game's `CompanionDesk.ALLOWED` takes are forwarded: shift, contact, phone,
  device, status, app store, message, player directory, order market, charging, city map,
  location, navigation, taxi, own car (locate, tow home), inventory, apartment and property
  market, music player, pets and shops. The account is always
  the checked one.
- When a connection ends, the service sends `handy_status` with `offen: 0` for it.
- Needs remote access (iroh) and the coupled game server on the same instance.

## Coupling messages

| Direction | `typ` | Fields |
|---|---|---|
| service → game | `companion_an` | `konto`, `nick`, `verbindung` |
| service → game | `companion_anfrage` | `konto`, `verbindung`, `nachricht` |
| service → game | `companion_ab` | `konto` (its last connection is gone) |
| game → service | `companion_nachricht` | `konto`, `verbindung` (0 = all), `nachricht` |
