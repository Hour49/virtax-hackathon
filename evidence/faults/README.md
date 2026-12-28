# Planted faults: what does each test notice?

We break rebuilt wishes on purpose, one small thing at a time, and look at which of our tests notice it. Next to them stand changes that do no harm:
a test that stops everything would catch every fault, too. The [list](../plans/faults.md) is from before anybody tuned the comparison.

```bash
evidence/faults/run.sh                  # needs Docker, uv and jq. About three minutes after the build. With names, only these lines
OLD_LABEL=1 evidence/faults/run.sh      # the same with a release 2 that has not renamed the label "Deadline"
ASK_ABOUT_NAMES=1 evidence/faults/run.sh  # the same without the rule about names. Only this test program knows the variable, never the app
KEEP=evidence/past-us/recorded.json evidence/faults/run.sh H10    # also records two steps for the page "Try to get a mistake past us"
python3 evidence/faults/show.py FILE    # a result file as the table below. With --steps F02: step by step
python3 evidence/faults/test_show.py    # the counting itself
```

**No virtax, no AI, no key.** Real: both releases of the class app in containers, the data endpoint with its rules, the check runner, the recorder, the
comparison, and the checks and journeys of the owner. Fakes: virtax and the database, and a stand-in for the doorman. Until 28 December 2026 that one let the pages of the app through one
after the other, so in the results here no two pages of one wish ran together. The versions are the ones that the AI built in
[first test 2](../first-test-2/RESULT.md).

## The newest run: all forty lines, 25 December 2026

**19 of 20 faults are noticed by at least one test. The comparison stops 7 of 20 harmless changes by mistake, and asks a person about 12 more.** Only H01 goes through without a person.
One run ([result](results/2026-12-25-084023.json), commit e281e17f), with the entry for the renamed label that the owner of release 2 has signed (#144), and with the change for H11 (#260). The README of the project
has the numbers of this run. The film shows those of 24 December, with their day: 11 and 8.

| Test | Sees, of 20 faults | Stops, of 20 harmless changes | Asks a person about, of these 20 |
|---|---|---|---|
| The app's own checks | 3 | 2 | |
| The check of the wish | 8 | 3 | |
| The comparison, with the steps of the check alone | 12 | 5 | 14 |
| The comparison, with the owner's journeys too | 17 | 7 | 12 |

- **The price:** our tests stop 18 of the 20 faulty versions and no longer 19. F17 was stopped only by accident, because of the renamed label. Now a person is asked about it, at the same steps as about
  the right version of its wish. And a version that forgets one piece of a list, such as the tasks of the second class, was stopped for its reads before. On a page that the wish changes, only a person is
  asked now, and they have to notice it. None of the twenty faults forgets a piece, so no number here shows how often somebody would.
- **Four of the eleven false alarms below are gone:** H03, H05 and H16, which came only from the label, and H11, which has a rule of its own now. We had seen all four before we made these changes, as with
  F13 and F14. So this run is no proof for changes that we have not seen.
- **What is left,** by the causes in the table further down: the page that is new in the release (H07 and H18), and the change itself (H10, H12, H17, H20 and H21).
- The right versions of three wishes are stopped as soon as release 2 comes, without any change of ours: 5, 7 and 10. Before, it was five, with 2 and 4.
- **Our guesses** ([EXPECTED-9.md](EXPECTED-9.md)) were committed before the run, and all of them were right, down to the single steps. Against the run with the made-up entry (073226, in the next part), 11 steps have
  another answer, the ones that we had named: 3 of H11, and step 10 of both teachers in the four versions of wish 10. A person is asked at all of them now. No other step of the two comparisons has moved.

## H03, H05 and F05, each side with the label of its own release, 25 December 2026

**The comparison no longer stops H03 and H05. It asks a person about both.** One run of these three lines and of the right versions of their wishes
([result](results/2026-12-25-032227.json), commit e8ca3546).

**The list of labels had one entry, made up in memory for this run:** "Deadline" is now "Due date and time". Release 2 had no list then.
The owner had said yes to this entry on 24 December, but it came into the release only after these runs. With the signed one, these three lines and the right versions of their wishes say the same in
every step ([result](results/2026-12-25-082201.json), commit 39a6d459, one run).

| | Before ([result](results/2026-12-25-002547.json)): the new label on both sides, put in by hand | Now: each side has its own |
|---|---|---|
| H03, and the right version of wish 4 | Stopped at 1 of 24 steps with the check alone and at 5 of 82 with the owner's journeys, and asked about at 7 and at 18 | A person is asked, at 8 of 24 and at 23 of 82 |
| H05, and the right version of wish 2 | Stopped at 6 of 34 steps and at 6 of 82, and asked about at 28 and at 76 | A person is asked, at all 34 and all 82 |
| F05 | Its own check stops it. The comparison asks about the same steps with and without the fault | The same in every step |

- **Why they were stopped:** the checks of wishes 2 and 4 set tasks. With the new label on both sides, only the new app could do that. So the tasks were missing on the old side, and the version was blamed.
- **Only the steps that were stopped have changed,** and a person is asked about them now. Every other step says what it said before, and so do the checks of the app and of the wishes.
- **A person still has a lot to look at in H05:** at 59 of the 82 steps the difference is one line of the style file, which is on every page (point 2 under "Why, in the first run").
- **Our guesses** ([EXPECTED-7.md](EXPECTED-7.md)) were committed before the run. All of them were right, down to the single steps.
- **The result says "with changes that are not committed".** That is only the folder `contracts/__pycache__/`, which Python writes while the run prepares its versions. Every file of the commit was the same before and after the run.
- **All forty lines like this, on the same day, with the same entry made up in memory** ([result](results/2026-12-25-073226.json), commit 8bfc198c, which has #336 too). The comparison stops 8 of 20
  harmless changes and asks a person about 11. At least one test still notices 19 of 20 faults, all but F17. **The price:** our tests stop 18 of the 20 faulty versions and no longer 19. F17 was stopped only
  by accident, because of this label. Now a person is asked about it, at the same steps as about the right version of its wish.
  [EXPECTED-8.md](EXPECTED-8.md) was committed before the run, and all of it came out, with the answer at each of the 3,757 steps that it decides. Of the 75 steps that it left open, 16 are stopped, all for
  their reads: steps 8 and 10 of both teachers, in the four lines of wish 10.
- **The runs of all forty lines further down are without an entry.** Three of their false alarms (H03, H05 and H16) come only from this label.

## The same forty with the rule about names, 24 December 2026

**19 of 20 faults are noticed by at least one test, and the comparison still stops 11 of 20 harmless changes by mistake.** One run
([result](results/2026-12-24-190301.json), commit 8427835e).

- **What is new:** a version that names a person whom neither the old version nor the new app names at the same step is stopped ("Names of people" in
  [spec 05](../../docs/specs/05-update-tester.md)). F13 and F14, the names of other pupils on a page and in its source, were asked about like the right version. Now they are stopped.
- **The two were known before the rule was made, and it was made for them.** So this run shows that the rule does what it should and costs nothing here. It is no proof
  that we notice 19 of 20 faults that we don't know. Only lines 41 to 60 can test that.
- **Nothing else changed its answer.** No fault is lost, the same 11 harmless changes are stopped, the same 8 are asked about, and so are the right versions of the ten wishes. In F07 one step
  has another reason, and it was stopped before too.
- **F17 is still missed,** a wrong order of two tasks with the same deadline.
- Our guesses were committed before the rule was built ([EXPECTED-6.md](EXPECTED-6.md)). All of them were right.
- **Once more, with the names from the copy of the data** instead of our own list ([result](results/2026-12-24-203835.json), commit 236b0574): every line says exactly the same. That was
  the guess before the run. The people are the same ten here, so it shows only that nothing broke, and not how the rule does in another school.
- **Once more on 25 December, with the owner's checks of #374** ([result](results/2026-12-25-002547.json), commit 71e54468). They read old rows on the pages of single tasks and type only in
  the invented school. The table is the same in every line. F06 is noticed by `work.json` now and no longer by `pages.json`, which doesn't open that page any more.
- **A change that we dropped, 25 December.** If a version looks different after an update, the owner sees its old and its new pages side by side, four pairs at most. We wanted to show each
  difference once, in eight pairs at most ([#334](https://github.com/Hour49/virtax-hackathon/pull/334)). Before it ran we wrote down [three conditions](https://github.com/Hour49/virtax-hackathon/blob/12897f606fdf584c5feb4f3ae7284a776585bc3d/evidence/faults/EXPECTED-PAIRS.md),
  and that we drop the change if one of them does not hold. In one run of the forty lines ([result](results/2026-12-25-055325.json)) two did not, by a [script](https://github.com/Hour49/virtax-hackathon/blob/12897f606fdf584c5feb4f3ae7284a776585bc3d/evidence/faults/pairs.py) that counts them:
  - *Every place that differs is on a pair:* **no.** In H08, where the release now does by itself what the wish asked for, the eight pairs were used up, and the start page was on none.
  - *The 8 harmless changes that a person is asked about need at most 20 pairs together:* **no, they needed 27.**
  - *A page that shows the names of other pupils (F13) is not grouped with the right one:* yes. For this one the run was made without the rule about names (`ASK_ABOUT_NAMES=1`), because
    that rule stops F13 before anybody is asked.

  So the change is not in the app, and we did not tune it until it passed. A [second run](results/2026-12-25-055548.json) with the rule about names gave the same answers as the run of #374
  above. Both ran on the code of #334 (commit 12897f60), and no published number comes from them.
- **The same code without the rule about names,** `ASK_ABOUT_NAMES=1`, as something to compare with ([result](results/2026-12-25-061216.json), commit 699c7350, without the change above): only F13 and F14
  have another answer than with the rule. A person is asked about them, and nothing stops them. In F07 one step has another reason, and it is stopped both times.
- **Once more on 25 December, with the comparison of [#336](https://github.com/Hour49/virtax-hackathon/pull/336),** which tells the rows and columns of a changed table apart better (commit 7107eb81):
  with the rule about names ([result](results/2026-12-25-065029.json)) and without it ([result](results/2026-12-25-065517.json)). Every line says exactly the same as in the run of #374 and in
  the one just above. None of the forty has a mark at another row or column, so these two runs show only that nothing broke.
- **Once more on 25 December, with the change for H11** ([#260](https://github.com/Hour49/virtax-hackathon/issues/260), [result](results/2026-12-25-074610.json), commit 9e59ff80). If a version
  reads a list in smaller pieces, such as the tasks of each class and not all at once, a person is asked now, and that alone doesn't stop it any more. **In one run the comparison stops 10 of 20
  harmless changes by mistake, and asks a person about 9 more.**
  - *The price:* a version that forgets one of the pieces, such as the tasks of the second class, was stopped for its reads before. On a page that the wish changes, only a person is asked now,
    and they have to notice it. None of the twenty faults forgets a piece, so this run can't show how often somebody would.
  - *H11 is the only line that changes sides.* We knew it, and the rule was made for it. So this is no proof for changes that we have not seen.
  - *19 steps have another answer,* the same ones that we had named before the run ([EXPECTED-9.md](EXPECTED-9.md)): 3 of H11, and 16 of the four versions of wish 10. There the right version has
    no finding at two steps any more, and at the other 14 the reason is the page and no longer the reads.
  - *It ran without an entry for the new label* (#144). Release 2 got its entry right after this run. The newest run, at the top, has it.

The part below is the run before, without the rule.

## Forty of sixty, 24 December 2026

**17 of 20 faults are noticed by at least one test. The comparison stops 11 of 20 harmless changes by mistake, and asks a person about 8 more.** Only H01 goes through
without a person. "Noticed" means that a test says something else than about the same wish without the fault. That can also be a question to a person: no test stops F03. One run of all forty lines
([result](results/2026-12-24-162200.json), commit 24201b4), after the two repairs of the comparison (#214, #230). A second run after merging `next` gave the same answer in every line
([again](results/2026-12-24-163244.json); only this text and KNOWN.md were not committed then). `python3 evidence/faults/show.py FILE` prints every line of it.

They are the lines F01 to F21 and H01 to H21 of the list, without the two that our app makes impossible: a page that is only opened can't save anything, so F15 and H13 can't
happen. Our guesses for the thirty new ones ([EXPECTED-3.md](EXPECTED-3.md)) were committed before any of them ran.

| Test | Sees, of 20 faults | Stops, of 20 harmless changes | Asks a person about, of these 20 |
|---|---|---|---|
| The app's own checks | 3 | 2 | |
| The check of the wish | 8 | 3 | |
| The comparison, with the steps of the check alone | 10 | 9 | 10 |
| The comparison, with the owner's journeys too | 14 | 11 | 8 |

**The three that nobody notices**

- **F13, the names of other pupils on a page, and F14, the same out of sight in its source.** Wish 8 changes how this page looks, so a person is asked about it with and without the
  fault. For F13 they could see it, if they look closely. For F14 they can't: on the screen everything is right.
- **F17, a wrong order of two tasks with the same deadline.** In none of our journeys is anything due later, so the order looks right.

**Where the eleven false alarms come from**

| Cause | Lines | Where it shows |
|---|---|---|
| Only the renamed label (point 1 under "Why") | H03, H05, H16 | With the old label kept, nothing stops them |
| Only the page "Upcoming work", which is new in the release (point 3 under "Why") | H07, H18 | The same six steps as without the change, all on that page, with both labels |
| The change itself: the same data, read in smaller pieces, pupil by pupil or class by class | H10, H11 | The reads of 2 and of 3 steps. The comparison takes them for other data |
| The change itself: ticks are saved one by one and not in one go | H12 | The saves of 5 steps. The check of the wish fails too, because it looks for the old form |
| The change itself: another order of the work that is handed in | H17 | One step, `check 11`, which is the same without the change |
| The change itself: a button with another text, a menu in place of links | H20, H21 | The check of the wish doesn't find its button or its link any more, and fails too |

**So six of the eleven would stay if the label and the new page were both repaired.** For four of these six (H12, H17, H20, H21) the right version is stopped today as well, for the label or the page.

The right versions of five wishes are stopped as soon as release 2 comes, without any change of ours: 2 and 4 only by the label, 5 only by the new page, 7 and 10 by both.

**With the old label kept** ([result](results/2026-12-24-162410.json)) the comparison stops 8 and asks about 9, and at least one test notices 19 of 20 faults, all but F17. So this one label hides F13 and F14 from
us and makes three of the false alarms. **The price:** our tests stop 16 of the 20 faulty versions there, and 17 with the new label. A person is asked about F03, F13, F14 and F17.
This run explains the first one and doesn't replace it. When it ran, the product couldn't change a label in a check (#144).

**Where our guesses for the thirty were wrong**

- **Faults:** we expected 19 of 20 to be noticed, all but F17. F13 and F14 are missed as well.
- **The comparison was to see F06 and F16.** It says the same as without them. The app's checks see F06, and the check of the wish sees F16.
- **F18 and F19:** we expected a question about F18, and it is stopped. The check of the wish was to let F19 through, and it stops it.
- **False alarms:** we expected 14. H06, H08, H09 and H19 are only asked about, and H10 is stopped, which we did not expect. We thought that the label stops the right version of
  wish 3, and it doesn't: that is why H06, H09 and H19 are only asked about, and H11 is stopped for its reads and not for the label.
- **The check of the wish stops H12,** which we did not expect.
- **With the old label** we expected H10 and H11 to change nothing and H17 to be asked about, and all three are stopped. We expected H08 to be stopped, and a person is asked.
  H06 was to be as without the change, and a person is asked at two steps more.

H12, H14 and H21 are built the other way round from the list, because the stored versions already have what the list changes to (see EXPECTED-3.md).

Before the forty, the first ten ran twice more, without #230 ([result](results/2026-12-24-152137.json)) and with it ([result](results/2026-12-24-152335.json)). Our guesses for these two are in
[EXPECTED-4.md](EXPECTED-4.md).

The versions are those that the AI built, and twenty of each kind are still few. The list says which kinds of fault are caught, and not how often they happen.

## The first ten, 24 December 2026

This part and the next two are from before, in the order in which it happened.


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
- The checks of six wishes (2, 3, 4, 5, 7 and 10) fill in the renamed field. In most runs, also in some of 25 December, they had one label on both sides: the new one, put in by hand as in
  [EXTRA.md](../first-test-2/EXTRA.md), or with `OLD_LABEL=1` the old one. Only the runs at e8ca3546, 8bfc198c, 39a6d459 and e281e17f have the code of #144.
  There each side looks for the label of its own release, as in an update. **The new one is from the entry
  in the `release.json` of release 2, if its owner has signed it. Else [versions.py](versions.py) makes one up in memory,** as in the runs at e8ca3546 and 8bfc198c, from before release 2 had one.
  The run says which of the two it has, and so does `new_labels` in its result.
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
and a `proof` that it is there. Next come F22 to F30 and H22 to H30, in this order. F29 needs a read that fails, which the stage doesn't have yet. Whoever made wish 2 or 9 has saved something with
it before the update (F19 needs that).
