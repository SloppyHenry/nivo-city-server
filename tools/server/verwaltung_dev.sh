#!/usr/bin/env bash
# Verwaltungsdienst zum Ausprobieren auf diesem Rechner (ohne MariaDB, Daten unter
# build/verwaltung_dev/). Oberfläche: http://127.0.0.1:24561/admin/
# Der Einrichtungscode steht beim ersten Start im Log.
set -euo pipefail
cd "$(dirname "$0")/../.."
WURZEL="$PWD"
mkdir -p build/verwaltung_dev/daten
export NPV_DB="datei:$WURZEL/build/verwaltung_dev/verwaltung.json"
export NPV_DATEN="${NPV_DATEN:-$WURZEL/build/verwaltung_dev/daten}"
export NPV_WEB_DIR="$WURZEL/server/verwaltung/web"
export NPV_SCHRIFT_DIR="$WURZEL/assets/fonts"
export NPV_GEHEIMNIS="${NPV_GEHEIMNIS:-nur-zum-ausprobieren-nicht-im-betrieb-1234}"
export NPV_SCHLUESSEL="${NPV_SCHLUESSEL:-auch-nur-zum-ausprobieren-nicht-im-betrieb}"
cd server && exec cargo run -q -p npv-verwaltung -- "$@"
