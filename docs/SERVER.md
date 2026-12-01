# Eigener Server (dediziert, Docker)

Stand 2026-12-01 (G1c). **Image und Compose-Datei sind noch nie mit Docker gebaut oder gestartet worden** (auf dem Entwicklungsrechner gibt es kein Docker). Erprobt sind der Export, das exportierte Paket als Server (Ende-zu-Ende-Lauf unter macOS mit der Godot-Binary) und das Healthcheck-Skript.

## 1. Bauen

Gebraucht werden Godot 4.7 mit Export-Vorlagen und Docker. Der Server wird auf dem Entwicklungsrechner exportiert, das Image verpackt ihn nur.

```bash
tools/server/export.sh
```

Das ergibt `build/server/amd64/` und `build/server/arm64/` (Programm je rund 64 bis 70 MB, Spieldaten 7 MB). Die Presets „Linux Server“ und „Linux Server arm64“ (`export_presets.cfg`) exportieren als dedizierten Server: Texturen und Netze werden durch Platzhalter ersetzt, Modelle und Ton fehlen ganz.

Image für den eigenen Rechner und Start (Ordner `deploy/`):

```bash
cd deploy && docker compose up -d --build
```

Beide Architekturen in einem Image (Ablage im lokalen Image-Speicher; eine Registry ist nicht vorgesehen):

```bash
docker buildx build --platform linux/amd64,linux/arm64 -f deploy/Dockerfile -t neonpixel-server --load .
```

(`--load` mit zwei Plattformen braucht den containerd-Image-Speicher von Docker.)

Ende-zu-Ende-Lauf gegen den Container:

```bash
tools/server/e2e_docker.sh
```

## 2. Einstellungen

| Variable | Standard | Bedeutung |
|---|---|---|
| `NPC_PORT` | `24560` | Port im Container und auf dem Rechner |
| `NPC_MAP` | `neontal` | Karte: `neontal` oder ein Ordnername unter `karten/` im Volume |
| `NPC_WORLD` | wie die Karte | Name des Weltstands |
| `NPC_MAX` | `16` | Höchstzahl der Gäste |
| `NPC_BIND` | `0.0.0.0` | Adresse auf dem Rechner; `127.0.0.1`, wenn nur der Proxy erreichbar sein soll |
| `NPC_DOMAIN` | `spiel.example.org` | Domain für Caddy |

Das Volume `weltstand` liegt im Container unter `/data`. Darin, unter `godot/app_userdata/Neon Pixel City/`:

- `server/<welt>/welt.json`: Uhr, Spieler, Geld, Lage, Token-Hashes
- `karten/<name>/`: eigene Karten. Gäste ohne diese Karte laden sie beim Beitritt vom Server (nur `karte.json`, abgelegt als „vom Server“); sie müssen nichts kopieren.

Der Container läuft als Benutzer 10001, startet nach Fehlern neu (`unless-stopped`) und gilt als gesund, wenn er einen WebSocket-Handschlag beantwortet.

## 3. Heimnetz

Ohne TLS. Gäste tragen die Adresse des Rechners ein, etwa `192.168.1.5`, dazu den Port. Auch ein Listen-Server (Mehrspieler → Hosten) arbeitet so.

## 4. Internet: TLS am Reverse-Proxy

Der Spielserver selbst spricht unverschlüsselt; TLS endet am Proxy mit einem normal gültigen Zertifikat. Gäste tragen `wss://spiel.example.org` ein (Port 443; ein anderer als `wss://…:8443`). Am Spiel ist nichts zu kopieren.

Mit Caddy (`deploy/Caddyfile`; die Domain muss auf den Rechner zeigen, Port 80 und 443 offen):

```bash
cd deploy && NPC_DOMAIN=spiel.example.org NPC_BIND=127.0.0.1 docker compose --profile wss up -d --build
```

Mit Traefik genügen ein Router auf die Domain mit TLS und ein Dienst auf Port `NPC_PORT` des Containers; WebSockets reicht Traefik ohne Zusatz durch.

Das Spielserver-Flag `--tls` (selbstsigniert) dient nur Tests: Gäste trauen diesem Zertifikat ausschließlich auf demselben Rechner.

## 5. Spielernamen

Beim ersten Beitritt eines Namens vergibt der Server ein Token; der Gast speichert es in `user://server_tokens.json`. Ist es verloren: Server stoppen, in `welt.json` beim Spieler die Zeile `token` löschen, starten. Der nächste, der den Namen benutzt, bekommt ihn.

## 6. Stoppen und Sichern

`docker compose stop` beendet den Prozess ohne Abschiedsrunde; gespeichert wird bei jedem Verlassen und spätestens alle 5 s, mehr geht nicht verloren. Sichern heißt: das Volume kopieren.
