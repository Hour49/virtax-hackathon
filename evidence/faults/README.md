# Planted faults: what does each test notice?

We break rebuilt wishes on purpose, one small thing at a time, and look at which of our tests notice it. Next to them stand changes that do no harm:
a test that stops everything would catch every fault, too. The [list](../plans/faults.md) is from before anybody tuned the comparison.

```bash
evidence/faults/run.sh                  # needs Docker, uv and jq. Under a minute after the build
OLD_LABEL=1 evidence/faults/run.sh      # the same with a release 2 that has not renamed the label "Deadline"
python3 evidence/faults/show.py FILE    # a result file as the table below. With --steps F02: step by step
python3 evidence/faults/test_show.py    # the counting itself
```

**No virtax, no AI, no key.** Real: both releases of the class app in containers, the data endpoint with its rules, the check runner, the recorder, the
comparison, and the checks and journeys of the owner. Fakes: virtax and the database. The versions are the ones that the AI built in
[first test 2](../first-test-2/RESULT.md).

## The first ten of sixty, 24 December 2026

They are the first five of each kind on the list, not picked. [EXPECTED.md](EXPECTED.md) has our guesses and the rule for counting. It was committed before the first run
(40d9c25) and has not changed. Two runs
([first](results/2026-12-24-124114.json), [again](results/2026-12-24-125242.json)) gave the same answer in every step.

Each result file names the commit that ran, so also the comparison that gave the answers: 3c0d3e1 for the second run and for the one with the old label. The
first ran on 40d9c25 with a runner that was not committed yet. When the comparison or the recorder changes, the numbers can change too, so we run it again then
and keep the old results.

| Line | App's checks | Check of the wish | Comparison | Seen by |
|---|---|---|---|---|
| F01, the wish's list is gone | through | **stops** | asks | check, comparison |
| F02, dates are back in messages | stops, also without the fault | through | stops, also without the fault | comparison, only with the owner's journeys |
| F03, only the look is lost | through | has none | **asks** | comparison |
| F04, works only for the people in the check | through | through | stops, also without the fault | **nobody** |
| F05, always the first pupil's tasks | through | **stops** | asks, also without the fault | check |
| H01, only the release is new | through | has none | through | |
| H02, another sentence on another page | through | through | asks | |
| H03, a list has a new look | through | through | **stops: false alarm** | |
| H04, a new detail for each pupil | through | through | asks | |
| H05, an operation has a new name | through | through | **stops: false alarm** | |

**4 of 5 faults are seen by at least one test. The comparison stops 2 of 5 harmless changes, and asks a person about 2 more.** Ten lines are few: this
shows what kind of thing goes wrong, and not how often.

"Seen" means that a test says something else than about the same wish without the fault. That is stricter than "stopped": F04 is stopped, but so is the
right version.

## After the first repair, 24 December 2026

F04 showed that nobody looks as the person who asked for the wish. So whoever made it now uses the version in the comparison too, whoever is in the check. Our guesses are in
[EXPECTED-2.md](EXPECTED-2.md), committed before the runs (10429f4). The comparison itself is the same as before, and so are the ten lines.

| | Before ([3c0d3e1](results/2026-12-24-125242.json)) | The author plays their own day ([10429f4](results/2026-12-24-131752.json)) | and opens the pages of the check ([88bece1](results/2026-12-24-133800.json)) |
|---|---|---|---|
| Faults seen by at least one test, of 5 | 4 | 4 | **5** |
| F04, works only for the people in the check | nobody | **nobody** | the comparison |
| Harmless changes that the comparison stops, of 5 | 2 (H03, H05) | 2 | 2 |
| Harmless changes that it asks a person about, of 5 | 2 (H02, H04) | 2 | 2 |
| Steps in each world, wish 2 | 68 | 77 | 82 |
| Steps in each world, wish 5 | 67 | 76 | 81 |

- **The first step wasn't enough,** although we had promised it. The owner's journeys know nothing of a wish. For pupil-3 they open two short tasks, and the wish only
  shows on long ones. So the author now also opens every page where a step of the check ended.
- **What it costs:** up to 14 steps more in each of the five worlds, about a fifth. Nothing if the author is in the check, as in wishes 1 and 8. We have not measured the time on virtax.
- **The author here is chosen by a rule,** because nobody wrote down who made the wishes: the first person with that role who isn't in the check.
- The author only opens those pages. If a version *saves* wrongly for its author alone, the comparison sees it only where their own day saves something.

## Why, in the first run

1. **One renamed label causes both false alarms.** Release 2 calls a field "Due date and time" and no longer "Deadline". A check knows one name, so its step works in one of
   the two releases only. After that the two sides show different things, and the version is blamed. With the old label kept ([result](results/2026-12-24-125739.json)), the comparison stops
   none of the five, asks about 2 (H03, H05), and also sees F05. This second run was our idea after the first one, so it explains the table and doesn't replace it.
2. **A style rule at another place asks about every page.** In H05, the AI wrote the same rules for its list again, at another place in the style file. The last
   rule wins in a browser, so a person has to look. But the file is on every page: 47 of 68 steps ask because of it, for one cause.
3. **A wish that also covers a page that is new in the release is stopped.** Wish 5 takes away dates "wherever the app shows one". Its rebuilt version does so on the new page "Upcoming work",
   too, as it should. The old app has no such page, so nothing says that this belongs to the wish. It is stopped with and without F02.
4. **Nobody looks as somebody else.** Only the people in the check used the version in the test worlds. F04 works for exactly these. If the person who
   made the wish wasn't one of them, nobody noticed that it doesn't work for them. This is repaired (above).
5. **The app's own checks expect a date** on a page that wish 5 changes for everybody. So they refuse its right version.

## Where our guesses were wrong

- F05: we thought that the comparison sees it. It asks about the same steps with and without the fault.
- H03: we expected a question, and it is stopped.
- F02: we did not expect the app's checks to refuse wish 5.

## Limits

- "Without a fault" means the version that the AI built. Judges found something wrong in some of them ([RESULT.md](../first-test-2/RESULT.md)).
- For wishes 2, 4 and 5 the frozen check has the new label put in, as in [EXTRA.md](../first-test-2/EXTRA.md). With the old one it fails with and without a fault. The product
  can't change a label in a check yet (#144).
- F04 is built from what the check does, which is the worst case that the list describes.
- H02, H03 and H04 change a copy of release 2, because it has no such change itself. Its list has blocks already, so in H03 it becomes a table. In H05 the new name
  is that of setting a task and not of handing in, because that is the one that release 2 has.
- Wish 6 has no check, and the product refuses such a wish today. Its comparison starts with opening the first page.
- [owners-journeys.json](owners-journeys.json) is a copy from #167. It goes when that is merged.
- Each difference is proven to be there before the detectors look: one page of the version has a text that the right version hasn't, or the other way round. H01 and
  H05 change nothing.
- The run says nothing about virtax, about times, or about what a person answers when they are asked.

## A line more

Add it to [lines.json](lines.json): the wish, a change to the version or to the release in [edits/](edits) in the format of [contracts/change](../../contracts/change/README.md),
and a `proof` that it is there. Next come F06 to F20 and H06 to H20, in this order. F19 and F20 need somebody with records from before the update, and F29 a read that fails:
the stage has neither yet.
