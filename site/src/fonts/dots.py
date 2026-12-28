"""Raises the dots of i and j in Familjen Grotesk (OFL 1.1). With "slight" hinting, which is usual on Linux, their gap closed at 15 and 16 px,
and "Behind it" read "BehInd It". Reads the font as it was published, and writes ours.

    uv run --with fonttools --with brotli python src/fonts/dots.py PUBLISHED.woff2 OURS.woff2 30"""
import sys

from fontTools.ttLib import TTFont

source, target, up = sys.argv[1], sys.argv[2], int(sys.argv[3])
font = TTFont(source)
names, glyphs = font.getBestCmap(), font["glyf"]
for letter in "ij":
    stem, dot = glyphs[names[ord(letter)]].components
    dot.y += up
font.flavor = "woff2"
font.save(target)
