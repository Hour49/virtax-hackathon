# First test 2: two more runs after the result

The result is in [RESULT.md](RESULT.md): 6 of 10 wishes survived the update, and the target was 9. **Nothing on this page changes that.** These are
two extra runs, made when the result was known: the checks with the renamed label put in, and a repeat with the product's own check runner.

## 1. The renamed label put into the checks

One renamed label stopped four wishes: the update calls the field "Deadline" now "Due date and time", and our frozen checks fill in "Deadline". What
do the AI's stored answers do when the checks know the new name?

**The rule, written down before the run** (commits bd35a5b and 7680059, at 09:59; the first result is from 10:02):

- **What changes.** Where a frozen check names a field by exactly the label "Deadline", it gets "Due date and time". The update declares this rename
  in its `CHANGES.md`, under "Names that changed". These are 16 places, in wishes 2, 3, 4, 5, 7 and 10.
- **What stays.** Everything else, above all each text that a check expects. "Missed deadlines" in wish 1 and "Another deadline on the same day" in
  wish 10 are names that these wishes brought themselves. The checks of 1, 8 and 9 never fill in that field, and 6 has no check.
- **What runs.** All 16 stored answers of the AI for these six wishes on the update, as they are. There is no new call and no new try. Each runs twice
  on fresh apps that have to agree, with the scripts of the counted result. An answer passes if no step fails.
- **What counts** is the first answer to each wish, because the later ones were written after a failure that only the old label caused. The first
  question would have been the same with the new label: the AI is told only the names that a check adds to the app, and "Deadline" isn't one of them.
- **The other way round:** each of the six checks also runs on the update without the wish, and has to fail there.
- **What it can say** is "passes its check", and never "survived". Nobody judged 2, 3, 4 and 5 on the update, and the plan allows no more judging.
- **What we expect:** that they pass. The agent that looked for the fault followed the skipped steps in the code and thinks so
  ([its answer](run/at-fault/answer.md)). We publish what comes out, whatever it is.

**What came out: every first answer passes its check.** The later answers do too, and without the wish every check still fails.

| Wish | 2 | 3 | 4 | 5 | 7 | 10 |
|---|---|---|---|---|---|---|
| Places in the check that got the new label | 1 | 1 | 2 | 4 | 3 | 5 |
| First answer, old label (the counted result) | fails | fails | fails | fails | fails | fails |
| First answer, new label | passes | passes | passes | passes | passes | passes |
| Steps that were skipped with the old label and pass now | 18 | 0 | 2 | 4 | 3 | 17 |
| Later answers, new label | pass | pass | pass | pass | passes | passes |

- **The four were stopped by our checks and not by the AI's code.** With the new label the test would have moved all ten: wish 6 by git, and the other
  nine by the AI at the first try. 7 and 10 didn't need the second label that the AI gave the field.
- **That isn't "10 of 10 survived".** Nobody judged 2, 3, 4 and 5 on the update, and a passed check is weak proof: in the counted result, judges found
  a line that isn't right in 4 of the 5 wishes whose check passes after the update.
- **In wish 4 we know a gap that its check doesn't see.** The person wants what is still to do at the top. The update has a second list of tasks,
  "Upcoming work", and the AI didn't sort that one. This version would have gone to the person with a passed check. A judge might call that lost, and
  lost unnoticed is the worst outcome of the plan.
- **What the product lacked then.** An update hands in a list of its renamed data operations, which a person reviews
  ([contracts/release](../../contracts/release/README.md)). For a renamed label there was no such list, so the owner would have had to find the frozen
  checks that use it and change them by hand. Since #144 a release names its renamed labels too, a person reviews them, and an update gives such a
  check the new text. The new name was not in the app's list of names either (`contracts/check/app-names.json`): the product's own runner refused all
  six checks with the new label. By the contract that was right. So this section rests on `stand_in.py` alone.

Command: `uv run renamed.py run --release2 <checkout>`. It printed `run/output-renamed.txt`, and every run is in `run/renamed/`.

## 2. The repeat with the product's own check runner

Our own throwaway script, `stand_in.py`, ran all checks of the counted result. The product has a runner of its own, the library `crates/checks`, here
from commit 0e24a30. A small program ([runner/](runner)) gives it the pages and the saved records over HTTP and prints what it says. Every decision
about a step is the library's. Does it come to the same results?

**Yes, in every step.** Each pair of runs was made again on two fresh apps:

| | Pairs of runs | Steps of a check | Another result, or another reason |
|---|---|---|---|
| Before the update | 54 | 1,968 | 0 |
| After the update | 31 | 1,230 | 0 |

- **So the counted result doesn't hang on our stand-in.** The same four wishes fail with the product's runner, at the same step and for the same
  reason. Wish 6 has no check, so its runs have no steps and aren't in the table.
- **One thing differs: the text of the page that a failure shows.** 393 steps failed with both, and in 63 of them the text isn't the same, always on
  the page where a teacher sets a task. `stand_in.py` takes what stands in a list or a text field for text of the page ("Choose class 7a 7b"). The
  product's runner doesn't. No step depended on it, but these words were in all ten failures of its own tries that the AI got back during the move.
- **Which one is right?** [contracts/check](../../contracts/check/README.md) doesn't say; only the README of `crates/checks` does. We think that the
  product's runner is: a page that refuses a form shows again what was typed, and that must not count as saved. The contract should have that sentence.
- **What this doesn't show** is that the two always agree. `stand_in.py` names its known gaps at its top, such as line breaks in `pre`. None of them
  made a difference here.
- **Since 26 December 2026 the two differ on a page that breaks.** For the product's runner, nothing on such a page counts any more, also no link and no
  form, because people never see it ([contracts/check](../../contracts/check/README.md)). We made the repeat once more with it: 16 of the 3,198 steps have
  another result, all of them "this text is not there" in the merges of wishes 3 and 8. git had broken these pages, and the runs had failed already, so the
  counted result stays. No check uses a link or a form on these pages, and all other steps are as in the table (`run/output-product-runner-2.txt`).

Commands: `uv run product.py run --again <part> --release2 <checkout> --runner <program>` for each of the four parts, then `uv run product.py run`,
which compares what is stored. `run/output-product-runner.txt` has what they printed, also for a control with `stand_in.py` itself, which gave exactly
the stored results. Every run of the first repeat is in `run/product-runner/`. Of the second one, only what it printed is stored.
