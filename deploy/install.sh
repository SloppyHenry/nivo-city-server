#!/usr/bin/env bash
# Installs the admin service (Docker: admin service + MariaDB, optionally Caddy and the
# game server) on a Linux server and sets it up as a systemd service.
#   sudo deploy/install.sh [--domain spiel.example.org] [--spiel] [--ziel /opt/nivo-city-server]
#                          [--pi] [--bauen]
#   Admin service and game server come as finished images from ghcr.io (amd64, arm64).
#   --bauen       build the admin service locally from this checkout instead (needs Rust in
#                 Docker, several minutes, not on the Pi). Without it, a failed download
#                 falls back to building locally (except on the Pi).
#   --pi          Raspberry Pi 3 / 1 GB RAM: memory limits, small MariaDB,
#                 fewer players and a 30 Hz server loop (deploy/docker-compose.pi.yml).
#                 Chosen automatically on arm64 with < 1.5 GB RAM; --kein-pi disables it.
#   sudo deploy/install.sh --entfernen [--daten-loeschen]
# Guided setup with questions: deploy/setup.sh (also via curl, see README).
# Secrets are generated randomly on the first run and stay in <ziel>/deploy/.env.
set -euo pipefail
QUELLE="$(cd "$(dirname "$0")/.." && pwd)"
ZIEL=/opt/nivo-city-server DOMAIN="" SPIEL=0 ENTFERNEN=0 DATEN_WEG=0 PI="" OHNE_BAU=1
DIENST=nivo-city-server
while [ $# -gt 0 ]; do
  case "$1" in
    --ziel) ZIEL="$2"; shift ;;
    --domain) DOMAIN="$2"; shift ;;
    --spiel) SPIEL=1 ;;
    --pi) PI=1 ;;
    --kein-pi) PI=0 ;;
    --ohne-bauen) OHNE_BAU=1 ;;  # default now; kept for old calls
    --bauen) OHNE_BAU=0 ;;
    --entfernen) ENTFERNEN=1 ;;
    --daten-loeschen) DATEN_WEG=1 ;;
    -h|--help) sed -n '2,15p' "$0"; exit 0 ;;
    *) echo "Unbekannte Option: $1" >&2; exit 2 ;;
  esac
  shift
done
[ "$(id -u)" -eq 0 ] || { echo "Bitte mit sudo ausführen." >&2; exit 1; }
[ "$(uname -s)" = Linux ] || { echo "Nur für Linux." >&2; exit 1; }
case "$(uname -m)" in
  x86_64|aarch64|arm64) ;;
  armv7l|armv6l)
    echo "32-Bit-ARM wird nicht unterstützt: Bitte ein 64-Bit-Betriebssystem installieren" >&2
    echo "(Raspberry Pi OS Lite 64-bit, README „Raspberry Pi 3“)." >&2; exit 1 ;;
  *) echo "Prozessor $(uname -m) wird nicht unterstützt (nur x86_64 und arm64)." >&2; exit 1 ;;
esac
RAM_MB=$(awk '/^MemTotal:/ {print int($2/1024)}' /proc/meminfo)
if [ -z "$PI" ]; then
  PI=0
  if [ "$(uname -m)" = aarch64 ] && [ "$RAM_MB" -lt 1536 ]; then
    PI=1; echo "Kleiner arm64-Rechner ($RAM_MB MB RAM) erkannt: Pi-Profil (--kein-pi schaltet ab)."
  fi
fi
[ "$PI" -eq 1 ] && OHNE_BAU=1

if [ "$ENTFERNEN" -eq 1 ]; then
  systemctl disable --now "$DIENST" 2>/dev/null || true
  rm -f "/etc/systemd/system/$DIENST.service" && systemctl daemon-reload
  if [ -d "$ZIEL/deploy" ]; then
    v=""; [ "$DATEN_WEG" -eq 1 ] && v="-v"
    (cd "$ZIEL/deploy" && docker compose --profile spiel --profile wss down $v) || true
  fi
  [ "$DATEN_WEG" -eq 1 ] && rm -rf "$ZIEL" || echo "Konfiguration bleibt in $ZIEL."
  echo "Entfernt."; exit 0
fi

# --- Docker
if ! command -v docker >/dev/null; then
  echo "Docker fehlt, installiere über get.docker.com …"
  curl -fsSL https://get.docker.com | sh
fi
docker compose version >/dev/null 2>&1 || { echo "docker compose (v2) fehlt." >&2; exit 1; }
systemctl enable --now docker

# --- Files
mkdir -p "$ZIEL"
if [ "$QUELLE" != "$ZIEL" ]; then
  tar -C "$QUELLE" --exclude=./target --exclude=./.git --exclude=./deploy/.env --exclude=./deploy/geheim -cf - . \
    | tar -C "$ZIEL" -xf -
fi
ENV="$ZIEL/deploy/.env"
geheim() { head -c 48 /dev/urandom | base64 | tr -dc 'A-Za-z0-9' | head -c 40; }
setze() { # key value (only if not set yet)
  grep -q "^$1=" "$ENV" 2>/dev/null || echo "$1=$2" >>"$ENV"
}
touch "$ENV" && chmod 600 "$ENV"
setze NPV_GEHEIMNIS "$(geheim)"
setze NPV_SCHLUESSEL "$(geheim)"
setze MARIADB_PASSWORD "$(geheim)"
setze MARIADB_ROOT_PASSWORD "$(geheim)"
# Key for the MariaDB encryption (format `1;<hex>`), only on the first run.
# Without it the database and backups are unreadable: back it up.
SCHL="$ZIEL/deploy/geheim/mariadb.key"
if [ ! -s "$SCHL" ]; then
  mkdir -p "$(dirname "$SCHL")" && chmod 700 "$(dirname "$SCHL")"
  echo "1;$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')" >"$SCHL"
  echo "MariaDB-Schlüssel angelegt: $SCHL (mit sichern!)"
fi
chown 999:999 "$SCHL" && chmod 600 "$SCHL" # user mysql in the MariaDB image
ersetze() { sed -i "/^$1=/d" "$ENV"; printf "%s='%s'\n" "$1" "${2//\'/}" >>"$ENV"; }
[ -z "$DOMAIN" ] || ersetze NPC_DOMAIN "$DOMAIN"
if [ "$PI" -eq 1 ]; then
  # This makes it apply to every manual `docker compose …` in the deploy/ folder too.
  ersetze COMPOSE_FILE docker-compose.yml:docker-compose.pi.yml
  setze NPC_MAX 6
  swap_mb=$(awk '/^SwapTotal:/ {print int($2/1024)}' /proc/meminfo)
  if [ "$swap_mb" -lt 1000 ]; then
    echo "Hinweis: nur $swap_mb MB Swap. Für 1 GB RAM 1–2 GB Swap empfohlen (README „Raspberry Pi 3“)."
  fi
fi
# Take over the values from setup.sh (or set by hand).
for k in NPV_ADMIN_NAME NPV_ADMIN_PASSWORT NPV_KOORDINATOR_URL NPV_BIND NPC_MAX NPC_MAP NPC_PORT ${!NPV_VORGABE_@}; do
  [ -z "${!k:-}" ] || ersetze "$k" "${!k}"
done

if [ -n "${GITHUB_TOKEN:-}" ]; then
  echo "$GITHUB_TOKEN" | docker login ghcr.io -u token --password-stdin >/dev/null 2>&1 || true
fi
BAUEN="--build"
if [ "$OHNE_BAU" -eq 1 ]; then
  # Finished admin service image (amd64, arm64) from this repo's CI.
  VBILD="${NIVO_VERWALTUNG_IMAGE:-ghcr.io/sloppyhenry/nivo-city-verwaltung:latest}"
  if docker pull "$VBILD"; then
    docker tag "$VBILD" nivo-city-verwaltung:latest
    BAUEN=""
  elif docker image inspect nivo-city-verwaltung:latest >/dev/null 2>&1; then
    echo "Warnung: $VBILD nicht ladbar, nehme das vorhandene nivo-city-verwaltung:latest."
    BAUEN=""
  elif [ "$PI" -eq 1 ]; then
    echo "Verwaltungs-Image $VBILD nicht ladbar (privat? GITHUB_TOKEN mit read:packages setzen)." >&2
    echo "Auf dem Pi wird nicht lokal gebaut (zu wenig RAM)." >&2; exit 1
  else
    echo "Warnung: $VBILD nicht ladbar, baue lokal."
  fi
fi

PROFILE=""
if [ "$SPIEL" -eq 1 ]; then
  # Pull the finished image from the game repo's CI (NIVO_SPIEL_IMAGE overrides it);
  # a locally built nivo-city-server:latest stays if the download fails.
  BILD="${NIVO_SPIEL_IMAGE:-ghcr.io/sloppyhenry/nivo-city-spielserver:latest}"
  if docker pull "$BILD"; then
    docker tag "$BILD" nivo-city-server:latest
  fi
  if docker image inspect nivo-city-server:latest >/dev/null 2>&1; then
    PROFILE="$PROFILE --profile spiel"
  else
    echo "Warnung: Spielserver-Image $BILD nicht ladbar (privat? GITHUB_TOKEN mit read:packages setzen)."
    echo "  Spielserver wird übersprungen; danach dieses Skript erneut mit --spiel aufrufen."
  fi
fi
grep -q '^NPC_DOMAIN=' "$ENV" && PROFILE="$PROFILE --profile wss"

# --- systemd
cat >"/etc/systemd/system/$DIENST.service" <<UNIT
[Unit]
Description=Nivo City Verwaltungsdienst (Docker Compose)
Requires=docker.service
After=docker.service network-online.target

[Service]
Type=oneshot
RemainAfterExit=yes
WorkingDirectory=$ZIEL/deploy
ExecStart=/usr/bin/docker compose$PROFILE up -d $BAUEN --remove-orphans
ExecStop=/usr/bin/docker compose$PROFILE down
TimeoutStartSec=1800

[Install]
WantedBy=multi-user.target
UNIT
systemctl daemon-reload
systemctl enable "$DIENST"
systemctl restart "$DIENST"

echo
echo "Installiert nach $ZIEL, Dienst: systemctl status $DIENST"
echo "Verwaltung lokal: http://127.0.0.1:24561/admin"
# Show the invite code from the log (registering with the coordinator takes a few seconds).
code=""
for _ in $(seq 1 30); do
  code="$(cd "$ZIEL/deploy" && docker compose logs verwaltung 2>/dev/null | grep -o 'Einladungscode: NIVO-[A-Z0-9-]*' | tail -1 | cut -d' ' -f2)"
  [ -n "$code" ] && break
  sleep 3
done
if [ -n "$code" ]; then
  echo
  echo "Einladungscode für Freunde: $code   (Link: nivo://join/$code)"
  echo "Im Spiel: Mehrspieler → Direkt verbinden → Code eingeben."
else
  echo "Einladungscode: später in /admin unter „Freunde einladen“."
fi
grep -q '^NPV_ADMIN_PASSWORT=' "$ENV" \
  || echo "Einrichtungscode: cd $ZIEL/deploy && docker compose logs verwaltung | grep -i code"
