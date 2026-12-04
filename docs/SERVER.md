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

**Verschlüsselung (2026-12-04):**
- *MariaDB at rest:* Plugin `file_key_management` (`deploy/mariadb/verschluesselung.cnf`): Tabellen (`innodb_encrypt_tables=FORCE`), Redo-Log, temporäre Tabellen und Dateien, Aria, Binlog. Schlüssel `deploy/geheim/mariadb.key` (Format `1;<64 Hex>`), legt `install.sh` beim ersten Lauf an (0600, Eigentümer mysql/999) und lässt ihn danach stehen; nie im Repository. Bestehende Tabellen verschlüsseln die Hintergrund-Threads nach dem Neustart. **Ungeprüft:** auf dem Entwicklungsrechner läuft kein Docker; vor dem ersten Einsatz einmal starten und `SELECT * FROM information_schema.INNODB_TABLESPACES_ENCRYPTION` ansehen.
- *Anwendungsebene:* Aus `NPV_SCHLUESSEL` leitet der Dienst per HKDF-SHA256 je Zweck einen eigenen AES-256-GCM-Schlüssel ab (`verwaltung/src/tresor.rs`). Verschlüsselt sind die Datei-Ablage (`NPV_DB=datei:…`, ganze Datei), Chat-Namen und -Texte in MariaDB (Spalten mit `e1:`-Präfix, auch ein DB-Dump enthält keinen Klartext) und das Listen-Token. Alte Klartext-Daten werden beim Start eingelesen und verschlüsselt neu geschrieben. Das SMTP-Passwort bleibt wie bisher mit `NPV_SCHLUESSEL` verschlüsselt. Andere Dateien legt die Verwaltung nicht ab (Logs gehen nach stdout); `server/einstellungen.json` und Karten bleiben lesbar, weil der Spielserver sie liest.
- **Schlüssel mit sichern:** Ohne `deploy/geheim/mariadb.key` sind Datenbank und Volume-Sicherungen unlesbar, ohne `NPV_SCHLUESSEL` aus `deploy/.env` die Chats und die Datei-Ablage. Beide getrennt von den Daten aufbewahren; nicht wechseln, solange Daten damit verschlüsselt sind.

## 7. Server-Verwaltung (G1e)

Zum Spielserver gehören der **Verwaltungsdienst** (`server/verwaltung/`, Rust) mit MariaDB und optional die öffentliche **Serverliste** (`server/liste/`). `deploy/docker-compose.yml` startet Spielserver, Dienst und MariaDB gemeinsam.

**Pflichtwerte in `deploy/.env`** (nie ins Repository): `NPV_GEHEIMNIS` und `NPV_SCHLUESSEL` (je mindestens 32 zufällige Zeichen, z. B. `openssl rand -hex 32`), `MARIADB_PASSWORD`, `MARIADB_ROOT_PASSWORD`. Optional `NPV_ADMIN_NAME` und `NPV_ADMIN_PASSWORT` für den ersten Betreiber; sonst steht beim ersten Start ein Einrichtungscode im Log (`docker compose logs verwaltung`).

| Variable (Dienst) | Bedeutung | Standard |
|---|---|---|
| `NPV_WEB` | Oberfläche und APIs | `127.0.0.1:24561` (im Image `0.0.0.0:24561`) |
| `NPV_KOPPLUNG` | Kopplung mit dem Spielserver (nie veröffentlichen) | `127.0.0.1:24562` |
| `NPV_DB` / `NPV_DB_LESEN` | `mysql://…` (bzw. `datei:<pfad>` zum Entwickeln); Lese-URL für eine Replik | – / wie `NPV_DB` |
| `NPV_DATEN` | Benutzerordner des Spielservers (Karten, `server/einstellungen.json`) | `daten` |
| `NPV_INSTANZ` | Kennung in Logs und Leader-Lease | zufällig |
| `NPV_LOG` | `json` (Standard) oder `text` | `json` |
| `NPV_PROXY` | `1`: `X-Forwarded-For` des Proxys glauben | `0` (im Image `1`) |
| `NPV_KOORDINATOR_URL` | Zentrale Konten beim Koordinator (Anmeldequelle `koordinator`); leer = lokale Konten | leer |
| `NPV_KOORDINATOR_KID`, `_SCHLUESSEL` | Vorbereitung, noch ohne Wirkung (Schlüssel kommt von `GET /schluessel`) | leer |

**Einrichten:** `http://127.0.0.1:24561/admin/` auf dem Server-Rechner (bzw. `https://<domain>/admin/` mit Profil `wss`). In „Einstellungen“ unter `konten_url` die Adresse der Spiel-API eintragen, z. B. `https://<domain>/konto`; das Spiel meldet seine Spieler dann dort an. Ohne HTTPS nimmt das Spiel Passwörter nur von diesem Rechner an.

**E-Mail:** SMTP-Zugang unter „E-Mail“ (Passwort verschlüsselt gespeichert, nie angezeigt). Zum Ausprobieren ohne echte Mails: `python3 tools/dev/fake_smtp.py` und Host `127.0.0.1`, Port `2525`, Sicherheit „keine“.

**Karten:** Im Bau-Modus „Exportieren“ erzeugt `<name>.npkarte`; unter „Karten“ hochladen und aktiv setzen (wirkt nach Neustart).

**Serverliste:** `docker compose --profile liste up -d` startet sie auf Port 24570. Öffentliche Server tragen in der Verwaltung `oeffentlich`, `oeffentliche_adresse` (`wss://…`) und `listendienst` (z. B. `https://liste.example.org`) ein; im Spiel unter „Mehrspieler → Server suchen …“ dieselbe Listen-Adresse.

**Betrieb:** `/health` (Prozess lebt), `/ready` (Datenbank erreichbar), `/metrics` (Prometheus). SIGTERM speichert ausstehende Änderungen und beendet. Skalierungs-Probe mit zwei Instanzen: `docker compose -f docker-compose.skalierung.yml up -d --build`, danach `tools/server/skalierung_probe.sh`.

**Konten aus G1d übernehmen:** `docker compose run --rm verwaltung konten-uebernehmen "/spiel/godot/app_userdata/Neon Pixel City/server/konten.json"` (Kontendatei des Spielservers); alte Passwörter bleiben gültig und werden bei der nächsten Anmeldung auf Argon2id umgestellt.
