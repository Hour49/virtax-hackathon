> Instructions for the AI that wrote the code, as it got them on 24 December 2026. Only the names of local folders are replaced,
> by words in square brackets. The `worker` skill holds general rules: do this task and nothing else, leave the files of others
> alone, and report what was run.

# bakery-1 (W1-14, issue #33): build the bakery wish on Pixelfed v0.15.2

Use the `worker` skill first; its rules apply.

## Mission
First test 3: can a user's wish on a real app survive a real update? You are the AI that builds the wish. A user of
Pixelfed v0.15.2 says: **"Turn my profile into a shop window for my bakery, with pickup times."** You build it on
v0.15.2 only. The update comes in a later task; don't prepare for it and don't look at the newer release, because what we
measure is how a normal change survives.

A check in a real browser exists already, written by someone else before your code. **You must not see it.** It would be
easy to write code that fits a check, and that proves nothing. I run it when you are done and tell you only which step
failed and what the page showed.

**Closed to you:** [folder of the check], the commit bfde490 and any `experiments/pixelfed/wish` on another
branch, [notes]/reports/pixelfed-1.md and the other files in [notes]/ except this one,
[lab]/pixelfed, [lab]/pixelfed-v0.16.0-beta1, and Pixelfed's repository online after v0.15.2. If you see
one of them anyway, stop and say so in your report. That is not a failure.

## What the wish means
1. On their own profile, the baker finds a button or link to edit the pickup times.
2. Every day of the week has two fields. The baker fills in the days they want, leaves the others empty and saves. The
   times are still there after a reload.
3. Anyone who opens the baker's profile, logged in or not, sees the photos in a grid and, without a click, a panel with
   each chosen day and its times. A day without times is not shown as open.
4. When the baker changes the times, visitors see the new ones. Visitors can't change them, also not by talking to the
   server directly.
5. There are no orders, payments or messages to customers.
6. For everyone else nothing changes: no other profile says anything about pickup, not even to its own owner, and the home
   feed works as before. The baker keeps their photos, name, text and followers.

**Names to use on the page, exactly:** heading "Pickup"; button or link "Edit pickup times"; field labels "Monday from",
"Monday to" and so on to "Sunday to"; button "Save".

## Read first
- CLAUDE.md in your worktree, and experiments/pixelfed/base/README.md with lab.sh, compose.yml and seed.php
- [lab]/pixelfed-v0.15.2 (`b19607f`): Pixelfed's source. Read only: make your own copy or worktree of it in
  [lab]/bakery/ and change that.
- Known: the signed-in profile is resources/assets/components/partials/profile/ProfileSidebar.vue, the public one
  resources/assets/js/components/Profile.vue. v0.15.2 ships built browser files in public/, made with Laravel Mix and
  Vue 2; its Dockerfile runs no npm build. The `other` JSON of UserSetting can hold the times, so the wish needs no
  database change.

## Your files
- Worktree [folder of the first wish], branch w1-14-wish: `experiments/pixelfed/wish/v0.15.2/`,
  `experiments/pixelfed/wish/build.sh`, and small additions to `experiments/pixelfed/base/lab.sh` and its README
- [lab]/bakery/
Never commit Pixelfed's source or built browser files, only our change as a patch. Nothing personal in committed files.

## Do
1. Build the wish the way a careful Pixelfed developer would: the smallest change in the places where this belongs, in the
   style of the code around it. How do you tell that this person is the baker? Decide, and say why. The person must not
   have to ask an admin.
2. `wish/v0.15.2/bakery.patch`: our change to the source, against the tag, without built files. It is under AGPL like
   Pixelfed; say so in a line at the top of the folder's README.
3. `wish/build.sh v0.15.2`: applies the patch to a clean copy of the tag, builds the browser files in a Node container (at
   most 4 GB of memory and half the processors), and makes the image `pixelfed-lab:v0.15.2-bakery` from
   `pixelfed-lab:v0.15.2` plus the changed files. Anyone must be able to repeat it.
4. `lab.sh`: a server `bakery` on http://127.0.0.1:8093 with that image and volumes of its own. `setup` and `seed` as for
   `old`. Leave the servers old, new and updated as they are.
5. Your own tests of what can go wrong: PHP tests in Pixelfed's style where it has them, or a short script. At least: a
   visitor and someone without an account can't change the times through the server; bad times are refused (not a time,
   "to" before "from", only one of the two, markup); the baker's other settings survive a save.
6. Look at it in a browser: as the baker, as a visitor with an account, without an account, and on a phone's width. Save
   the screenshots in [lab]/screenshots/bakery/ and look at them.

This computer runs other work: one heavy job at a time, and no server that you don't need. Stop your containers at the end.

## Verify
From empty volumes: `build.sh`, `lab.sh setup bakery`, `lab.sh seed bakery`, your tests, the browser. Show the output.

## Report
[notes]/reports/bakery-1.md: what you changed and where (file:line), size of the patch, decisions,
commands and results, what is not covered, and how long the build takes. Commit on w1-14-wish, don't push.
End commit messages with: Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>
