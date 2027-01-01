# The fourth wish: one that comes along to release 2 by itself

**24 December 2026. In containers, not on virtax.** One more wish for the school app, built by the AI on release 1. Its change still fits
release 2, and its frozen check passes there without a question to the AI. None of the ten wishes of
[first test 2](../first-test-2/RESULT.md) that has a check did that, so a whole update had nobody yet whose version simply comes along.

> Élia Vânt, pupil: **"At the top of my home page, tell me how many of my tasks I have handed in."**

**This wish was chosen with release 2 known.** It changes `pages/home.php`, a page in which release 2 changes two sentences. So it shows that
the case "the change still fits, nobody asks the AI" works. It says nothing about how often that happens: for that, see first test 2, where
the wishes were written before anybody saw the update.

## What was done

1. **The words were frozen first.** [wish.md](wish.md) has the sentence and its "Done when" lines. Its sha256 and the time are in
   [wish.md.sha256](wish.md.sha256), written before the first call. Only the folder in front of the file name was taken out of it later. The AI saw release 1 only, and of this file only the role and the sentence.
2. **Built twice** with the scripts of first test 2 (`ft2.py build`, `claude -p`, Opus 5.6, highest effort). Both checks and both changes
   were usable at the first try. 4 calls, 14.1 minutes added up, $2.89 at list price. Everything asked and answered is in
   [run/wish-11](run/wish-11).
3. **Moved without a call:** `ft2.py move --calls 0` wrote [`"moved_by": "merge", "conflicts": []`](run/wish-11/move/result.json).
4. **Applied with the product's own merge code.** [proof/carry.rs](proof/carry.rs) is a small program around
   `yours_wishes::change::{parse, apply}`. It applied both stored changes to the files of release 1 and of release 2
   ([proof/product-apply](proof/product-apply)). On release 2 its files are byte for byte those of `git merge` and of the contract's Python
   (`same_as_git_merge`, `same_as_contract_python` in [proof/result.json](proof/result.json)).
5. **The frozen checks ran in fresh containers,** each twice, with the product's files and again without the wish, once with the stand-in
   runner of first test 2 and once with the product's runner ([proof/prove4.py](proof/prove4.py), 32 worlds):

| Build | Release | With the wish | Without it | The same with the product's runner (`crates/checks`) |
|---|---|---|---|---|
| 1 | 1 | passes, 10 of 10 steps | fails, 4 steps | the same |
| 1 | 2 | **passes, 10 of 10** | fails, 4 steps | the same |
| 2 | 1 | passes, 18 of 18 | fails, 4 steps | the same |
| 2 | 2 | **passes, 18 of 18** | fails, 4 steps | the same |

The raw answers of each run are in [proof/stand_in](proof/stand_in) and [proof/product_runner](proof/product_runner).

A control from first test 2 went through the same program: the change of wish 1 fits release 2
([its files](proof/product-apply/control-wish-01-release-2)), and its page is then broken, as with git. So "fits" alone is not enough, and
the check has to run.

![Élia's home page on release 1, with a box "Tasks handed in, 3 of 6"](pictures/elia-release-1-1280.png)
![The same page on release 2, with the same box and "Upcoming work" in the menu](pictures/elia-release-2-1280.png)

The pictures are build 1, served from containers. The agent that ran this looked at the home page as six people on both releases: Élia has
3 of 6, Ana 2 of 6, Lina 1 of 2, Nico 4 of 6 (his late work counts), and a teacher and a parent have the page as before. No fresh judge
has looked.

## What it does not show

- **A passed check means that the wish does what its check looks for.** Build 1's check looks for the number under the heading "Tasks
  handed in" and not for "of 6". Build 2's check looks for the number anywhere on the home page, so a page that happens to have a "4" in
  a date would pass its first step. Build 1 is the stricter one.
- Nothing is saved by this wish, so it shows no record that survives an update.
- The stand-in of first test 2 served the pages, not our router and data rules. Nothing ran on virtax.
- One wish, chosen for the purpose.
- The two tools ran in a scratch folder (see below). They were not run again from this folder.

## For a live run of golden path 2

The layout is that of `evidence/first-test-2/run`, so the live test can read it the same way:

| | |
|---|---|
| Folder of the wish | `evidence/fourth-wish/run/wish-11` |
| Change and check to take | `build-1/change.txt`, `build-1/check.json` |
| Author | `pupil-3` (Élia Vânt). Cai Vânt, `parent-2`, is her parent |
| Words | `At the top of my home page, tell me how many of my tasks I have handed in.` |
| Built on | release 1, `guests/class-app`, as copied from commit `d7626be`. The app, the contracts and the merge code are unchanged since, up to `c7c9316` |
| Expected | The merge fits and no page breaks. Its own check passes on release 2. Nobody asks the AI |

The product's comparison of old and new passes it too, in every stored live run that had this wish (`evidence/golden-2/results/`). Build 1
adds two rules to `public/app.css`, and release 2 changes that file too.

## How it was run

In a scratch folder `$W` outside of the repository, because the scripts refuse a working folder under a user's home. `$W/tree` held
`guests/class-app`, `contracts` and the scripts of `evidence/first-test-2` from commit `d7626be`, and `$W/tree2` the same with
`guests/class-app-v2` in the place of `guests/class-app`. From `$W/tree/evidence/first-test-2`:

```bash
uv run ft2.py build $W/run --wishes $W/wish.md --only 11 --calls 8 --jobs 2
uv run ft2.py move $W/run --wishes $W/wish.md --only 11 --release2 $W/tree2 --calls 0
carry $W/tree/guests/class-app $W/run/wish-11/build-1/change.txt $W/proof/product-apply/build-1-release-1   # and so on, four times
uv run prove4.py $W <the built ft2-runner>
```

`carry` was built as an example of `crates/wishes` (`cargo build --locked --example carry`), and the runner from
`evidence/first-test-2/runner`. [output-build.txt](output-build.txt), [output-move.txt](output-move.txt) and [proof/output-prove4.txt](proof/output-prove4.txt) are what the
commands printed. Docker 29 on Linux, on a desktop PC.
