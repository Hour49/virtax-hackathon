# The README's pictures

Three drawings that explain something, and [the pictures of the front page](#the-pictures-of-the-front-page): the name, one wish as it was
recorded, and a picture for links.

The three drawings are in the look of the film and the website: above the ground line is what people see, below it what runs.
Colour says whose a thing is (the colours of `site/src/tokens.json`), shape says what it is: a rounded square is an
app's machine, a cylinder a database, an outline alone a snapshot. Red is what was refused, and the test that fails without the wish. A
strip of paper is a wish, as its person wrote it.

| File | What it shows | Where it comes from |
|---|---|---|
| `wishtree.svg` | One wish of Mira on the tree, in four stages from left to right: a thin twig (Ask), the twig with the numbers of the phase "Checking your wish", the test, the build and the try, a branch of its own (Keep), and the branch with one more person on it, in a box of their own: others can use it, which ran once on virtax, with one person joining and with another person's wish. Under the ground line Mira's sentence on a strip beside the app, and the diagram of a wish, with the same numbers on its ways and the list of the steps | The tree and the diagram are the website's own drawings, `site/src/one-tree.js` and `one-diagram.js`. The steps have the names of the README's list "A wish". Nothing is counted |
| `update.svg` | The diagram of an update, drawn at step 3, Compare, with the list of the steps 1 Copy to 5 Switch. The person in it is the owner of the app, who decides at step 4 | The website's `one-diagram.js`, and the names of the list "An update" in `docs/RESULTS.md`. Nothing is counted. Of the five worlds that are compared it shows four: the old app runs twice |
| `request.svg` | One request for data on its way through our server, a version's machine, the doorman and our server again, which checks the pass, and one from the same machine for another person's rows, which our server refuses | The two runs of the hostile version on 24 December 2026: `evidence/golden-3/results/golden-3-2026-12-24-*.txt`. A third one, of 28 December, is in the README's table |

All three are drawings, and each says so. The pages inside the machines and the browser are drawn, not real pages.
Mira's wish went this whole way on virtax twice, on 28 December 2026 ("A wish" in [docs/RESULTS.md](../RESULTS.md#a-wish) has the link). Nobody
has joined Mira's branch: sharing ran once on virtax, with another person's wish and one test program joining
(`evidence/shared-branch/README.md`), and the picture says so under its fourth tree. Whose machine asks for whose
rows in `request.svg` is our choice for the picture.

`film.jpg` is no drawing of this folder. It is one frame of the film, 150.1 s into the cut of 30 December 2026 (174.5 s long),
made smaller (1280 by 720), and the README shows it as the link to the film. The tree in that frame is a drawing. The window
beside it shows the app as it was recorded on virtax on 28 December 2026, after an update in the same run, where a test program typed and
clicked (`evidence/golden-1/results/film-2026-12-28-203254.txt`). The frame's own line says "drawing" and which take is in the window.
For another cut, the last command below makes the frame again: change the second, and this paragraph.

```bash
python3 docs/pictures/draw.py             # draws the three files and banner.svg again
python3 docs/pictures/draw.py --check     # says which stored file differs, and changes nothing
python3 docs/pictures/test_draw.py
node docs/pictures/shapes.mjs --check     # says whether shapes.json is still what the website's two drawings give
ffmpeg -ss 150.1 -i FILM.mp4 -frames:v 1 -vf scale=1280:720:flags=lanczos -q:v 4 docs/pictures/film.jpg   # the README's frame of the film
```

`draw.py` needs only Python. It reads the tree and the diagrams from `shapes.json`, which `shapes.mjs` writes with
node from the website's two files, without changing a line of them: the tree without its words, which `draw.py` sets
larger at the places that the drawing names, and the diagrams with their own words, which `draw.py` turns into
outlines. After one of the two files has changed: `node docs/pictures/shapes.mjs`, then `letters.py` (below) if a word
changed, then `draw.py`. No test fails when the website's drawing changes and these pictures stay behind: the check
above says it.

**The phase "Checking your wish"** is one setting, `OKAY` in `draw.py`, and it is on: the list of a wish in `docs/RESULTS.md` has it as
its second step, and the pictures use that list's names and numbers. With it off, the tree, the diagram and the list
have five steps. The test holds the setting to that list.

The test says that the stored files are what `draw.py` draws, that the steps in both pictures have the names and
numbers of the lists in `docs/RESULTS.md`, that what `request.svg` says is in the runs' own files, and that a picture loads
nothing from outside. Only AI agents have looked at them yet. The one that drew them did it on 28 December 2026 in a
Chromium without a window, at 1200 and at 800 pixels, on GitHub's light and dark page colours. The orchestrator saw
stills of 800 pixels on both colours, and a reader stills of 800 pixels on the dark one. How GitHub itself shows them was
not seen: the repository is private.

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

## The pictures of the front page

| File | What it shows | Where it comes from |
|---|---|---|
| `banner.svg` | The name, "Apps that become yours", and a tree with one wish on it: the amber branch is one person's own version. Nothing is claimed or counted | `banner` in `draw.py`. The tree is the website's, at the step Keep, from `shapes.json` |
| `wish.gif` | One wish: the button, the sentence, "We are on it", the trial, "Keep it", and the new page in Mira's own app. 14.5 seconds, again and again | The stored take of [the second film run](../../evidence/golden-1/README.md#the-second-film-run-of-28-december), on virtax, 28 December 2026: `evidence/golden-1/results/film-2026-12-28-203254.mp4`. `wish.py` names each piece with its seconds |
| `social-preview.png` | The same as the banner, 1280x640, for GitHub's picture of a link to the repository. It is not in the README: a person uploads it in the settings of the repository | `social` in `draw.py`, drawn by Chromium |

```bash
python3 docs/pictures/draw.py          # banner.svg, with the three drawings
python3 docs/pictures/wish.py          # wish.gif. Needs ffmpeg (made with 8.1.3)
node docs/pictures/social.mjs          # social-preview.png. Needs Python and the Chromium of evidence/browser
python3 docs/pictures/test_front.py    # the files are what the scripts say. Needs only Python
```

**What to know about `wish.gif`:**

- **A test program types and clicks,** no person. The pointer was drawn by the script of that run.
- **Waiting is left out:** about 68 seconds in which the wish was built and tested, pages that load, and a pointer that stands still. What is there runs at its real speed.
- **The view moves closer** to the panel and to the new page, so that a phone can show the words. Nothing is drawn into the pictures, and a GIF has at most 256 colours.
- The page has the mistake that [the run's page](../../evidence/golden-1/README.md#the-second-film-run-of-28-december) names.

The test says that `banner.svg` is what `draw.py` draws, that `wish.gif` has the pieces of `wish.py`, its length and at most 5 MB, and that `social-preview.png` has its size.
It doesn't say that the GIF and the PNG are what the scripts would make today: after a change, run the scripts. An AI agent has looked at them on 30 December 2026, in a Chromium without a
window, on GitHub's light and dark page colours, at 830 pixels and as wide as on a phone (328). How GitHub itself shows them was not seen.
