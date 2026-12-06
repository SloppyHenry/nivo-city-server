#!/bin/sh
# Test against docker-compose.skalierung.yml: logs in through Caddy and queries
# /api/admin/ich several times (Caddy alternates between the instances). Credentials from the environment:
#   NPV_ADMIN_NAME=… NPV_ADMIN_PASSWORT=… tools/skalierung_probe.sh [http://localhost:8080]
set -eu
ziel="${1:-http://localhost:8080}"
dose="$(mktemp)"
trap 'rm -f "$dose"' EXIT
body="$(python3 -c 'import json,os;print(json.dumps({"name":os.environ["NPV_ADMIN_NAME"],"passwort":os.environ["NPV_ADMIN_PASSWORT"]}))')"
curl -fsS -c "$dose" -H 'content-type: application/json' -d "$body" "$ziel/api/admin/anmelden" >/dev/null
for i in 1 2 3 4; do
  curl -fsS -b "$dose" "$ziel/api/admin/ich" >/dev/null || { echo "FEHLER: Sitzung auf Anfrage $i ungültig"; exit 1; }
done
curl -fsS "$ziel/metrics" | grep npv_ablage_stand
echo "OK: Sitzung gilt über alle Instanzen"
