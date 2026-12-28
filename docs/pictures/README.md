# The README's pictures

Three drawings in the look of the film and the website: above the ground line is what people see, below it what runs.
Colour says whose a thing is (the colours of `site/src/tokens.json`), shape says what it is: a rounded square is an
app's machine, a cylinder a database, an outline alone a snapshot. Red is what was stopped: a try that did not pass,
a kill, a refused request. In the row of machines a diamond is a workspace: the machine in which a wish's code change
is applied (`docs/specs/04-wish-builder.md`).

| File | What it shows | What in it is counted, and from where |
|---|---|---|
| `wishtree.svg` | The tree with a wish on three of its branches, and under the ground line our server, a machine for each version, the doorman and the database | Nothing. The people and the wishes' sentences are those of our update runs on virtax, where test programs played them |
| `update.svg` | An update behind the app: the snapshot, the five worlds, how each wish ended, the switch and its mark, and every machine of one run as a mark | How each of the four wishes ended, and the machines: run 16 on virtax, of 25 December, the last of the six that passed before release 2 named its new label, `evidence/golden-2/results/golden-2-2026-12-25-072530.txt` and its `.ledger`. `draw.py` reads the machines from the ledger each time. The two kills at the mark are those of other runs (`evidence/kill-switch/`) |
| `request.svg` | One request for data on its way through our server, a version's machine, the doorman and our server again, which checks the pass, and one from the same machine for another person's rows, which our server refuses | The two runs of the hostile version: `evidence/golden-3/results/golden-3-*.txt` |

All three are drawings, and each says so. The pages inside the machines and the browser are drawn, not real pages.
Whose machine asks for whose rows in `request.svg` is our choice for the picture.

`film.jpg` is no drawing of this folder. It is one frame of the film, its eleventh second in the cut of 28 December 2026, made
smaller (1280 by 720), and the README shows it as the link to the film. Below its ground line that frame is a drawing, and the film says so there.

```bash
python3 docs/pictures/draw.py             # draws the three files again
python3 docs/pictures/draw.py --check     # says which stored file differs, and changes nothing
python3 docs/pictures/test_draw.py
```

`draw.py` needs only Python. The test says that the stored files are what it draws, that what `update.svg` and
`request.svg` say is in the runs' own files, and that a picture loads nothing from outside. Nobody but the agent that
drew them has looked at them yet: on 28 December 2026, in a Chromium without a window, at 1200 and at 830 pixels, on
GitHub's light and dark page colours. How GitHub itself shows them was not seen: the repository is private.

**One picture for a light and a dark page.** The look has two grounds, a light sky and a dark earth, and each picture
has both, so it is the same file for both themes.

**Why the letters are outlines.** GitHub shows a README's picture without loading a font, so a text in an SVG is
drawn in whatever font the reader has. `letters.json` holds the outline of each letter that the pictures use, and
where each letter of each text stands. The words themselves are in each file's `<title>` and `<desc>`, for a screen
reader and a search. After a text in `draw.py` has changed:

```bash
uv run --with fonttools --with brotli --with uharfbuzz docs/pictures/letters.py FONTS
```

`FONTS` is a folder with the font files of the film and the website (`familjen-grotesk-latin-wght-normal.woff2`
and its `-latin-ext-`, `patrick-hand-latin-400-normal.woff2` and its `-latin-ext-`). The fonts are Familjen Grotesk
and Patrick Hand, both under the SIL Open Font License 1.1: `familjen-grotesk.LICENSE`, `patrick-hand.LICENSE`.
