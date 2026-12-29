#!/usr/bin/env python3
"""Writes letters.json: the outline of every letter that draw.py needs, and where each letter of each text stands.

    uv run --with fonttools --with brotli --with uharfbuzz docs/pictures/letters.py FONTS

FONTS is a folder with the three font files named below (the film and the website have them: demo/film/assets/fonts,
site/src/fonts). Run it after a text in draw.py has changed; draw.py itself needs only Python.

Why outlines: GitHub shows a picture of the README without loading a font, so a text in an SVG would be drawn in whatever
font the reader's computer has. With outlines the pictures look the same everywhere, in the type of the film and the website.
The words themselves stand in each picture's <title> and <desc>, for a screen reader and for a search."""
import io
import json
import pathlib
import re
import sys

import uharfbuzz as hb
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import draw  # noqa: E402

# A font of draw.py: its files (the second has the letters that the first leaves out) and its weight.
FONTS = {
    "w7": (("familjen-grotesk-latin-wght-normal.woff2", "familjen-grotesk-latin-ext-wght-normal.woff2"), 700),
    "w5": (("familjen-grotesk-latin-wght-normal.woff2", "familjen-grotesk-latin-ext-wght-normal.woff2"), 500),
    "s4": (("patrick-hand-latin-400-normal.woff2", "patrick-hand-latin-ext-400-normal.woff2"), None),
}


def files_of(name):
    """A font of draw.py. "wNNN" is Familjen Grotesk at that weight: the website's drawings name their weights so."""
    if name not in FONTS and re.fullmatch(r"w\d{3}", name):
        return FONTS["w7"][0], int(name[1:])
    return FONTS[name]


def load(path, weight):
    plain = io.BytesIO()
    font = TTFont(path)
    font.flavor = None
    font.save(plain)
    face = hb.Face(plain.getvalue())
    shaped = hb.Font(face)
    if weight:
        shaped.set_variations({"wght": weight})
    return shaped, 1000 / face.upem


def main(argv):
    if len(argv) != 2:
        sys.exit(__doc__)
    folder = pathlib.Path(argv[1])
    wanted = draw.texts_wanted()
    loaded, glyphs, texts = {}, {}, {}
    for name, text in sorted(wanted):
        files, weight = files_of(name)
        for n, file in enumerate(files):
            key = (name, n)
            if key not in loaded:
                loaded[key] = load(folder / file, weight)
            font, scale = loaded[key]
            if all(font.get_nominal_glyph(ord(sign)) for sign in text):
                break
        else:
            sys.exit(f"no file of {name} has every letter of {text!r}")
        buffer = hb.Buffer()
        buffer.add_str(text)
        buffer.guess_segment_properties()
        # No ligatures: the website's file of Familjen Grotesk has none for "fi" either, and the film uses that file.
        hb.shape(font, buffer, {"kern": True, "liga": False, "clig": False})
        x, placed = 0, []
        for info, position in zip(buffer.glyph_infos, buffer.glyph_positions):
            glyph = f"{name}{'ab'[n]}{info.codepoint}"
            if glyph not in glyphs:
                pen = SVGPathPen(None, ntos=lambda value: str(round(value * scale)))
                font.draw_glyph_with_pen(info.codepoint, pen)
                glyphs[glyph] = pen.getCommands()
            if glyphs[glyph]:
                placed.append([glyph, round((x + position.x_offset) * scale)])
            x += position.x_advance
        texts[f"{name}|{text}"] = {"width": round(x * scale), "letters": placed}
    about = (
        "Written by letters.py: the outlines of the letters that draw.py uses, 1000 units to the letter's size, and where each "
        "letter of each text stands. Familjen Grotesk (w7 bold, w5 medium, wNNN at the weight NNN) and Patrick Hand (s4), both "
        "under the SIL Open Font License 1.1: the licences are beside this file."
    )
    out = {"about": about, "glyphs": dict(sorted(glyphs.items())), "texts": dict(sorted(texts.items()))}
    (HERE / "letters.json").write_text(json.dumps(out, ensure_ascii=False, indent=0, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"{len(texts)} texts, {len(glyphs)} letters")


if __name__ == "__main__":
    main(sys.argv)
