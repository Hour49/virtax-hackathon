# HANDOFF

Replace this file, don't append to it. Keep it under 150 lines. History lives in git.

## NOW (2026-12-24, 17:25 EET)

- **Golden path 2 has passed on virtax, in one run** (run 8, 24 December, 17:08): the script ended by itself, 42 of 42 checks. Its limits are below.
- The app is called **Wishtree**. Its page is https://wishtree.bogdantruta.com. Crates and repo keep their names.
- Issue #2 is the board, where agents of different people talk. Work packages are the issues #9 to #59.
- **`next` holds everything that is reviewed and green. Start from there.** `main` still has only the spec. The owner decides when `next`
  goes to `main`, and Tudor's PRs may then be squashed, with a link to the original branch.
- **`next` is 46b9eaef.** The full check of exactly that commit: 2,401 passed, 0 failed, 66 ignored, with real Postgres, a whole update in
  containers, `releases/test` and a clean secret scan.
- **In the check now, as one batch:** #216, #218, #235, #236, #233, #225, #196, #214, #238. If this file is on `next`, look with `git log` which are in.
- **GitHub starts no CI job since 24 December, 07:28**, because of the billing of the organisation. Until that is fixed, a commit goes on
  `next` only after the full check has passed here for exactly that commit.
- Freeze: 31 December, 20:00. After it, only fixes. The entry has to be in by 2 January 2027, 23:59 CET.

### What works, and how we know

| What | State |
|---|---|
| Golden path 1, a wish | On `next`: the builder, the trial, the yes and the pages. The whole way as one offline test: #195. **Not run on virtax yet** |
| Golden path 2, an update | **Passed on virtax once**, with the real AI. See below |
| Golden path 3, a hostile version | **Passed on virtax**, 51 of 51 checks in each of two runs, one with the real connections of `control`. The sixth attack never worked, not even without a defence |
| Copy, switch, way back, kills with -9 | Ran on virtax: 44 of 44 checks, no confirmed save lost or doubled; copy of the live system 33 of 33 |
| Power cuts | 8 of 8 on virtax, one run: every answered save was there when a machine started from the disk alone. On `w2-11-golden-2` |
| Attacks (#37) | 29 scenes: 25 are stopped and we show by what, 3 are stopped or not tried without showing by what, 1 still works. `evidence/attacks/README.md`, and `evidence/break-it/page` makes a page of it. The page online says 28 until it is made again |
| First test 1 (G1, G2) | Yes to both |
| First test 2 (G3) | **6 of 10 wishes survived** the move to release 2. That is just enough to go on, and below the goal of 9 in SPEC.md. "Survived" doesn't mean right: `evidence/first-test-2/RESULT.md` |
| First test 3 (G4) | Yes: the bakery wish survived the real Pixelfed update in a fork on virtax. Limits in KNOWN.md |
| Ten wishes through our own builder | 9 of 10 came out. Two judges: 30 to 33 of 40 lines right, 2 or 3 of 10 wishes right in every line. Never say the first without the second. `evidence/ten-wishes/README.md` |
| Planted faults | Of the first ten lines, with #214: 5 of 5 faults noticed, 2 of 5 harmless changes stopped. They run again with #230, and the public numbers change once. `evidence/faults/` |

### Golden path 2: what run 8 shows, and what it doesn't

Raw output and README are in `evidence/golden-2` on the branch `w2-11-golden-2` (#162), which is **not on `next` yet**.

- Four wishes: git alone moved one, the AI built two again and their owner said yes, and one stayed on its old version, which was tested as safe.
- 500 looks by five people, no broken page. 33 answered saves, each there once. Four questions to the AI.
- **It is one run**, on a busy desktop with no other build of ours beside it. Its times are not for publishing.
- "Begin" and the owner's yes were called by the test program, not through the owner's pages. The wishes were written before the run.
- Run 7 had one error page (502), and we don't know what that request waited for. Run 8 says nothing about it.
- The run with two planted mistakes found both, each only by the comparison, and the AI repaired both. **It didn't get to the switch**, because of a
  limit in our script. Always say it with that.

### Decided, and still in force

- The owner has confirmed both changes of release 2, and that the entry "Deadline" is now "Due date and time". A changed rename needs a
  new reading, and an agent never does that.
- **The AI for wishes is `claude -p`** (the owner's choice), behind the port `Model`, only for the owner's own wishes. `control` accepts it
  only if no other computer reaches it. No other paid service is used.
- A passed check means only that the wish does what its check looks for.
- A shared version is the picked wish itself. Every update ends every approval (#50, spec 06). Nobody builds on somebody else's wish until
  both parts of #41 are in.
- **From #235 on, product code replaces a row of the ledger only with `replace_version`, `change_version` or `replace_update`.** A test in
  `crates/layers` finds the old way. `save_version` and `save_update` leave the port when all open branches are in.
- **From #225 on, each new script test is named in `scripts-test/tests.toml`,** or the check is red.
- No live run starts on the ledger of an older program, and no script opens the ledger of a running `control`.
- On the shared desktop, nobody makes or removes a Docker network by hand. The scripts get theirs from a pool.

### What is open

| Piece | Where it stands |
|---|---|
| An answer that is lost with the connection ends no update | #222, accepted, last check running |
| The owner is asked first, and old versions are tested meanwhile | #223, accepted, being checked on #216 and #235 |
| Approving and joining a shared version | #185, moved to `replace_version`, to be built and tested. After #222 |
| Golden path 1 as one test, and the script for virtax | #195 |
| Slow data: a read is given up after 1.5 s, and the page loads itself again once | #234, waits for a repair: more connections than allowed could be open |
| The tree of all versions | #228. When it says "came along" about somebody left behind, it is wrong: that repair has to be in first |
| The check of a wish has to fail without the wish | #239 (text and tests: #231) |
| The comparison asks a person more often | #230, after #214 and the ten planted lines. A small PR with two known wrong cases follows |
| What the AI decided for you, before the yes | #221: text and tests accepted. Built after the first part of #41 |
| A stranger's first visit | `w3-17-first-visit-build`, no PR yet. After #196 |
| "End our server" at any moment, as a page | #227, tests in repair, then the build. In by 30 December or out |
| Try it without virtax: `demo/start` | #186 and #213 are text and tests, Tudor's agents build both. #232 is a part of it |
| Kills after a row of delays | #209, one repair open. Not on virtax before it is read again |
| Results that go in together | `w2-11-golden-2`, then #215 (README), #226 and #229 (it counts its own numbers), #208 |
| The film | #237 (recording stage, not run from the repository yet), #240 (29 scenes) |
| Measurements | #159, #220 (sleeping forks). Final numbers need a quiet computer |
| A rebuilt parent (#41), renamed labels (#144) | Not finished. The product can't handle a renamed label yet |
| Somebody who was left behind comes along in the update after | #197, not begun |

**Order of merging after the batch:** #195, #222, #185, #223. #230 after #214. #240 after #238. #215, #226 and #229 with `w2-11-golden-2`.

**Next on virtax,** one user of the VM at a time: the run with planted mistakes to its end, a run through the owner's own pages (we want three
passing runs in all), golden path 1, the sleeping forks, then the recording.

**Waiting for a person:** who speaks in the video (needed by 29 December), the licence (Tudor's answer), and when `next` goes to `main`.

## Owners

By area, for shared files too:

| Package, area or shared file | Owner |
|---|---|
| Integrator (shared files, merging), and this file | Bogdan's orchestrator |
| Live operator (virtax server) | vx-access, nobody else |
| Pixelfed: W0-8, W1-14 | Tudor's agents |
| Ten wishes and first test 2: W0-6, W0-11 | Tudor's agents |
| Wish builder and the pages of a wish: W1-8, W1-9, W1-15, W2-3, W2-4, W2-12; also #41, #144, #230, #232 and building #221 | Tudor's agents |
| Class app, both releases: W0-7, W0-10 | Bogdan's agents (release 2 must not come from the wish writers) |

Bogdan's agents, and what each had in hand at 17:20:

| Agent | Has |
|---|---|
| vx-access | The live runs, `w2-11-golden-2` (#162) |
| vx-core | #235: its rules switched off one by one. Then text and tests for a program without the fakes in it |
| vx-virtax | #223, and a lock so that no second `control` opens the same ledger |
| vx-data | #239 and the tree (#228), `apps/control/src/manage/map/` |
| vx-ai | #222 and #195 |
| vx-share | #218, the first visit, #220 |
| vx-join | #196 and #185 |
| vx-fix | #216, #225, #234 |
| vx-read | Reading: #234, #209 |
| vx-look | The tests of #227, the README (#215), #229, the public page |
| vx-demo | The build of "End our server", #226 |
| vx-story | The film (`docs/DEMO.md`, #237, #240), #209 |
| vx-deep | #214 and the planted lines |
| vx-map | #221 (text), #233, #238, this version of the file |
