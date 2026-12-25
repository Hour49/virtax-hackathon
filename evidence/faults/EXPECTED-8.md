# What we expect of all forty lines when each side looks for the label of its own release, written before the run

25 December 2026, by the AI agent that wrote the change. It was made more exact on the same day, after the other side had read it (#144), and still before the run. The files before
this one stay as they were, and so does the rule for counting in [EXPECTED.md](EXPECTED.md). Three of the forty have run like this already ([EXPECTED-7.md](EXPECTED-7.md)).

**"Before"** is the [run with the owner's new checks](results/2026-12-25-002547.json), in which both sides had the new label, put in by hand. #336 goes in before our run.
**The numbers under "We expect" stay, whatever #336 changes.** If a line answers otherwise in the run of #336, both of its answers stand beside our result, so that everybody can see
which change comes from what.

**If a release has no entry for a label, nothing changes.** Both sides look for the same text then, as before. Our run can't show that: release 2 has no entry, so the run always makes
one up in memory, and nobody has signed it.

**With the entry:**

| | Before | We expect |
|---|---|---|
| Harmless changes that the comparison stops, of 20 | 11 | **8:** H07, H10, H11, H12, H17, H18, H20 and H21 |
| Harmless changes that it asks a person about, of 20 | 8 | **11:** also H03, H05 and H16 |
| Faults that at least one test notices, of 20 | 19, all but F17 | the same |
| Faulty versions that at least one test stops, of 20 | 19, and a person is asked about F03 | **18:** a person is asked about F17, too |
| Right versions that are stopped, of 10 | 5, of wishes 2, 4, 5, 7 and 10 | 3, of wishes 5, 7 and 10 |

**The fourth row is a price.** Today F17, a wrong order of two tasks with the same deadline, is stopped only by accident: the label stops the right version of its wish at the same steps.
After this a person is asked about both. The two say the same at every step, down to the place on the page, with the new label on both sides and with the
[old one](results/2026-12-24-162410.json). So the question doesn't show the owner the fault, and F17 is still the one that nobody notices.

- **Asked about and no longer stopped:** H03, H05, H16, F16, F17 and the right versions of wishes 2 and 4. In the comparison with the check alone, also F06, F21 and the right
  versions of wishes 7 and 10.
- **H08 is asked about at 23 steps and not at 18.** The five more are the list of tasks after the check has set two new ones, where the label stops the right version of its wish today.
  In H08 the release does the wish by itself, so the wish can only change the pages of the old app. It changes these five only if the old app has the new tasks, and with the entry it has them.
- **Every other line says the same at every step,** and so do the checks of the app and of the wishes in all lines. Only these are still stopped and at fewer steps, with the owner's
  journeys:

| Wish | Line | Steps stopped before | We expect |
|---|---|---|---|
| 2 | F04 | 6 | 2 |
| 2 | F07 | 31 | 26 |
| 2 | F19, and also H12 | 11 | 7 |
| 2 | F21 | 23 | 17 |
| 4 | F18, and also H17 | 6 | 1 |
| 7 | F06, and also the right version | 29 | 4, and none to 13 of the open ones |
| 7 | H21 | 33 | 8, and none to 13 of the open ones |
| 10 | F08, F10, and also H20 | 29 | 8, and none to 9 of the open ones |
| 10 | the right version | 26 | 2, and none to 9 of the open ones |

**F04: 2 steps and not 1.** They are the first and the fourth page of the check, opened by the pupil who made the wish (`check-pages` 1 and 4). At both, the faulty version does not ask for
this pupil's ticks. Today only the first one is stopped for that. The fourth one is a task that the check itself sets, and the old app doesn't have it, because the check looks for the new
label there. With the entry the old app has it, as in the run with the old label, and there both are stopped. The journeys can't change this, because they come after these pages.

**The open steps, 13 in wish 7 and 9 in wish 10.** In the owner's journeys each teacher sets the same task twice, at step 8 with "Deadline" and at step 10 with "Due date and time". So in our
run the old app gets it at step 8 and the new one at step 10, as before. In the run with the old label both steps say "Deadline", so there every app has the task twice. And before, the old
app did not have the tasks of the check. So from step 8 of the first teacher on, no stored run has old worlds like those of our run. These steps were stopped before and are not stopped
with the old label, and each of them can go either way:

- in wishes 7 and 10: steps 8 and 10 of teacher 1, and steps 1, 2, 4, 5, 6, 8 and 10 of teacher 2,
- in wish 7 also steps 1, 2, 4 and 6 of parent 1.

Nothing in the first table depends on them.

## Where this comes from

With the entry, only the three old worlds get another check. The new ones do what they did before, and the old ones, up to the open steps, what they did in the
[run with the old label](results/2026-12-24-162410.json). So for each step of the comparison, the first of these that fits:

1. It is stopped in the run with the old label, too. Then it is still stopped, because the label is not the reason.
2. A person is asked about it in one of the two runs. Then a person is asked.
3. It was stopped before. If that was for the list of tasks (`Content` at `/assignments`), a person is asked. The wish adds, moves or takes away tasks there, and each task shows the label.
   Otherwise the comparison finds nothing there any more.
4. It found nothing there before, and finds nothing now.

This gives the right answer at all 614 steps of the six lines that have [run like this](results/2026-12-25-032227.json): H03, H05, F05 and the right versions of their wishes. But they don't
try all of it:

- **Nothing has tried 1 yet.** None of their steps is stopped with the old label.
- **Of 3 they only try the list of tasks, in wish 4.** So we asked the real comparison about all 61 steps that 3 decides, in wishes 4, 7 and 10, without the open ones. It says the same as 3 at
  each of them. The apps themselves made the pages for that, with the tasks that the check sets. It was a throwaway test, which is not in the repo, and it saw only the pages, not what was
  read or saved.
- **It holds only for the six wishes whose check fills in this field:** 2, 3, 4, 5, 7 and 10. The lines of the others stay as they were at every step. F13 and F14, of wish 8, show why that
  has to be said: the run with the old label is older than the rule about names (#286), which stops these two today. There a person was only asked about them, so with this rule for all
  lines, 16 faulty versions would be stopped and not 18.
- **Nothing of this kind has run yet for wishes 3, 5, 7 and 10.** The six lines are of wishes 2, 4 and 8.

If a number comes out otherwise, the result says so, and this file stays as it is.
