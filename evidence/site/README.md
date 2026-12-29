# The page that was at the domain until 28 December 2026

**The page that is online now is made in [`site/`](../../site/README.md).** This folder stays, because `evidence/check-readme` counts the numbers of its
page, and the README, the film and DEMO.md use its pictures. What follows describes the old page.

The old front page of https://wishtree.bogdantruta.com is made from one stored live run of golden path 2. No number on it
is typed by hand: `fill.py` takes each one from the run's own file, by rules that are in its code, and refuses what
it can't read.

**State, 24 December 2026:** run 10 of that day passed and kept the page of each person, before the update and
after it, so the real page can be made from it. Run 8 passed too, and kept no page: for a run like that `fill.py`
writes only with `--draft`, and the page then has a yellow bar that says why and is not for publishing.

| File | What it does |
|---|---|
| `fill.py` | `--run RESULT.txt --break-it PAGE.html --template index.template.html --out index.html [--shown FOLDER] [--wish-run FILE] [--draft]` |
| `index.template.html` | The page, with a mark `{{name}}` for each value. `{{#draft}}...{{/draft}}` stays only in a draft, `{{^draft}}...{{/draft}}` only in the real page |
| `404.html` | The page for every address that does not exist. `fill.py` writes a copy beside the front page. Without it, Cloudflare Pages answers an unknown address with the front page and 200, so a dead link looks alive. Below `/end-it/` and `/past-us/` a stricter rule allows no style in a page, so there it is plain text |
| `pictures.sh` | `SHOWN OUT`: the eight pictures of the page from the pages that a run stored, and a copy of `no-conflict/no-conflict.png` |
| `no-conflict/` | The block "Git said: no conflict": `make.py OUT` merges the ten wishes of first test 2 with git and opens the merged pages in containers (Docker and uv, no virtax, no AI). `said.txt`, `page.html` and `page.css` are what it gave on 24 December 2026. `picture.sh OUT` makes the page's picture of them, and `film.png` for the video |
| `preview.sh` | `OUT`: `preview.png`, 1200 by 630, the picture that a shared link shows. It is the top of the filled page after "After the update", as a browser shows it |
| `test_fill.py`, `test_pictures.py` | Both on the files in this repository: runs 7, 8 and 10, and invented pages. The second one needs a Chromium for two of its tests |

## What the page says, and where it comes from

- **The four cards:** what became of each person's version, from the update's record in the run's file and from the
  machines that the run lists at its end. The sentence on a card is one of four fixed ones, chosen by rule. It stands
  between the person's sentence and their page, so that it is on the first screen and in the preview.
- **What was known before.** The wishes of the page had met the same release in an earlier test. `KNOWN` in `fill.py` has what became of each there, and
  the page says "they ended the same way" only if that is so for each of them. A wish that is not in it writes nothing. Élia's card says that we chose her
  wish (`CHOSEN`). A card of somebody who keeps the old version says when our check would have stopped a right version too, by our own fault: at a step of the
  frozen check that looks for something the release has renamed (`OUR_CHECK`). The small text under the four numbers says that this was not all: git's version had a broken page too, in this run
  if the run stored it, or in earlier runs with the same build (`GITS_VERSION_BROKE`); if neither is so, nothing is written. A card of a version that looked different says that it needed the owner's yes and who gave it. A card of a version whose check nobody could do to its end with the live data ("I have read this", [spec 05](../../docs/specs/05-update-tester.md))
  says that the owner had to read that, and it is not counted as one that looked different. If it looked different too, the card and the small text say both. Nothing is written if the run's lines and the update's record name other wishes, or if the check of a wish proves nothing (`own_check` is `looks_different`): the owner is asked about that as well, and the page has no words for it.
- **Nobody in the run made a wish.** We wrote the sentences, the versions were built before the run and outside of
  our server, and a test program put them in (`apps/control/tests/golden-2-live.sh`). The page says so at its top.
- **Whether our server can build a new wish:** without `--wish-run` the page says "Our server can't build a new wish
  yet: no run on virtax has gone from a sentence to the yes." With `--wish-run FILE`, the stored result of
  `evidence/golden-1/live.sh` (`golden-1-DATE-TIME.txt`, with its `-wishes.json` beside it), it tells every stored run in the folder of FILE. For one that passed
  it says what it did: the day, the sentence, how many people asked for it, how many kept it and how many said no, that an AI wrote
  the change and that a test program made the clicks. The sentence and the people come from the stored wishes, and
  the run's own lines have to say the same of each person. A run passed if it ended with 0 and has no FAILED line and
  no failed check in either of its two sums (the people in the browser, and the script). Runs that did not pass are
  counted and named as such, and if none passed the page says that our server can't build a new wish yet. Several
  runs that passed are told together ("in N of M runs"), each sentence once, and "in each run" only of what every
  run has. Nothing is written if a run that passed has no stored
  wishes or wishes of a shape that the page has no words for. No time, no count of checks, and nothing of what the wish's own check said.
- **A wish that then met an update:** if one stored run in the folder of `--wish-run` is called `wish-update-DATE-TIME.txt` (`UPDATE=yes evidence/golden-1/live.sh`),
  the page tells it in a paragraph of its own: the day, the sentence, that its code no longer worked on the new release and the AI wrote it again, that it needed the owner's yes, and
  that it is one run and not the one of the page, with a sentence that we chose while we knew the release, and test programs as the people and the owner. Each of these is read
  from the run's own lines or from the update's record in it. Nothing is written if one of them is missing, if the run did not pass or ended in
  another way, or if there are two such runs: the page has no words for these.
- **The figure with every machine of that run:** the numbers above and below it come from `evidence/every-machine/count.py`, which counts virtax's events and compares them with our
  ledger. The two drawings are stored beside it, and `pictures.sh` copies them as `machines-wide.svg` and `machines-narrow.svg`. The narrow one is for screens up to 1,100 px, because letters
  that get smaller with the drawing can't be read there. Nothing is written if the counts don't fit, if the drawings are of another run, or if other machines are left than the three that the
  drawings name. Without such a run the page has no figure.
- **The tree and its red crosses** are of run 8, whatever run the page is made from, and the text below it says so. The drawing is `evidence/golden-2/tree/tree.svg`, made from the ledger of that run; `pictures.sh` copies it.
  What opens at a cross is the reason that the run stored in the update's record, with the words that `fill.py` has for it, and as our server gave it to the AI (without what stood on the page). The drawing knows only how many
  tries of a wish failed, and not which cross is which: so the page puts a letter at each one, and says beside the letter which try it is. Nothing is written if the drawing has another number of crosses at a branch than the run has
  failed tries, if a reason has no words here, or if somebody was on a version that failed. No script: they are `<details>`, and a letter in the drawing is a link to its text, which today's browsers open.
- **How often the whole update passed:** counted from the stored runs that lie in the folder of the run's file and
  are not newer than it. A run passed if its file says "N checks, 0 failed" and "ended with: 0". The page names the
  runs that passed, those that failed between the first and the last of them, and those before the first. "By a
  mistake of ours" is said of a failed run only if `OURS` in `fill.py` names it with the place where its cause is
  written down; another failed run in between writes nothing, until somebody has looked. A newer run that did not
  pass is named as a later run (one such run with why, in half a sentence from its own lines, if its only failed
  check is the one about broken pages and every answered save was there), and with a newer run that passed nothing is written: the page says that its numbers
  are those of the last run that passed. A run with a planted mistake (its own file says "wishes with a planted
  mistake:" with something else than "none") is none of these, whenever it ran: it is named apart, never counted as
  a run that passed or did not pass, and no page is made from it. If one of them passed, the page says that its
  planted mistakes were stopped before anybody had them, and only if the run says of each named wish "the owner was
  never asked about the build with the planted mistake". For two that passed the page has no words yet.
- **The counts under them:** the saves that were answered and are there once, the looks at a page and how many showed
  an error or a note of the app, the saves during the switch, and how many of the run's wishes came along.
- **The block "Git said: no conflict"** is fixed text in the template, about first test 2 and not about the run of the page. `evidence/check-readme` counts its numbers in
  `evidence/first-test-2/run/wish-*/move/result.json`. That one renamed field broke all three pages is in `no-conflict/said.txt`: with nothing changed but its name, each of them answers 200 and the whole check of its wish passes (for Cai's wish with the form's new label in the check, too).
  Its picture is a page that a container answered, and says so on it.
- **No time.** The runs are made in a nested VM on a busy computer, and their files say that their times are not for
  publishing.
- **Who pressed the owner's buttons:** in `golden-2-live.sh` a test program does, and the page says so. Which
  sentence it gets is read from two lines of the run: a call in the owner's place ("it has begun", "the owner says yes
  to each question"), or the clicks sent through the owner's real pages ("the owner presses "Begin" on their page",
  "the owner looks at the pages of each question and says yes there"; since run 13 "the owner opens each question, ... and answers there", and then the line of each wish has to say "said yes"). Any other pair of lines, or a run of another
  script, writes nothing.
- **The pictures are of the same run.** The real page says so. It is refused unless the run's file says twice that
  the page and the style sheet of each person are kept, and the folder given with `--shown` is the one that lies
  beside that file under its name with `-shown`.
- **What is not there yet is not on the real page:** the film, the one command of the demo and the public address
  stand only in a draft, each with a mark that waits. A real page with such a mark is refused.
- **The attacks:** counted from the cards of the page "Try to break it" as `evidence/break-it/page` made it. Each card
  that the front page shows has to be on that page in the same state. How many scenes ran on virtax is counted from the groups there, which each say it once.
- **The link to "End our server at any moment"** (`/end-it/`, made by `evidence/end-it/build`): fixed text in the
  template, and never without what is a stand-in there: "our update code in your browser, virtax and the database are
  stand-ins there". That page runs a script of its own. This one still has none. Whether `/end-it/` is online is not
  this folder's matter.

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

## The order

    evidence/break-it/page --out break-it.html --golden ... --attacks ... --attacks ...
    evidence/site/pictures.sh evidence/golden-2/results/golden-2-<time>-shown OUT
    evidence/site/fill.py --run evidence/golden-2/results/golden-2-<time>.txt --break-it break-it.html \
        --template evidence/site/index.template.html --out OUT/index.html --shown evidence/golden-2/results/golden-2-<time>-shown \
        --wish-run evidence/golden-1/results/golden-1-<time>.txt
    evidence/site/preview.sh OUT
    evidence/check-readme --page OUT/index.html     # each number once more, against the stored runs

Then look at `OUT/index.html` in two browsers, at 1280 and at 390, before and after "After the update", and at
`OUT/preview.png`. Made so from run 10 on 24 December 2026 and looked at in Chromium (1280, 900, 390) and Firefox
(1280). Whether it is online is not this folder's matter.

## What the page can't know

- **Scripts that the server adds.** The page has no script of ours, and says only that. What reaches a browser
  depends on the server in front of it.
- **The idle forks:** the row about them is fixed text in the template. The 379 seconds are what the rule gives with the server's own costs, for a fork that has never slept (`crates/fleet/tests/machines/idle.rs`, explained in `docs/specs/01-fleet.md`),
  and the room that a sleep takes on the disk is from two runs (`evidence/machines/tries/README.md`). No rule of `fill.py` reads them, and `evidence/check-readme` compares the seconds and the run of 12 sleeps with these files.
