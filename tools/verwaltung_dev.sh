#!/usr/bin/env bash
# Admin service for trying it out on this machine (without MariaDB, data under
# build/verwaltung_dev/). UI: http://127.0.0.1:24561/admin/
# On the first visit the UI asks for the operator name and password.
set -euo pipefail
cd "$(dirname "$0")/.."
WURZEL="$PWD"
mkdir -p build/verwaltung_dev/daten
export NPV_DB="datei:$WURZEL/build/verwaltung_dev/verwaltung.json"
export NPV_DATEN="${NPV_DATEN:-$WURZEL/build/verwaltung_dev/daten}"
export NPV_WEB_DIR="$WURZEL/verwaltung/web"
export NPV_SCHRIFT_DIR="$WURZEL/assets/fonts"
export NPV_GEHEIMNIS="${NPV_GEHEIMNIS:-nur-zum-ausprobieren-nicht-im-betrieb-1234}"
export NPV_SCHLUESSEL="${NPV_SCHLUESSEL:-auch-nur-zum-ausprobieren-nicht-im-betrieb}"
exec cargo run -q -p npv-verwaltung -- "$@"
