# First test 2: two more runs after the result

The result is in [RESULT.md](RESULT.md): 6 of 10 wishes survived the update, and the target was 9. **Nothing on this page changes that.** These are
two extra runs, made when the result was known: the checks with the renamed label put in, and a repeat with the product's own check runner.

## 1. The renamed label put into the checks

One renamed label stopped four wishes: the update calls the field "Deadline" now "Due date and time", and our frozen checks fill in "Deadline". What
do the AI's stored answers do when the checks know the new name?

**The rule, written down before the run:**

- **What changes.** Where a frozen check names a field by exactly the label "Deadline", it gets "Due date and time". The update declares this rename
  in its `CHANGES.md`, under "Names that changed". These are 16 places, in wishes 2, 3, 4, 5, 7 and 10.
- **What stays.** Everything else, above all each text that a check expects. "Missed deadlines" in wish 1 and "Another deadline on the same day" in
  wish 10 are names that these wishes brought themselves. The checks of 1, 8 and 9 never fill in that field, and 6 has no check.
- **What runs.** All 16 stored answers of the AI for these six wishes on the update, as they are. There is no new call and no new try. Each runs twice
  on fresh apps that have to agree, with the scripts of the counted result. An answer passes if no step fails.
- **What counts** is the first answer to each wish, because the later ones were written after a check had failed that nothing could pass. The first
  question would have been the same with the new label: the AI is told only the names that a check adds to the app, and "Deadline" isn't one of them.
- **The other way round:** each of the six checks also runs on the update without the wish, and has to fail there.
- **What it can say** is "passes its check", and never "survived". Nobody judged 2, 3, 4 and 5 on the update, and the plan allows no more judging.
- **What we expect:** that they pass. The agent that looked for the fault followed the skipped steps in the code and thinks so
  ([its answer](run/at-fault/answer.md)). We publish what comes out, whatever it is.
