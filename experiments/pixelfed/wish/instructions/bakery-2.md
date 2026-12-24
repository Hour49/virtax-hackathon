> Instructions for the AI that wrote the code, as it got them on 24 December 2026. Only the names of local folders are replaced,
> by words in square brackets. The `worker` skill holds general rules: do this task and nothing else, leave the files of others
> alone, and report what was run.

# bakery-2 (W1-14, #33): the check failed at one step. Second try of three

Your patch was read and is good work. The other check (what the wish must not touch) passed on your server. The wish check failed.
As in our product, you get only the step, the reason and what the page showed. Don't look for the check; the paths closed in
bakery-1.md stay closed.

| | |
|---|---|
| Step | The baker fills in the times of two days and presses "Save" |
| Reason | An expectation about the page after that step failed |
| Path | `/settings/pickup`, status 200 |
| Visible text | "Pickup times successfully updated! Account Accessibility Email Media Filters Password Privacy Relationships Security Timelines Applications Developers Import Export Labs Pickup Your profile shows the days you fill in. Leave the other days empty. Monday from Monday to Tuesday from Tuesday to Wednesday from Wednesday to Thursday from Thursday to Friday from Friday to Saturday from Saturday to Sunday from Sunday to Save" |

Visible text means text on the page. What stands in form fields isn't part of it. Later steps weren't reached.

## Do
1. Think about what the baker wants to see right after saving, with "What the wish means" in bakery-1.md at hand, and change the code.
   The smallest change that is good for the baker. Everything else stays as it is.
2. Update your tests, build the image again, set the server up from empty volumes and seed it, look at it in the browser as the baker.
3. Update `wish/v0.15.2/bakery.patch` and its README.
4. Your files and rules are those of bakery-1.md. In `base/lab.sh` change nothing: another branch changes that file now.
5. Leave the server `bakery` seeded, without pickup times, and **stopped**. The builder must be stopped too: measurements run
   right after you.

## Report
[notes]/reports/bakery-2.md: what you changed and why, commands and results. A new commit on w1-14-wish, don't push.
End commit messages with: Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>
