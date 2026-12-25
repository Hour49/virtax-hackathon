# What we expect of H03, H05 and F05 when each side looks for the label of its own release, written before the run

25 December 2026, by the AI agent that wrote the change. The files before this one stay as they were, and so does the rule for counting in [EXPECTED.md](EXPECTED.md).

**What is new:** an update puts the new text of a label into the check of a new version, and the comparison plays the old text in the old worlds and the new text in the
new ones ([spec 05](../../docs/specs/05-update-tester.md), "A label that the release calls something else"). Until now both sides had the new one, put in by hand. Nothing has run with it here.
Release 2 has no list of labels yet, so the test program makes up its one entry in memory. Nobody has signed it.

- **H03 and H05 are not stopped any more.** The comparison asks a person about both, with the check alone and with the owner's journeys. The same goes for the right versions of their wishes, 4 and 2.
- **Only the steps that were stopped change:** in wish 2 the pages of the task "Messages" (steps 12, 13, 15, 16 and 18 of the check, step 4 of its pages for the author), in wish 4 the list of tasks
  after two new ones (step 19 of the check, steps 2 and 5 of the days of pupils 5 and 6). These tasks were set in the new app alone, because the old one has no field called "Due date and time".
  Now they are there on both sides. Every other step says what it said before.
- **F05 stays exactly as it is:** its own check stops it, and the comparison asks about the same steps with and without the fault. No step of wish 8 fills in this field. A person is asked there because the
  label's new text is on the page, right beside what the wish changes. With the old label kept, that text did not change, and only so did the comparison see F05.
- **The checks of the app and of the wishes** say what they said before.
- **Least sure:** the new tasks in wish 2, because the wish changes the page that shows them.

If H03 or H05 is still stopped, the change doesn't do what it is for.

**Added on 25 December, also before the run:** since these guesses were written, #374 has changed the owner's checks. So "before" is now the
[run with the new checks](results/2026-12-25-002547.json) and no longer [the one of 24 December](results/2026-12-24-203835.json). In the comparison, both say the
same in all 50 lines, so no guess has changed.
