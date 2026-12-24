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
- **What the product lacks.** An update hands in a list of its renamed data operations, which a person reviews
  ([contracts/release](../../contracts/release/README.md)). For a renamed label there is no such list, so the owner would have to find the frozen checks
  that use it and change them by hand.

Command: `uv run renamed.py run --release2 <checkout>`. It printed `run/output-renamed.txt`, and every run is in `run/renamed/`.
