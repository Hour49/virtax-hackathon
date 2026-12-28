# First test 2: 6 of 10 wishes survived the update

**The target was 9 of 10, so we missed it.** Ten invented wishes were built into a small school app. Then the app got an update, and each wish
had to come along. Wishes 2, 3, 4 and 5 were not moved: in the product, those four people would stay on the old version. By the plan's count
none was lost unnoticed, but two came close ([see below](#what-the-count-hides)). [PLAN.md](PLAN.md) set the words and the target before we saw
the update.

**"Survived" doesn't mean right.** It means that what was right before the update is still right after it. Each wish has three to five
[lines](../plans/wishes.md) that say when it is done. Before the update the judges found 35 of 45 lines right, and only wishes 4, 5 and 7 right in
every line, 4 and 5 by one judge and 7 by both. Of these only 7 was moved. In the six moved wishes the same 19 of 27 lines are right before
and after.

| | Wish | Right before | Git alone | The AI | Our check | Right after | Outcome |
|---|---|---|---|---|---|---|---|
| 1 | Two deadlines missed in a row | 3 of 5 | broken | 1st try | passes | 3 of 5 | survived |
| 2 | Long tasks as steps to tick off | 3 of 4 | conflict | failed | fails | | **not moved** |
| 3 | One page for this week | 4 of 5 | broken | failed | fails | | **not moved** |
| 4 | What is still to do first | 5 of 5 * | conflict | failed | fails | | **not moved** |
| 5 | "Tomorrow" instead of a date | 4 of 4 * | conflict | failed | fails | | **not moved** |
| 6 | Bigger letters, shorter lines | 3 of 5 | moved | | has none | 3 of 5 | survived |
| 7 | Start from an old task | 4 of 4 | conflict | 2nd try | passes | 4 of 4 | survived |
| 8 | One page for each pupil | 3 of 5 | broken | 1st try | passes | 3 of 5 | survived |
| 9 | Put messages away | 4 of 5 | conflict | 1st try | passes | 4 of 5 | survived |
| 10 | Warn of two deadlines on a day | 2 of 3 | conflict | 2nd try | passes | 2 of 3 | survived |

"Right": both judges say yes (\* only one looked). "Broken": merged, but a page broke. "Failed": all three tries.

## What moved them, and what stopped the four

- **Git alone moved 1 of 10:** wish 6, which changes only the style sheet. It also merged 1, 3 and 8 without a conflict, but then a page was
  broken, because the update renamed a data field. Our check caught all three. The AI moved five more.
- **One renamed label stopped the four.** The update calls the field "Deadline" now "Due date and time", and says so in its `CHANGES.md`. The
  checks of 2, 3, 4, 5, 7 and 10 fill in that field, and by the plan a check never changes. All 14 failed tries failed first at that step.
- **7 and 10 passed because the AI gave the field a second, visible label "Deadline"**
  ([picture](run/judges/first/wish-10-v2-second-label.png)). It is there for the check. In 7 both judges found the sentence with it odd.
- **Check or code?** A fresh agent read both for the four, and wasn't told what we think. [Its answer](run/at-fault/answer.md): the check, all four
  times. It was right before, and still has the old label. By [our contract](../../contracts/check/README.md) an update keeps such a label or the
  owner revises the check. Neither happened. In 4 it also found a gap that the check can't see: the update has a second list of tasks, and the AI
  didn't sort that one.

## What our checks are worth

An AI wrote each check from the person's words, before the code. Before the update all nine passed, but the judges found a line that isn't right in
6 of the 9 wishes (1, 2, 3, 8, 9 and 10). After it that is so in 4 of 5 (1, 8, 9 and 10). **A passed check shows that the app does what the AI
understood, not what the person meant.** The AI never saw the lines, on purpose. Whether 2 to 5 would work after the update is open: their
checks failed at a label, and nobody judged them there. With the new label in the checks they pass ([EXTRA.md](EXTRA.md)).

## What the count hides

- **Wish 6 got worse.** Before, the date on a task's page was a quarter bigger than in the normal app (20 pixels, not 16), as asked. The update has it
  in a new box at 19 pixels, with or without the wish. That line was wrong before for other reasons, so by our count it can't be lost.
- **Wish 9 hid new messages after the update.** They had the numbers of messages that were put away before, because our test starts the updated app
  with fresh data and keeps what the wish saved. With both fresh, they all showed up. Both judges blame the test. Whoever counts it against the
  app gets 5 of 10, and one lost unnoticed.
- **Wishes 5 and 6 change the app for other people too.** Our rules for all wishes forbid it, but no line covers it.
- **The judges differ in one line,** before and after: in wish 10 the warning also comes if only another teacher set a task for that day. The
  first says yes and the second no, so it isn't right.
- **Both couldn't tell one line,** before and after: in wish 1, two missed tasks with the same deadline. No pupil has two in the test data, and
  the app takes no deadline in the past. It counts as not right.

## How it was done

- **Frozen first.** The app is commit d0cbf5b, the update 3895c0e, the frozen wishes and checks 164c264. Until then we, the agents who wrote the
  wishes, the prompts and this page, had seen nothing of the update. We only knew from spec 05 that it changes the data format and may rename a
  data operation. The agent that directs us had read the plan for it (spec 07) and an early comment that named one page, and told us nothing.
- **Who made the update:** one Codex agent. The agent that directs it and wrote its tasks checked its session logs, not only the tasks, just before
  the last commit (comment 8014184297 on #19). Its worktree had no `evidence/` folder, no specs and no `contracts/check`, `failure`, `journey` or
  `seed`. In all its sessions there, no command, output or message names `evidence/plans`, `faults.md` or `wishes.md`. **It was not locked out,
  though:** the whole repo was elsewhere on the same disk. It just never opened it. The directing agent had read our list of
  [planted faults](../plans/faults.md), which tells what each wish is about, but not the wishes. We don't know if that was before it wrote the
  tasks, which name neither. A separate Claude agent reviewed the update, and its findings went to the author.
- **No person judged.** Two fresh AI agents did, with a browser (`run/judges/`). They got the wish, its lines and what the words mean, but not the
  code, our check or how hard we thought it was. When the first one's context was full, its session went on (08:21 to 08:24). It only checked that every
  line has an answer and that nothing runs, and changed no file. The second judged the six wishes in which the first found something wrong, and of the
  rest 7 and 10, which have the smallest sha256 of `164c264/wish-NN`. It saw the name of the folder with the first answers and opened nothing there.
  After wish 8 it went on in a new session from its notes. The rule for two judges was written at 08:25, before the second judge began; our log first
  gave it a later time by mistake.
- **Our scripts had a mistake.** They couldn't start the updated app, and would have shown the AI the old data format. Now each app starts with its
  test data in place, and the AI gets them like the app (46fac8b). We found it before the move's first call and before anybody saw a wish on the
  updated app, and repeated all 56 earlier runs: 3,936 steps, all the same (`run/output-repeat.txt`). A later fix (718e070) only concerns tidying up.
- **Trouble.** The build was interrupted twice, by low memory and a restart of Docker. The six lost calls are no tries.

## What this doesn't show

- One app, one update, ten invented wishes, each moved once: we don't know how a second run would differ. One model, Claude Opus 5.6, wrote
  checks and code and judged. It can misread a wish the same way each time.
- Coding agents on a subscription did the work (`claude -p`), not the product's own client. The app got one HTML element per line before the test,
  which makes merging easier.
- It ran in Docker with stand-ins, not on virtax. The app's stand-in is stricter than the product: it refuses a form that sends one name twice, and
  small records of any family but `family-steps`. No try failed for that. Our own `stand_in.py` ran the checks; the product's runner of
  then repeated them, with the same result in each step ([EXTRA.md](EXTRA.md) says what differs since).
- For now the product refuses wishes about the look alone. The test built 6 anyway. Pages that a wish doesn't touch were not compared.

## Numbers

From `uv run ft2.py summary run` and `python count.py run` (`run/output-summary.json`, `run/output-count.txt`), on one Windows PC with Docker 29.6.1.

- **Calls:** 49 to build everything twice (282.7 minutes added up, 1,349,637 tokens in, 2,111,951 out, $50.12 at list price), and 19 to move (52.0
  minutes, 629,000 in, 391,801 out, $12.87).
- **Tries:** all 20 builds worked, with at most two for the check and two for the code. 23 of 68 answers failed: 7 checks used a name that they had
  not declared, 2 changes had a wrong format, 14 failed their check. None failed only for a code fence or words around it. Every check ran twice, on
  fresh apps, and the two always agreed. None passes on the update without its wish.
- **Each build against the other's check,** 18 runs. By our script 9 passed, 2 failed only for other names, and 7 because the page said something
  else. By our own reading all 9 come from names: the two builds called a button, link or heading differently, and later steps failed for that.
  What it can't show: after a missing name 9 to 34 steps were skipped in wishes 2, 7 and 9.
