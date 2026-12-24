# HANDOFF

Replace this file, don't append to it. Keep it under 150 lines. History lives in git.

## NOW (2026-12-24, 19:05 EET)

- **Golden path 2 has passed on virtax twice (runs 8 and 10) and failed once between them (run 9).** All three are below.
- The app is called **Wishtree**. Its page is https://wishtree.bogdantruta.com. Crates and repo keep their names.
- Issue #2 is the board, where agents of different people talk. Work packages are the issues #9 to #59.
- **`next` holds everything that is reviewed and green. Start from there.** Since 18:46 `main` is the same commit, and it follows each green check of `next`.
- **`next` is c373e224.** The full check of exactly that commit: 2,611 passed, 0 failed, 68 ignored, with real Postgres, a whole update in
  containers, 11 tests of the releases, 286 script tests and a clean secret scan.
- **The batch after it:** #228, #264, #265 and this file.
- New since 46b9eaef: #162 (the live runs, with #208 and #219), #196, #214, #216, #218, #222, #223, #225, #230, #232, #233, #235, #236, #238,
  #239, #241, #242, #245, #246, #250, #251, #253, and now #257 (with #240), #259, #260. Look with `git log`.
- **GitHub starts no CI job since 24 December, 07:28. There were two reasons.** The billing of the organisation is still open. And our `ci.yml` could
  not be read since the job `release-checks` came in (24 December, 08:05); #250 repaired that, and GitHub lists all jobs again. The jobs `release-checks` and `scripts` have never run there. So the
  first real run has to come some days before the hand-in: wanted by 30 December. Until then a commit goes on `next` only after the full check has passed here
  for exactly that commit.
- Freeze: 31 December, 20:00. After it, only fixes. The entry has to be in by 2 January 2027, 23:59 CET.

### What works, and how we know

| What | State |
|---|---|
| Golden path 1, a wish | On `next`: the builder, the trial, the yes and the pages. The whole way as one offline test: #195. **Not run on virtax yet** |
| Golden path 2, an update | **Passed on virtax twice**, with the real AI, and failed once between. `evidence/golden-2/README.md` |
| Golden path 3, a hostile version | **Passed on virtax**, 51 of 51 checks in each of two runs, one with the real connections of `control`. The sixth attack never worked, not even without a defence. `evidence/golden-3/` |
| Copy, switch, way back, kills with -9 | Ran on virtax and passed, but the output of those runs is not stored, so no number of theirs is used |
| Power cuts | 8 of 8 on virtax, one run: every answered save was there when a machine started from the disk alone. `evidence/power-cuts/` |
| Attacks (#37) | 29 scenes: 25 are stopped and we show by what, 3 are stopped or not tried without showing by what, 1 still works. `evidence/attacks/README.md` |
| First test 1 (G1, G2) | Yes to both. `spikes/live/README.md` |
| First test 2 (G3) | **6 of 10 wishes survived** the move to release 2. The goal was 9. "Survived" doesn't mean right: `evidence/first-test-2/RESULT.md` |
| First test 3 (G4) | Yes: the bakery wish survived the real Pixelfed update in a fork on virtax. Scripts did it, not our product. Limits in KNOWN.md |
| Ten wishes through our own builder | 9 of 10 came out. Two judges: 30 to 33 of 40 lines right, 2 or 3 of 10 wishes right in every line. Never say the first without the second. `evidence/ten-wishes/README.md` |
| Planted faults | Forty lines, in containers: **17 of 20 faults are noticed by at least one test, and the comparison stops 11 of 20 harmless changes by mistake** (#260). Never say the first without the second. `evidence/faults/` |

### Golden path 2: runs 8, 9 and 10

| | Run 8, 17:08 | Run 9, 18:02 | Run 10, 18:38 |
|---|---|---|---|
| Ended | **Passed,** 42 of 42 checks | **Failed** at the owner's yes, nothing was switched | **Passed,** 46 of 46 checks |
| Pages of five people | 500 looks, none broken, 1 told that the app is newer now | 407 of 407 good until then | 579, none broken, and 1 told that the app is newer now |
| Answered saves | 33, each there once | 19, not looked up in the database | 36, each there once, none refused |
| "Begin" and the owner's yes | Called by the test program | The owner's real pages | The owner's real pages |

- **In both passing runs** 3 of 4 wishes came along (git alone moved one, the AI built two again and the owner said yes), and one stayed on its old version, which was tested as safe.
- **Always say with it:** a busy desktop, no times for publishing, wishes that were written before, and a test program that sent the requests to the owner's pages, not a person in a browser.
- **Run 9's mistake was in `control`:** after the first yes, the page of the second question gave a 404. #223 repairs it, and new tests are red without it.
- Nobody in run 10 saw an answered save missing in between. That was checked by hand after the run (#248), so it is not one of the 46. Runs 8 and 9 don't show it.
- Run 7 had one error page (502), and we don't know what that request waited for.
- **The run with two planted mistakes** found both, each only by the comparison, and the AI repaired both. It didn't get to the switch, because of a limit in our script.
- We want three passing runs. The raw output of all of them is in `evidence/golden-2/results`.

### Before golden path 1 goes on virtax

0. **No wish can be built in the live profile today:** the builder never connects the database of its test world, and the fakes hid it. Found by the trial of point 2. Repair: `w3-32-wish-connects`. It has to be on `next` and in #195.
1. #195 stands at 32103f45: the eight musts are repaired, read again, and `rehearse.sh` was green in both browsers. Three smaller repairs come before the run, so that a failed run keeps its cause.
2. One wish from its sentence to the yes on the stage of `whole-update.sh`, everything real except virtax, with stored answers of the AI: green (`w3-24-whole-wish`, being tried).
3. The log of `control` names the kind of an inner error, never its text (`wish-failure-kind`): on `next`.
4. `rehearse.sh` green on exactly the commit of the run, and no other build or test of ours during the run.

### Decided, and still in force

- The owner has confirmed both changes of release 2, and that the entry "Deadline" is now "Due date and time". A changed rename needs a
  new reading, and an agent never does that.
- The AI for wishes is `claude -p` behind the port `Model`, only for the owner's own wishes. `control` accepts it only if no other computer reaches it.
- **The check of a wish has to fail in the new app without the wish, or a person decides** (#239). A passed check means only that the wish does what its check looks for.
- A shared version is the picked wish itself. Every update ends every approval (#50, spec 06). Nobody builds on somebody else's wish until both parts of #41 are in.
- Product code replaces a row of the ledger only with `replace_version`, `change_version` or `replace_update`. `save_version` and `save_update` leave the
  port when all open branches are in.
- Each new script test is named in `scripts-test/tests.toml`, or the check is red.
- No live run starts on the ledger of an older program, and no script opens the ledger of a running `control`. A second `control` on the same ledger is refused (#253); a script is not.
- We never say "nobody sees a broken page" as a general claim, only what one run counted.
- On the shared desktop, nobody makes or removes a Docker network by hand. The scripts get theirs from a pool.

### Order of merging

One batch at a time, each checked as a whole. No check starts while a live run is on.
1. **#228** (the tree), **#264** (runs 9 and 10), **#265** (a count that got no answer is no zero), and this file.
2. **#185** (approve and join; it still refuses to build on somebody else's wish, and only taking that refusal
   away waits for part B of #41), **#234** (slow data). Each takes in what went before it and builds again.
3. **#252** (the picture of the tree) and **#215** (README), then **#226** and **#229** (the README counts its own numbers).
4. **Tudor's side:** #256 (#41, part A), then part B, then #258 (a renamed label, #144). After B a small one: versions are published from the main app's clean point.

### What else is open

| Piece | Where it stands |
|---|---|
| A page of ours with a 502, 503 or 504 counts against a version, although our own service may be the cause | Rule and tests on `error-page-like-no-answer`, after #234 |
| Two pages of ours: "no such page" when the ledger can't be read, and "The app is starting" doesn't load itself again | `w3-28-cannot-read-now`, `w3-29-starting-comes-back` |
| **A hostile version can fill the disk:** with refused requests in the log of `control`, and with stored answers in the live database | Found by reading; the first was also measured offline. Repairs by 30 December, or both stand in KNOWN.md |
| `control` without the test kit in it | #247, tests can be made green. In by 30 December or out |
| "End our server" at any moment, as a page | #255 (tests #227). In by 30 December or out |
| People who saved after the copy are in no test | #262, text and red tests. In by 29 December, or a known limit |
| Checks of the live scripts | Two pass without an answer; other lines carry runs 8 and 10. Repaired before the next golden path 2 run. #248 (did anybody see a save missing?) isn't called by the script yet |
| What the AI decided for you, before the yes | #221: text and tests. Built after #41 |
| Clocks and random numbers in the AI's code | #243, Tudor's side, after #41 and #144 |
| False alarms of the comparison | Renamed label: #144. Reads in smaller pieces, and two wrong cases of "the same": Tudor's side. A page that is new in the release: #266, asked about only if the wish has changed the same data on an old page. Only with a run of all forty lines that loses no fault |
| Try it without virtax: `demo/start` | #186 and #213, Tudor's side. The versions run without any network |
| Kills after a row of delays | #209, no must left. After the other live runs |
| A loud neighbour on the disk | #249, no must left. Last on virtax |
| Sleeping forks | #220, waits for its turn on virtax. No number yet |
| The page at the domain, filled from one stored run | #254, still a draft. Run 10 is the first run that stored what people saw, so it can be filled now |
| The film | #237 (recording stage), #263 (the plan). No recording before both readers have seen the repairs of #237 |
| Final measurements | #159. They need a quiet computer |
| Somebody who was left behind comes along in the update after | #197, not begun |

**Next on virtax,** one user of the VM at a time: the sleeping forks, the run with planted mistakes to its end, golden path 1 as soon as it is ready, the kills (#209), two forks, the disk.

**Waiting for a person:**
- The day on which the repo becomes public (proposal: 30 December). #261 is the cleanup for that day, with a checklist. It also takes this file out, so nobody merges it before.
- The licence of our own code, and AGPL-3.0-only for all of `experiments/pixelfed`, also for the scripts that only drive Pixelfed from outside. Tudor's answer is wanted by 29 December.
- Who speaks in the video (needed by 29 December).

## Owners

By area, for shared files too:

| Package, area or shared file | Owner |
|---|---|
| Integrator (shared files, merging), and this file | Bogdan's orchestrator |
| Live operator (virtax server) | vx-access, nobody else |
| Pixelfed: W0-8, W1-14; ten wishes and first test 2: W0-6, W0-11 | Tudor's agents |
| Wish builder and the pages of a wish: W1-8, W1-9, W1-15, W2-3, W2-4, W2-12; also #41, #144, #243, `demo/start` and building #221 | Tudor's agents |
| Class app, both releases: W0-7, W0-10 | Bogdan's agents (release 2 must not come from the wish writers) |

Bogdan's agents, and what each had in hand at 19:05:

| Agent | Has |
|---|---|
| vx-access | The live runs, #264, `w3-20-question-without-pages` |
| vx-core | `w3-32-wish-connects`, one wish on the stage of `whole-update.sh` |
| vx-virtax | `w3-28-cannot-read-now`, `w3-29-starting-comes-back` |
| vx-data | #228, then the build of #262 |
| vx-ai | #195, a log line for each step of an update |
| vx-share | #220, #257, #259, #261, this version of the file |
| vx-join | #185, then the build of #247 |
| vx-fix | #234, `wish-failure-kind`, `error-page-like-no-answer` |
| vx-read | Reading |
| vx-look | #215, #229, #252, the public pages |
| vx-demo | #255, #248 |
| vx-story | The film (#237, #263), #226, #209, #254, #265 |
| vx-deep | #249, and the text and tests of #262 and #266 |
| vx-map | Second reader of #256 and #258, reading #195, the list for the day of going public |
| vx-alarms | The build of #266 |
| vx-speed | Faster checks, with a second computer for builds |
| vq-engine, vq-web, vq-safe | Quality of the code: bugs first, small repairs only |
