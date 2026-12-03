#!/usr/bin/env python3
"""Prüft die Dateigrenze (300 Zeilen) für Rust, JS, CSS und HTML unter server/."""
import pathlib
import sys

WURZEL = pathlib.Path(__file__).resolve().parents[2] / "server"
MAX = 300
zu_lang = [
    (p, n)
    for p in WURZEL.rglob("*")
    if p.suffix in {".rs", ".js", ".css", ".html"} and "target" not in p.parts
    for n in [len(p.read_text(encoding="utf-8").splitlines())]
    if n > MAX
]
for p, n in zu_lang:
    print(f"{p.relative_to(WURZEL.parent)}: {n} Zeilen (höchstens {MAX})")
sys.exit(1 if zu_lang else 0)
