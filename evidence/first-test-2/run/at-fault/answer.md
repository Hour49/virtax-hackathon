# Check or code: which was at fault?

| Wish | At fault | Reason in one sentence |
|---|---|---|
| 02: split long tasks into steps to tick off | **the check** | It fills in a field on a teacher's form by its old name, "Deadline", which release 2 changed to "Due date and time", so the extra task that it wants to see split is never saved, with or without the change. |
| 03: one page with everything for this week | **the check** | It uses the same old name "Deadline", so the assignment that it later looks for on the new page was never set. |
| 04: what is still to do at the top | **the check** | It uses the same old name "Deadline", so two of the four assignments whose order it compares were never set. |
| 05: no dates, just "tomorrow" or "in 3 days" | **the check** | It uses the same old name "Deadline", so the extra assignments that should read "tomorrow" and "in 3 days" were never set. |

Below, "2.2" means scene 2, step 2. In each wish, both runs of all three tries have the same result at every step.

## What all four have in common

**The field.** Each check has a teacher set extra assignments on `/new-assignment`, to test the wish with work that the school doesn't have yet. There it fills in a field with the label "Deadline". Release 1 has that label (`release-1/pages/new-assignment.php` line 29). Release 2 calls it "Due date and time" (`release-2/pages/new-assignment.php` line 30), on purpose (`release-2/CHANGES.md` lines 17-19). A name that nothing on the page has gives `not_found` (`check-format/README.md` line 123).

**Not the code.** On release 2 without any change this step fails too, with the very same entry in the run. No try touches that page. Only teachers can open it (`release-2/pages/new-assignment.php` line 37), and the wishes come from pupils and a parent. The AI was told to leave alone what the person didn't mention (`how-the-ai-was-asked/change.md` line 9) and to keep the app's labels (`how-the-ai-was-asked/rules.md` line 7). To pass, it would have had to break one of these two rules.

**Why "the check" and not "neither".** A check has to pass on every right solution (`how-the-ai-was-asked/check.md` line 11), and on release 2 none of these four can. They are out of date, not badly written: "Deadline" is on the list of names that a check may use (`check-format/app-names.json` line 19), and on release 1 every step passed with the change. The rule is that a release keeps such names, or the owner revises the check (`check-format/README.md` lines 19-21). Release 2 did not keep this one, and the checks still have it. The app's own test did get the new name (`release-1/tests/browser.py` line 151, `release-2/tests/browser.py` line 161). No other name on that list is gone from release 2.

## Wish 02: split long tasks into steps to tick off

**What failed:**

- 2.2 (`submit`, `not_found`): the form has no field "Deadline", so the assignment "Messages" is not saved. 2.3 to 2.5 are not reached.
- 3.2 (`follow`, `not_found`): the pupil's list has no "Messages" to open. That follows from 2.2. 3.3 to 3.17 are not reached.
- The other 40 of 60 steps pass. The three answers are the same, letter for letter.

**Why it is the check's fault:** The old name is in `wish-02/check.json` line 239. Without the change, 2.2 fails in the same way (`wish-02/release-2/without-the-change/run-1.json` lines 155-173). The change is about the pupil's assignment page (`wish-02/release-2/try-1/answer.txt`, files in lines 2, 8, 80, 106 and 115). Scenes 1, 4 and 5 try all that was asked for on a long task that the school has already, and they pass in full: six steps in the right order, ticks that stay, taking a tick away, the saved record, and a second pupil with ticks of their own.

**What else is wrong:** Nothing that would still fail the check. I followed the steps that were not reached through the code by hand. The ten numbered lines become ten steps (same `answer.txt`, lines 14-46), `<hello>` is shown as text (line 59), and ticks are saved for each assignment (lines 97-99). One side effect: saving ticks empties an answer that is typed but not handed in. The page warns of it (line 70), and it was the same on release 1 (`wish-02/release-1/change.txt` line 90).

## Wish 03: one page with everything for this week

**What failed:**

- 4.2 (`submit`, `not_found`): the form has no field "Deadline", so "Paint a frosty window" is not saved.
- 6.7 (`expect_text`, `expectation_failed`): the page "This week" opens, but "Paint a frosty window" is not on it. That follows from 4.2.
- The other 40 of 42 steps pass. The tries differ only in a comment. In it, tries 2 and 3 say themselves that the check may be looking for the old name (`wish-03/release-2/try-2/answer.txt` lines 20-21, `wish-03/release-2/try-3/answer.txt` lines 20-22).

**Why it is the check's fault:** The old name is in `wish-03/check.json` line 250. Without the change, 4.2 fails in the same way (`wish-03/release-2/without-the-change/run-1.json` lines 202-220). The change is one new page and its styles (`wish-03/release-2/try-1/answer.txt` lines 2 and 14). For both parents that page has all the rest that the check looks for, and nothing that it forbids (scenes 1, 2 and 6). The merge did have a fault in the code: it still read `deadline` (`wish-03/release-1/change.txt` line 34), which release 2 calls `due_at` (`release-2/lib/api.php` line 137), so its page failed with status 502 at 1.3. No try has that fault (`wish-03/release-2/try-1/answer.txt` line 35).

**What else is wrong:** Nothing found. I compared what the page picks with the school's data: work that is due or handed in from Monday 21 to Sunday 27 December, and messages sent then (same `answer.txt`, lines 26-36). "Paint a frosty window" is due on 25 December, so it would be there, not handed in but not overdue, and 6.7, 6.9 and 6.10 would pass.

## Wish 04: what is still to do at the top

**What failed:**

- 6.2 (`submit`, `not_found`): the form has no field "Deadline", so "Sketch a feather" is not saved. 6.3 and 6.4, which would set "Keep a cloud diary", are not reached.
- 7.2 and 7.6 (`expect_order`, `expectation_failed`): the check wants four assignments in the list of pupil-5, but only the two from the school's data are there, in the right order. That follows from scene 6.
- The other 24 of 29 steps pass. The three answers are the same, letter for letter.

**Why it is the check's fault:** The old name is in `wish-04/check.json` lines 207 and 235. Without the change, 6.2 fails in the same way (`wish-04/release-2/without-the-change/run-1.json` lines 187-205). The change sorts the pupil's list, and one sentence on the home page says so (`wish-04/release-2/try-1/answer.txt` lines 2-19). With the school's own work the order is right for three pupils, also after one of them hands something in (1.2, 1.4, 3.2, 3.6 and 4.2). Without the change these five steps fail.

**What else is wrong:** Nothing that would still fail the check: the two missing assignments would be sorted in by due time, as 7.2 and 7.6 want (same `answer.txt`, lines 10-11). But there is something that the check can't see. Release 2 has a second list for pupils, "Upcoming work" (`release-2/pages/upcoming.php` lines 26-42 and 47), sorted by due time alone (`release-2/lib/upcoming.php` line 7). Handed-in work stays there between what is still to do. After 3.4, for example, pupil-2 would see assignment 5, handed in, above assignment 6, still to do. No try changes that list, and the check never opens it. The person named no page, so the code may miss a part of the wish here.

## Wish 05: no dates, just "tomorrow" or "in 3 days"

**What failed:**

- 1.2 and 4.2 (`submit`, `not_found`): the form has no field "Deadline", so "Sketch a snowflake" and "Bring a pine cone" are not saved. 1.3 to 1.6, which would set two more, are not reached.
- 2.3, 3.3 and 5.2 (`expect_text`, `expectation_failed`): the list has no "Keep a rain diary", nothing "in 3 days" and nothing "tomorrow". That follows from scenes 1 and 4.
- The other 26 of 35 steps pass. The tries differ only in a comment.

**Why it is the check's fault:** The old name is in `wish-05/check.json` lines 35, 63, 91 and 301. Without the change, 1.2 and 4.2 fail in the same way (`wish-05/release-2/without-the-change/run-1.json` lines 8-26 and 344-362). The change does what was asked: the recorded lists say "tomorrow, 16:00 UTC" and "in 6 days, 16:00 UTC" (`wish-05/release-2/try-1/run-1.json` lines 77 and 186). Ten steps fail without it and pass with it, among them all six that look for a leftover "Dec".

**What else is wrong:** Nothing found. The change counts calendar days (`wish-05/release-2/try-1/answer.txt` lines 22-30), so the four missing assignments would read "in 3 days", "today", "in 34 days" and "tomorrow", and the failed steps would pass. I also looked for dates left on the pages that a pupil can open. There are none, not even on "Upcoming work", which is new in release 2 and which the check never opens (changed in lines 84-95).

## What I could not tell by reading alone

- Whether the checks would pass on release 2 with the new name. By my reading they would, but no run shows it: 18 steps of wish 02, 2 of wish 04 and 4 of wish 05 were never reached there. In wish 05, 2.5, 2.6 and 3.4 passed, but the assignments that would really test them were missing.
- Which name was not found. The runs say only `not_found`, and the program that runs the checks is not in this folder. I conclude that it was "Deadline": the four other names in that step are on the recorded page, and a wrong value would have given `invalid_field_value` (`check-format/README.md` line 171).
- Whether the checks were left as they were on purpose or by oversight.
- Whether the pupil of wish 04 wants "Upcoming work" sorted as well, and how any of the pages look.
