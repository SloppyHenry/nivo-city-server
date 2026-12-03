#!/usr/bin/env bash
# Prüft den Verwaltungsdienst: Dateigrenze, Format, Clippy, Tests.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 tools/server/zeilen.py
cargo fmt --check
cargo clippy -q --all-targets -- -D warnings
cargo test -q
echo "ALLES GRÜN"
