#!/usr/bin/env bash
# Geführte Installation des Lowlight-Servers (Verwaltung + MariaDB in Docker, optional
# Spielserver und HTTPS). Fragt die Eckdaten ab, lädt das Repo und ruft install.sh auf.
#   curl -fsSL https://raw.githubusercontent.com/SloppyHenry/lowlight-server/main/deploy/setup.sh | sudo bash
# Ohne Fragen: alle Werte als Umgebungsvariablen setzen und LOWLIGHT_JA=1 (siehe README).
# Privates Repo: GITHUB_TOKEN=<Token mit Leserecht> mitgeben (sudo -E bzw. env vor bash).
set -euo pipefail
REPO="${LOWLIGHT_REPO:-SloppyHenry/lowlight-server}"
ZWEIG="${LOWLIGHT_ZWEIG:-main}"
ZIEL="${LOWLIGHT_ZIEL:-/opt/lowlight-server}"
[ "$(id -u)" -eq 0 ] || { echo "Bitte mit sudo ausführen." >&2; exit 1; }

# Bei „curl | bash“ ist stdin das Skript, Antworten kommen vom Terminal.
TTY=/dev/tty
[ "${LOWLIGHT_JA:-0}" = 1 ] || [ -r "$TTY" ] || { echo "Kein Terminal für die Abfrage; LOWLIGHT_JA=1 setzen." >&2; exit 1; }

frage() { # variable "Text" standard
  local cur="${!1:-}" a
  if [ "${LOWLIGHT_JA:-0}" = 1 ]; then printf -v "$1" '%s' "${cur:-$3}"; return; fi
  read -r -p "$2 [${cur:-$3}]: " a <"$TTY"
  printf -v "$1" '%s' "${a:-${cur:-$3}}"
}
ja() { case "$1" in j|J|ja|Ja|y|Y|yes|1|true) return 0 ;; *) return 1 ;; esac; }

echo "== Lowlight-Server einrichten =="
frage NPV_VORGABE_NAME "Servername (max. 40 Zeichen)" "Lowlight-Server"
frage NPV_VORGABE_BESCHREIBUNG "Kurzbeschreibung (max. 200)" ""
frage NPC_MAX "Höchstzahl Spieler (1–64)" "16"
frage NPC_MAP "Karte" "neontal"
frage NPV_VORGABE_REGISTRIERUNG "Registrierung (einladung/offen)" "einladung"
frage LOWLIGHT_DOMAIN "Domain für HTTPS/wss (leer = ohne, nur Heimnetz)" ""
frage LOWLIGHT_LISTE "In der öffentlichen Serverliste zeigen? (j/n)" "n"
frage LOWLIGHT_SPIEL "Spielserver mitstarten? Braucht das Image neonpixel-server (j/n)" "j"
frage NPV_ADMIN_NAME "Name des Admin-Kontos" "admin"
if [ -z "${NPV_ADMIN_PASSWORT:-}" ] && [ "${LOWLIGHT_JA:-0}" != 1 ]; then
  read -r -s -p "Admin-Passwort (leer = Einrichtungscode im Log): " NPV_ADMIN_PASSWORT <"$TTY"; echo
fi

case "$NPV_VORGABE_REGISTRIERUNG" in einladung|offen) ;; *) echo "Registrierung: einladung oder offen" >&2; exit 2 ;; esac
[[ "$NPC_MAX" =~ ^[0-9]+$ ]] && [ "$NPC_MAX" -ge 1 ] && [ "$NPC_MAX" -le 64 ] \
  || { echo "Höchstzahl Spieler: 1–64" >&2; exit 2; }
[ "${#NPV_VORGABE_NAME}" -le 40 ] || { echo "Servername zu lang" >&2; exit 2; }

if ja "$LOWLIGHT_LISTE"; then
  NPV_VORGABE_OEFFENTLICH=true
  if [ -n "$LOWLIGHT_DOMAIN" ]; then
    NPV_VORGABE_OEFFENTLICHE_ADRESSE="wss://$LOWLIGHT_DOMAIN"
  else
    ip="$(curl -fsS4 --max-time 5 https://api.ipify.org || true)"
    frage NPV_VORGABE_OEFFENTLICHE_ADRESSE "Adresse für Gäste" "ws://${ip:-<ip>}:${NPC_PORT:-24560}"
  fi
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
[ -z "$LOWLIGHT_DOMAIN" ] || args+=(--domain "$LOWLIGHT_DOMAIN")
ja "$LOWLIGHT_SPIEL" && args+=(--spiel)
bash "$TMP/q/deploy/install.sh" "${args[@]}"
