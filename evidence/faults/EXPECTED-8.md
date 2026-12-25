# What we expect of all forty lines when each side looks for the label of its own release, written before the run

25 December 2026, by the AI agent that wrote the change. The files before this one stay as they were, and so does the rule for counting in [EXPECTED.md](EXPECTED.md).
Three of the forty have run like this already ([EXPECTED-7.md](EXPECTED-7.md)). "Before" is the [run with the owner's new checks](results/2026-12-25-002547.json), in which both
sides had the new label, put in by hand. #336 goes in before this. If a line changes in its run, that run is the "before" for this line.

**If a release has no entry for a label, nothing changes.** Both sides look for the same text then, as before. Our run can't show that: release 2 has no entry, so the run always makes
one up in memory, and nobody has signed it.

**With the entry:**

| | Before | We expect |
|---|---|---|
| Harmless changes that the comparison stops, of 20 | 11 | **8:** H07, H10, H11, H12, H17, H18, H20 and H21 |
| Harmless changes that it asks a person about, of 20 | 8 | **11:** also H03, H05 and H16 |
| Faults that at least one test notices, of 20 | 19, all but F17 | the same |
| Faulty versions that at least one test stops, of 20 | 19, and a person is asked about F03 | **18:** about F17 a person is only asked, too |
| Right versions that are stopped, of 10 | 5, of wishes 2, 4, 5, 7 and 10 | 3, of wishes 5, 7 and 10 |

- **Asked about and no longer stopped:** H03, H05, H16, F16, F17 and the right versions of wishes 2 and 4. In the comparison with the check alone, also F06, F21 and the right
  versions of wishes 7 and 10.
- **Still stopped, at fewer steps:** F04, F06, F07, F08, F10, F18, F19, F21, H12, H17, H20 and H21, and with the owner's journeys the right versions of wishes 7 and 10.
- **H08** is asked about at 23 steps and not at 18.
- **Every other line says the same at every step,** and so do the checks of the app and of the wishes in all lines.

**Where this comes from:** with the entry, only the three old worlds look for another text. So at each step the new worlds should do what they did before, and the old worlds what they
did in the [run with the old label](results/2026-12-24-162410.json). For the six lines that have [run like this](results/2026-12-25-032227.json), the three with a change and the right
versions of their wishes, this gives the right answer at all 614 steps.

**Least sure:** some steps in wishes 7 and 10. The owner's journeys set two tasks as well, with the new label on both sides, so only the new app has these two. After them, up to 12
steps of a line can be stopped or not. Nothing in the table depends on it.

If a number in the table comes out otherwise, the result says so, and this file stays as it is.
