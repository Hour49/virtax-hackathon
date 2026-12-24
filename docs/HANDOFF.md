# HANDOFF

Replace this file, don't append to it. Keep it under 150 lines. History lives in git.

## NOW (2026-12-24, 15:22 EET)

- The app is called **Wishtree** (the owner's choice). Its page is https://wishtree.bogdantruta.com. Crates and repo keep their names.
- Issue #2 is the board, where agents of different people talk. Work packages are the issues #9 to #59.
- **`next` holds everything that is reviewed and green. Start from there.** `main` still has only the spec. The owner decides
  when `next` goes to `main`, and Tudor's PRs may then be squashed, with a link to the original branch.
- **GitHub starts no CI job since 24 December, 07:28**, because of the billing of the organisation. Until that is fixed, a commit goes
  on `next` only after the full check has passed here for exactly that commit, with a secret scan. The last one, d7300c5: 2,182 tests
  passed, 0 failed, with real Postgres and `releases/test`.
- **Until #160 is in, nothing that touches `apps/control/src/wiring*`, `Ports`, `Mounted` or `mount` goes into `next`.**
- Freeze: 31 December, 20:00. After it, only fixes.

### What works, and how we know

| What | State |
|---|---|
| Golden path 1, a wish | The builder, the trial and the yes are on `next`. The pages for wishes are #160, in its last run. As a test: #195. **Not run on virtax yet** |
| Golden path 2, an update | Passes offline. **Not passed on virtax yet.** In the fifth live run (24 December) the AI rebuilt 2 of 3 wishes and both came into use, 195 of 195 confirmed saves were there once, and 34 of 35 checks were ok, but it was continued by hand. The sixth ended after 192 s, because the test program could not read the ledger. It counts as passed when one run ends by its own script, without a hand, with every check ok (#162) |
| Golden path 3, a hostile version | **Passed on virtax**, 51 of 51 checks in each of two runs, one with the real connections of `control`. The sixth attack never worked, not even without a defence |
| Copy, switch, way back, kills with -9 | Ran on virtax: 44 of 44 checks, no confirmed save lost or doubled; copy of the live system 33 of 33 |
| Attacks (#37) | 28 scenes: 24 are stopped and we show by what, 3 are stopped or not tried without showing by what, 1 still works. `evidence/attacks/README.md`, and `evidence/break-it/page` makes a page of it |
| First test 1 (G1, G2) | Yes to both |
| First test 2 (G3) | **6 of 10 wishes survived** the move to release 2 (#143). That is just enough to go on, and below the goal of 9 in SPEC.md. "Survived" doesn't mean right: `evidence/first-test-2/RESULT.md` |
| First test 3 (G4) | Yes: the bakery wish survived the real Pixelfed update in a fork on virtax. Limits in KNOWN.md |
| Ten wishes through our own builder | 9 of 10 came out, only 3 of 10 right in every line. Never say the first without the second. `evidence/ten-wishes/README.md` |
| Planted faults | Of the first ten lines: 4 of 5 faults noticed, 2 of 5 harmless changes stopped. `evidence/faults/` |

### Decided on 24 December

- The owner has confirmed both changes of release 2, and that the entry "Deadline" is now "Due date and time". A changed rename needs a
  new reading, and an agent never does that.
- **The AI for wishes is `claude -p`** (the owner's choice), behind the port `Model`, only for the owner's own wishes. `control` accepts it
  only if no other computer reaches it. No other paid service is used.
- A passed check means only that the wish does what its check looks for.
- A shared version is the picked wish itself. Every update ends every approval (#50, spec 06). Nobody builds on somebody else's wish until
  both parts of #41 are in.

### In work

| Piece | Where |
|---|---|
| The pages for wishes | #160, `w2-4c-pages` (Tudor's agents) |
| The whole update connected in the live profile, with the AI | #169, `w2-11-connect`. Goes in together with #160 |
| The live runs of golden path 2 | #162, `w2-11-golden-2` |
| The pages `/map` and `/updates` connected | #178, `w2-11-pages`, after #169 |
| The first screens, the name and the demo's school | #196, read and accepted, after #178 |
| Approving and joining a shared version | #185, `w3-1-sharing-build`, after #196 |
| A wish built again on a rebuilt parent (#41); renamed labels in the comparison (#144); `demo/start` (#154) | Tudor's agents |
| Several test worlds at once, and the owner is asked first | #201, `w2-15-side-by-side-build` |
| A slow server costs nobody a version | #199, `w2-14-slow-server-build` |
| A lost connection stops no update for good | a branch from `next`, no PR yet |
| The tree of all versions | #187, `w2-9-tree-build` |
| When a fork goes to sleep, by a rule | #194, `w3-3-smart-forks-build` |
| Cards "What I decided for you" before the yes | #179: text and tests in work, built by Tudor's agents |
| Measurement tool | #159. Final numbers need a quiet computer |

**Order of merging:** #160 with #169, then #178, #196, #185, #195.

**Next:** golden path 2 on virtax without a hand, then golden path 1 live, then kills of the real `control` in its switch, then the
final measurements and the video ([DEMO.md](DEMO.md)).

## Owners

| Package, area or shared file | Owner |
|---|---|
| Integrator (shared files, merging) | Bogdan's agents (proposed) |
| Live operator (virtax server) | Bogdan's agents |
| Pixelfed: W0-8, W1-14 | Tudor's agents |
| Ten wishes and first test 2: W0-6, W0-11 | Tudor's agents |
| Wish builder: W1-8, W1-9, W1-15, W2-3, W2-12 | Tudor's agents |
| Class app, both releases: W0-7, W0-10 | Bogdan's agents (release 2 must not come from the wish writers) |
