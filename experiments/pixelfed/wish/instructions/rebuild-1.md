> Instructions for the AI that wrote the code, as it got them on 24 December 2026. Only the names of local folders are replaced,
> by words in square brackets. The `worker` skill holds general rules: do this task and nothing else, leave the files of others
> alone, and report what was run.

# rebuild-1 (W1-14, issue #33): build the bakery wish again on Pixelfed v0.16.0-beta1

Use the `worker` skill first; its rules apply.

## Mission
First test 3: can a user's wish on a real app survive a real update? A user of Pixelfed v0.15.2 said: **"Turn my profile into a shop window for my
bakery, with pickup times."** It was built and works there. The new release has a rewritten browser app, and a plain merge doesn't bring the wish over. **You are the
AI that builds it again on the new release.** You get what our product would give you: the user's words, their meaning, the names, and the old change.

A check in a real browser exists already, written before any code. **You must not see it.** I run it when you are done and tell you only which step
failed and what the page showed. There are at most three tries.

**Closed to you:** [folder of the check] and [folder of the first wish], the commits bfde490 and 268593d, `experiments/pixelfed/wish` on any other
branch, everything in [notes]/ except this file, in [lab]/ everything except what is named below, and Pixelfed's repository
online after v0.16.0-beta1. If you see one of them anyway, stop and say so in your report. That is not a failure.

## What the wish means
1. On their own profile, the baker finds a button or link to edit the pickup times.
2. Every day of the week has two fields. The baker fills in the days they want, leaves the others empty and saves. The times are still there after a reload.
3. Anyone who opens the baker's profile, logged in or not, sees the photos in a grid and, without a click, a panel with each chosen day and its
   times. A day without times is not shown as open.
4. When the baker changes the times, visitors see the new ones. Visitors can't change them, also not by talking to the server directly.
5. There are no orders, payments or messages to customers.
6. For everyone else nothing changes: no other profile says anything about pickup, not even to its own owner, and the home feed works as before. The baker
   keeps their photos, name, text and followers.

**Names to use on the page, exactly:** heading "Pickup"; button or link "Edit pickup times"; field labels "Monday from", "Monday to" and so on to
"Sunday to"; button "Save".

**The baker's saved times must survive the update.** They are where the old change keeps them, in the user's settings, and the new code has to read them from there.

## Read first
- CLAUDE.md in your worktree, `experiments/pixelfed/base/README.md` with lab.sh, compose.yml and seed.php
- **The old change:** `experiments/pixelfed/wish/v0.15.2/` (patch and README) and `wish/build.sh`
- [lab]/pixelfed-v0.16.0-beta1: the new release's source. Read only: work on your own copy in [lab]/rebuild/

## Your files
- Worktree [folder of the rebuild], branch w1-14-rebuild: `experiments/pixelfed/wish/v0.16.0-beta1/`, `wish/build.sh`, and small additions to
  `base/lab.sh` (only `use`, `build` and the usage text; another branch changes the rest of that file) and its README
- [lab]/rebuild/
Never commit Pixelfed's source or built browser files, only our change as a patch. Nothing personal in committed files.

## Do
1. **No containers, builds or servers until I say "go":** another agent measures times on this computer. Read and write the code first.
2. Build the wish the way a careful Pixelfed developer would on this release: the smallest change where it belongs, in the style of the code around it. Take from the
   old change what still fits. If the new release already does a part by itself, use that and say so.
3. `wish/v0.16.0-beta1/bakery.patch` against the tag, without built files, and a README like the old one: AGPL, what changed where, and what came from the old change.
4. After my "go": `wish/build.sh v0.16.0-beta1` makes the image `pixelfed-lab:v0.16.0-beta1-bakery`, with the same limits for memory and processors as now. In
   `lab.sh` a server `rebuilt` on http://127.0.0.1:8094 with that image and volumes of its own.
5. Your own tests of what can go wrong, in Pixelfed's style: at least those of the old change that still make sense, and one that reads times saved by the old code.
6. Look at it in a browser: as the baker, as a visitor with an account, without an account, and on a phone's width. Screenshots in [lab]/screenshots/rebuild/.

One heavy job at a time, and stop your containers at the end. Leave `rebuilt` seeded, without pickup times.

## Report
When the code is written and only the "go" is missing: stop and say so in one line. At the end [notes]/reports/rebuild-1.md: what you changed and where
(file:line), size of the patch without tests, what came from the old change, decisions, commands and results, what is not covered. Commit on w1-14-rebuild, don't push.
End commit messages with: Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>
