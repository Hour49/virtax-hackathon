# The page at the domain

The front page of https://wishtree.bogdantruta.com is made from one stored live run of golden path 2. No number on it
is typed by hand: `fill.py` takes each one from the run's own file, by rules that are in its code, and refuses what
it can't read.

**State, 24 December 2026: only a draft can be made.** Run 8 passed with the four people of the page, so its numbers
may fill the page. But the real page says that its pictures are the pages that the run stored, and no run stores a
page yet. Until one does, `fill.py` writes only with `--draft`: the page then has a yellow bar that says why, and
it is not for publishing.

| File | What it does |
|---|---|
| `fill.py` | `--run RESULT.txt --break-it PAGE.html --template index.template.html --out index.html [--shown FOLDER] [--draft]` |
| `index.template.html` | The page, with a mark `{{name}}` for each value. `{{#draft}}...{{/draft}}` stays only in a draft, `{{^draft}}...{{/draft}}` only in the real page |
| `pictures.sh` | `SHOWN OUT`: the eight pictures of the page from the pages that a run stored. Run on invented pages only |
| `test_fill.py`, `test_pictures.py` | Both on the files in this repository. The second one needs a Chromium for one of its tests |

## What the page says, and where it comes from

- **The four cards:** what became of each person's version, from the update's record in the run's file and from the
  machines that the run lists at its end. The sentence on a card is one of four fixed ones, chosen by rule.
- **The counts under them:** the saves that were answered and are there once, the looks at a page and how many showed
  an error or a note of the app, the saves during the switch, and how many of the run's wishes came along.
- **No time.** The runs are made in a nested VM on a busy computer, and their files say that their times are not for
  publishing.
- **Who pressed the owner's buttons:** in `golden-2-live.sh` a test program does. The page says so, and `fill.py`
  writes nothing for a run of another script, so that this sentence is looked at again when the owner's pages are used.
- **The attacks:** counted from the cards of the page "Try to break it" as `evidence/break-it/page` made it. Each card
  that the front page shows has to be on that page in the same state.

## What a run has to store for the pictures

One folder beside the result file, `golden-2-<time>-shown/`, with the page of each person, once before the owner
begins the update and once after the part "what people see":

    <person>-before.html   <person>-before.css
    <person>-after.html    <person>-after.css

- `<person>` is the id: `pupil-3`, `teacher-1`, `parent-2`, `teacher-2` (and `parent-1`, who is not on the page).
- The page is the body of the answer as it came through the router, after the watcher's own sign-in. For Mira the
  page of her wish is `/missed-deadlines`, for Cai `/this-week`; for the other two it is `/`.
- The style sheet is the one that this page asked for (`/app.css` through the same address and cookie): a wish may
  change it.
- A page that could not be fetched is a failed check of the run, not a missing file.
- Everybody in these files is invented, as everything in the test school.

## The order, once a run has stored them

    evidence/break-it/page --out break-it.html --golden ... --attacks ... --attacks ...
    evidence/site/pictures.sh evidence/golden-2/results/golden-2-<time>-shown OUT
    evidence/site/fill.py --run evidence/golden-2/results/golden-2-<time>.txt --break-it break-it.html \
        --template evidence/site/index.template.html --out OUT/index.html --shown evidence/golden-2/results/golden-2-<time>-shown

Then look at `OUT/index.html` in two browsers, at 1280 and at 390, before and after "After the update". The page
still has three marks that wait (the film, the command of the demo, the public address): `fill.py` refuses the real
page while one of them is there.
