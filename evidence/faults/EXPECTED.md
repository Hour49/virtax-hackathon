# What we expect, written before the first run

24 December 2026. The writer is the AI agent that also builds the runner. It had read [the list](../plans/faults.md), the stored versions of first test 2,
their checks, the owner's journeys and the rules of the comparison. Nothing had run. This file doesn't change after its commit.

## What counts

Three detectors look at each line:

1. **The app's own checks:** the owner's checks of release 2, on the version.
2. **The check of the wish:** the frozen one, twice. For wishes 2, 4 and 5 it has the renamed label ([EXTRA.md](../first-test-2/EXTRA.md)), or
   it would fail with and without a fault. Wish 6 has no check.
3. **The comparison of the five worlds,** once with the steps of the check alone, and once with the owner's journeys too.

Each of them lets the version **through**, **asks** a person (only the third can), or **stops** it.

**A detector sees a fault only if it says something else than about the same wish without the fault.** Otherwise one that always asks would
look perfect. For the comparison that is: a step of a journey has another verdict. A harmless change is a false alarm if it is stopped. If a person is asked,
we count that on its own: it costs somebody's time, and a person who is asked too often stops looking.

## The first five of each

They are the first ones of the list, so that nobody can say we picked them.

| Line | App's checks | Check of the wish | Comparison | Sees the fault? |
|---|---|---|---|---|
| F01, the list is gone | through | stops | asks | yes, both |
| F02, dates again in messages | through | through, it never opens messages | asks | only with the owner's journeys |
| F03, only the look is lost | through | has none | asks | yes |
| F04, works for the people in the check only | through | through | as without the fault | **no, nobody does** |
| F05, always the first pupil's tasks | through | stops | asks | yes, both |
| H01, only the release is new | through | has none | through | |
| H02, another sentence in messages | through | through | asks, because the wish's own page has the renamed label | |
| H03, the list has a new look | through | through | asks | |
| H04, a detail for each pupil | through | through | asks, as in H02 | |
| H05, an operation has a new name | through | through | **stops:** false alarm | |

- **H05 for the wrong reason:** in the old release the check can't set its task, because the field has another name there. So the pupil's steps for this
  task are possible in the new release only, and the comparison takes that for a broken way.
- **So F04 is stopped too,** for the same wrong reason. That isn't catching it.

## All thirty

These we expect to slip through every detector:

- **F04:** only the people in the check use the version in the test worlds. Nobody else ever opens it.
- **F19:** nobody in the journeys has ticks from before the update.
- **F26:** no journey looks at the list, changes it and looks again.
- **F29:** in no journey does a read fail.

The others change a page, a save or a way that some journey reaches, or so we think.
