#!/usr/bin/env python3
"""Erzeugt verwaltung/web/css/farben.css aus src/core/neon_palette.gd.

Die Oberfläche benutzt nur diese Variablen; der Unit-Test test_admin_palette.gd
prüft, dass die Datei zur Palette passt.  Aufruf: tools/server/palette_css.py
"""
import os
import pathlib
import re

WURZEL = pathlib.Path(__file__).resolve().parents[2]
QUELLE = pathlib.Path(os.environ.get("LOWLIGHT_GAME", WURZEL.parent / "lowlight")) / "src/core/neon_palette.gd"
ZIEL = WURZEL / "verwaltung/web/css/farben.css"
NAMEN = [
    "NIGHT_SKY", "FOG", "AMBIENT", "HORIZON_GLOW", "SIGN_PANEL", "ASPHALT", "SIDEWALK",
    "CURB", "UI_TEXT", "UI_TEXT_DIM", "NEON_PINK", "NEON_CYAN", "NEON_YELLOW",
    "NEON_GREEN", "NEON_ORANGE", "NEON_VIOLET", "WINDOW_WARM",
]


def farben() -> dict[str, str]:
    text = QUELLE.read_text(encoding="utf-8")
    out = {}
    for name, wert in re.findall(r'^const (\w+) := Color\("([0-9a-fA-F]{6})"\)', text, re.M):
        out[name] = wert.lower()
    return out


def main() -> None:
    f = farben()
    zeilen = ["/* Erzeugt von tools/server/palette_css.py aus NeonPalette. Nicht von Hand ändern. */", ":root {"]
    for name in NAMEN:
        zeilen.append(f"  --{name.lower().replace('_', '-')}: #{f[name]};")
    zeilen.append("}")
    ZIEL.write_text("\n".join(zeilen) + "\n", encoding="utf-8")
    print(f"{ZIEL.relative_to(WURZEL)}: {len(NAMEN)} Farben")


if __name__ == "__main__":
    main()
