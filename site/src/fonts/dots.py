"""Raises the dots of i and j in Familjen Grotesk (OFL 1.1). With "slight" hinting, which is usual on Linux, their gap closed at 15 and 16 px,
and "Behind it" read "BehInd It". The ligatures of f go too: their i keeps the low dot, and "first" read "flrst". Reads the font as it was published, and writes ours.

    uv run --with fonttools --with brotli python src/fonts/dots.py PUBLISHED.woff2 OURS.woff2 30"""
import sys

from fontTools.ttLib import TTFont

source, target, up = sys.argv[1], sys.argv[2], int(sys.argv[3])
font = TTFont(source)
names, glyphs = font.getBestCmap(), font["glyf"]
for letter in "ij":
    stem, dot = glyphs[names[ord(letter)]].components
    dot.y += up
for record in font["GSUB"].table.FeatureList.FeatureRecord:
    if record.FeatureTag == "liga":
        record.Feature.LookupListIndex, record.Feature.LookupCount = [], 0
font.flavor = "woff2"
font.save(target)
