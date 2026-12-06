#!/usr/bin/env bash
# Checks the admin service: file size limit, formatting, Clippy, tests.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 tools/zeilen.py
cargo fmt --check
cargo clippy -q --all-targets -- -D warnings
cargo test -q
echo "ALL GREEN"
