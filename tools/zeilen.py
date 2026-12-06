#!/usr/bin/env python3
"""Checks the file size limit (300 lines) for Rust, JS, CSS and HTML in the repo."""
import pathlib
import sys

WURZEL = pathlib.Path(__file__).resolve().parents[1]
MAX = 300
zu_lang = [
    (p, n)
    for p in WURZEL.rglob("*")
    if p.suffix in {".rs", ".js", ".css", ".html"} and "target" not in p.parts
    for n in [len(p.read_text(encoding="utf-8").splitlines())]
    if n > MAX
]
for p, n in zu_lang:
    print(f"{p.relative_to(WURZEL.parent)}: {n} lines (max {MAX})")
sys.exit(1 if zu_lang else 0)
