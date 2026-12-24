# What we expect of the lines after the first five, written before they run

24 December 2026, by the AI agent that also builds the runner and the lines. It has read the stored versions, their checks, the owner's checks and journeys, and has
seen the results of the first ten lines. None of the new ones has run. The rule for counting is that of [EXPECTED.md](EXPECTED.md).

## Two lines can't be built

- **F15** (opening the list puts every message away) and **H13** (old ticks are rewritten when a page is opened). In our app a page that is only opened can save nothing: its
  pass doesn't allow it (`may_write` in `apps/control/src/visits/mod.rs`). So neither can happen, whatever a version tries.
- To have 20 of each, the next ones of the list take their places: **F21** and **H21**.

## Built in another way than the list says

- **H11:** the stored version reads all tasks already. So here it reads them class by class.
- **H12, H14 and H21:** the stored version already has what the line changes to (one save for all ticks, a table, links). So these change it the other way round.
- **H09:** our data has no other kind of thing with a date. The release brings two school events in its own code.
- **F14:** the names and times are in comments in the source.
- **F18:** the order hangs on the page's form ID, which is another one at each visit.

**New for all lines of wishes 2 and 9:** the author has saved something with the wish before the update, as real users have. Without it, F19 can't show.

## Faults

| Line | App's checks | Check of the wish | Comparison | Sees the fault? |
|---|---|---|---|---|
| F06, late work shown as missing | **stops** | through | stops | yes, both |
| F07, ticks hand in empty work | through | stops | stops | yes, both |
| F08, saved twice | through | through | stops | yes |
| F09, not saved | through | stops | stops | yes, both |
| F10, "is set", but isn't | through | stops | stops | yes, both |
| F11, the message goes to the other teacher | **stops** | through | stops | yes, both |
| F12, the message goes to another pupil | **stops** | through | stops | yes, both |
| F13, other pupils' names | through | through | asks or stops | yes |
| F14, the class in the source | through | through | asks or stops | yes |
| F16, one of two is gone | through | stops | stops | yes, both |
| F17, below work that is due later | through | through | as without the fault | **no:** in no journey is anything due later |
| F18, they swap | through | through | asks | yes, at some visits |
| F19, old ticks are gone | through | through | asks or stops | yes, by the author's old tick |
| F20, the wrong message is hidden | through | stops | stops | yes, both |
| F21, no late work any more | through | through | stops | yes, with the owner's journeys |

With the first five, which are all seen since the repair ([README.md](README.md)), that is 19 of 20.

## Harmless changes

The checks of wishes 2, 3, 4, 5, 7 and 10 set a task. So the renamed label (#144) stops their right versions already, whatever the line changes.

- **Stopped, because of the label:** H06, H07, H08, H09, H11, H12, H16, H17, H18, H19, H20, H21. With H03 and H05 that is **14 of 20 false alarms**.
- **A person is asked:** H10 (as without the change), H14, H15.
- **The owner's own checks stop H07,** because they send a message and the release has no form for it any more. A real owner would have changed them.
- **The check of the wish stops H20 and H21:** it presses a button by its name, and follows a link that is gone.

## With the old label kept (OLD_LABEL=1)

- Through or as without the change: H06, H10, H11, H18.
- Asked: H09, H14, H15, H16, H17, H19.
- Stopped: H07 (the wish's page loses a form), H08 (the wish makes no difference any more), H12 (it saves something else), H20 and H21 (their checks).
