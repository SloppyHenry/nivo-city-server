#!/usr/bin/env bash
# Guided installation of the Nivo City server (admin service + MariaDB in Docker, optionally
# the game server). Asks for the basics, downloads the repo and calls install.sh. No domain
# or ports needed: friends connect via the invite code.
# Your own domain with HTTPS is still possible: set NIVO_DOMAIN=example.org beforehand.
#   curl -fsSL https://raw.githubusercontent.com/SloppyHenry/nivo-city-server/main/deploy/setup.sh | sudo bash
# Without questions: set all values as environment variables plus NIVO_JA=1 (see README).
# Private repo: pass GITHUB_TOKEN=<token with read access> (sudo -E or env before bash).
set -euo pipefail
REPO="${NIVO_REPO:-SloppyHenry/nivo-city-server}"
ZWEIG="${NIVO_ZWEIG:-main}"
ZIEL="${NIVO_ZIEL:-/opt/nivo-city-server}"
[ "$(id -u)" -eq 0 ] || { echo "Bitte mit sudo ausführen." >&2; exit 1; }

# With "curl | bash" stdin is the script, answers come from the terminal.
TTY=/dev/tty
[ "${NIVO_JA:-0}" = 1 ] || [ -r "$TTY" ] || { echo "Kein Terminal für die Abfrage; NIVO_JA=1 setzen." >&2; exit 1; }

frage() { # variable "Text" standard
  local cur="${!1:-}" a
  if [ "${NIVO_JA:-0}" = 1 ]; then printf -v "$1" '%s' "${cur:-$3}"; return; fi
  read -r -p "$2 [${cur:-$3}]: " a <"$TTY"
  printf -v "$1" '%s' "${a:-${cur:-$3}}"
}
ja() { case "$1" in j|J|ja|Ja|y|Y|yes|1|true) return 0 ;; *) return 1 ;; esac; }

echo "== Nivo-City-Server einrichten =="
frage NPV_VORGABE_NAME "Servername (max. 40 Zeichen)" "Nivo-City-Server"
frage NPV_VORGABE_BESCHREIBUNG "Kurzbeschreibung (max. 200)" ""
frage NPC_MAX "Höchstzahl Spieler (1–64)" "16"
frage NPC_MAP "Karte" "neontal"
frage NPV_VORGABE_REGISTRIERUNG "Registrierung (einladung/offen)" "einladung"
NIVO_DOMAIN="${NIVO_DOMAIN:-}"
frage NIVO_LISTE "In der öffentlichen Serverliste zeigen? (j/n)" "n"
frage NIVO_SPIEL "Spielserver mitstarten? (j/n)" "j"
frage NPV_ADMIN_NAME "Name des Admin-Kontos" "admin"
if [ -z "${NPV_ADMIN_PASSWORT:-}" ] && [ "${NIVO_JA:-0}" != 1 ]; then
  read -r -s -p "Admin-Passwort (leer = beim ersten Aufruf im Browser festlegen): " NPV_ADMIN_PASSWORT <"$TTY"; echo
fi

case "$NPV_VORGABE_REGISTRIERUNG" in einladung|offen) ;; *) echo "Registrierung: einladung oder offen" >&2; exit 2 ;; esac
[[ "$NPC_MAX" =~ ^[0-9]+$ ]] && [ "$NPC_MAX" -ge 1 ] && [ "$NPC_MAX" -le 64 ] \
  || { echo "Höchstzahl Spieler: 1–64" >&2; exit 2; }
[ "${#NPV_VORGABE_NAME}" -le 40 ] || { echo "Servername zu lang" >&2; exit 2; }

if ja "$NIVO_LISTE"; then
  NPV_VORGABE_OEFFENTLICH=true
  # Listing works via the server ID; an address only with your own domain.
  [ -z "$NIVO_DOMAIN" ] || NPV_VORGABE_OEFFENTLICHE_ADRESSE="wss://$NIVO_DOMAIN"
fi
export NPV_VORGABE_NAME NPV_VORGABE_BESCHREIBUNG NPV_VORGABE_REGISTRIERUNG NPC_MAX NPC_MAP \
  NPV_ADMIN_NAME NPV_ADMIN_PASSWORT
export NPV_VORGABE_OEFFENTLICH="${NPV_VORGABE_OEFFENTLICH:-}" \
  NPV_VORGABE_OEFFENTLICHE_ADRESSE="${NPV_VORGABE_OEFFENTLICHE_ADRESSE:-}"

# --- Quelle laden
command -v curl >/dev/null && command -v tar >/dev/null || { echo "curl und tar werden gebraucht." >&2; exit 1; }
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
if [ -n "${GITHUB_TOKEN:-}" ]; then
  curl -fsSL -H "Authorization: Bearer $GITHUB_TOKEN" \
    "https://api.github.com/repos/$REPO/tarball/$ZWEIG" -o "$TMP/q.tgz"
else
  curl -fsSL "https://codeload.github.com/$REPO/tar.gz/$ZWEIG" -o "$TMP/q.tgz" \
    || { echo "Download fehlgeschlagen (privates Repo? GITHUB_TOKEN setzen)." >&2; exit 1; }
fi
mkdir "$TMP/q" && tar -xzf "$TMP/q.tgz" -C "$TMP/q" --strip-components=1

args=(--ziel "$ZIEL")
[ -z "$NIVO_DOMAIN" ] || args+=(--domain "$NIVO_DOMAIN")
ja "$NIVO_SPIEL" && args+=(--spiel)
bash "$TMP/q/deploy/install.sh" "${args[@]}"
