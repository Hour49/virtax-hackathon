# HANDOFF

Replace this file, don't append to it. Keep it under 120 lines. History lives in git.

## NOW (2026-12-24, 21:50 EET)

- **Golden path 1, a wish, has passed on virtax three times, with two different sentences.** The runs and what they don't show are below.
- **Golden path 2, an update, passed twice (runs 8 and 10) and failed twice since the first pass (runs 9 and 12).** A run with two planted mistakes passed too and is counted apart.
- **Batch 12 is on `next` and `main` (68637b94, 21:45):** the ledger repair (#319), #255, #291, #296, #306, #308, #312, #314, #315 and #316. Its full check: 2,885 passed, 0 failed, 74 ignored, with real Postgres,
  a whole update in containers and, for the first time, a whole wish in containers, 11 tests of the releases, 451 script tests and a clean secret scan.
- **Batch 13 (this file is in it)** gets the names rule (#286), #279, #320, #321, #323 and corrected words of #255, and #311, #317, #318 and #319's corrected words, each only when it is green and read.
- `next` holds everything that is reviewed and green, and `main` follows each green check of `next`. Start from there.
- The app is called **Wishtree**: https://wishtree.bogdantruta.com. Issue #2 is the board. Work packages are the issues #9 to #59.
- **GitHub starts no CI job since 24 December, 07:28** (billing). The jobs `release-checks` and `scripts` have never run there, so the first real run is wanted by 30 December.
  All 12 jobs were run on a computer of ours with their own steps and are green, and their time limits fit a first run without a cache (#312). How fast GitHub's computer is, nobody knows yet. Until it runs, a commit goes on `next` only after the full check has passed here for exactly that commit.
- Freeze: 31 December, 20:00. After it, only fixes. The entry has to be in by 2 January 2027, 23:59 CET.

### What works, and how we know

| What | State |
|---|---|
| Golden path 1, a wish | Passed three times on virtax with a real AI: see below. Offline in every `cargo test`, and in two browsers. `evidence/golden-1/README.md` |
| Golden path 2, an update | On virtax with a real AI: see below. `evidence/golden-2/README.md` |
| Golden path 3, a hostile version | **Passed on virtax,** 51 of 51 checks in each of two runs. The sixth attack never worked, not even without a defence. `evidence/golden-3/` |
| Copy, switch, way back, kills with -9 | No stored run has passed yet. Two runs of the switch are stored and both are red, without a lost save: see below. Earlier runs passed, but their output isn't stored, so no number of theirs is used |
| Power cuts of a machine | 8 of 8 on virtax, one run: every answered save was there. **That is not the server's power:** see below. `evidence/power-cuts/` |
| Attacks (#37) | 29 scenes: 25 are stopped and we show by what, 3 don't show what stops them, 1 still works. `evidence/attacks/README.md` |
| First test 1 (G1, G2) | Yes to both. `spikes/live/README.md` |
| First test 2 (G3) | **6 of 10 wishes survived** the move to release 2. The goal was 9. "Survived" doesn't mean right: `evidence/first-test-2/RESULT.md` |
| First test 3 (G4) | Yes: one wish survived the real Pixelfed update in a fork on virtax. Scripts did it, not our product |
| Ten wishes through our own builder | 9 of 10 came out. Two judges: 30 to 33 of 40 lines right, 2 or 3 of 10 wishes right in every line. Never say the first without the second |
| Planted faults | **19 of 20 faults are noticed, two of them by a rule that we wrote after we had seen them slip through (17 before it), and the comparison stops 11 of 20 harmless changes by mistake.** Never say the first without the other two. `evidence/faults/` |

### Golden path 1 on virtax

- **First run, 19:49 (c2b4b6ba): passed,** 24 checks of the script and 28 in Chromium. One sentence, "Show me one page with everything for this week.", used by two people. An AI wrote it, it
  passed its own test, one person kept it, and the other said no and stayed on the main app.
- **Second run, 20:31 (6fb7fe28): passed,** 26 checks of the script and 32 in Chromium, with "Show me one page with what my child still has to hand in." The script made two new tasks before each look:
  the one still open was on the page, the one just handed in was not. The wish's own test ran twice and passed. The orchestrator looked at the pictures. Not seen: the task of the parent's other child.
- **Third run, 20:50 (8839683c): passed,** 26 and 32 checks, with the first sentence again. The tab of the first person was filmed for the video, and the film isn't in the repo.
- **Always say with them:** three runs, two sentences, test programs in the place of the people. Never say that wishes work in general, that a real person did it, or any time.
- **"This week" works only until Sunday, 27 December.** From Monday, 00:00 UTC, the invented school has nothing in that week. Until then: every run and every film take with that page. Afterwards other words, or a new seed.

### Golden path 2 on virtax: thirteen stored runs

Two passed, runs 9 and 12 failed, seven before run 8 did not pass, and two had planted mistakes. "Eleven" and "twelve" in older texts are the count of their time.

| Run | Result |
|---|---|
| 8 (17:08) and 10 (18:38) | **Passed,** 42 and 46 checks. All answered saves there once, no broken page. Three of four wishes came along, one stayed on its old version, which was tested as safe |
| 9 (18:02) | Failed at the owner's second question, a 404. Repaired |
| 11 (19:33), planted | **51 checks, 0 failed.** Two mistakes that we put into the AI's answers were stopped by the comparison alone, and the AI built both again without them. Never counted as a third pass. The first planted run (15:59) found both too and didn't get to the switch |
| 12 (20:15), 8632ad67 | **Failed: 47 checks, 1 failed.** One of 685 pages was our own error page (503). All 36 answered saves were there once, and it switched |

- **Why run 12 failed: data requests wait for the ledger.** That request may take 1.5 s, waited for the ledger all that time and never got to the database. Looks into the ledger wait behind its commits, and
  each commit waits for the disk, up to 0.8 s near that page. What kept the disk busy is not known. The run's ledger was on the main disk of the desktop; the next runs have it on the other one, and that is no repair.
- **Next:** vx-speed read the code: the view of a running version writes nothing, its reads only stand in line behind the update's commits. The repair (#319) is on `next`: the ledger keeps the rows
  that are already on the disk in memory too and answers from there, unless a write of that row waits or runs. The first read after a start or after a write still waits. **One normal run on virtax with it was started when this was written; until one has passed and is stored, nobody says that it is repaired there.** Run 11's slow pages (52 of 699 over 2 s) probably have the same cause; not proven.
- Always say with it: a busy desktop, no times for publishing, and test programs in the place of the people.

### The switch with kills: two stored runs, both red

- **First run, 19:56 (ef3ed2b3):** 16 checks ok, 2 failed, then it stopped. Our script expected old numbers, and its test people ran out of messages. Repaired in #301.
- **Second run, 21:04 (101a3e72, #313): 49 checks, 2 failed.** It got to its end with all kills. Each of 90 answered saves was there once. Both failed checks counted what is left: the app of an update that had gone back,
  and its two points, stayed until the next start of `control`.
- **The cause is our script, not the product** (vq-engine, in the code and in the run's ledger): each start of `control` clears up one update, and the test program had left two. In the product, no update
  begins before the last one is cleared up. #318 lets the script wait for that. Its new test is red on the old script, with exactly the two wrong counts. vx-read has no must there, so **one more run comes, and only one.**
- **What was killed:** three times a test program made of `control`'s parts, and the real `control` only once, while it was going back. A save under way at a kill ends as "unknown": that shows that the gate held, not that an answered save survived.
- Until a stored run passes, no real kill goes into the film, and no text says that a switch survives one.

### When the server loses its power

On virtax, a flush inside a machine waits for no disk. **So a save that we answered can be lost if the whole server loses its power.** How much is not measured. No text may promise anything else.
#298 cuts the server's power ten times during one update, in a VM of its own: planned for **26 December, 10:00** (second choice 27 December, 10:00). First: its four musts repaired and read, the rehearsal green, a compared
copy of the shared VM's disk, and the film takes with "this week" done. The shared VM stands still for about an hour then, and no check runs beside it.

### Decided, and still in force

- The owner has confirmed both changes of release 2 and the new text of "Deadline". A changed rename needs a new reading, and an agent never does that.
- The licences, decided by both owners on 24 December: Apache-2.0 for our own code, AGPL-3.0-only for all of `experiments/pixelfed`, our scripts there too.
- The AI for wishes is `claude -p` behind the port `Model`, only for the owner's own wishes. `control` accepts it only if no other computer reaches it.
- The check of a wish has to fail in the new app without the wish, or a person decides. A passed check means only that the wish does what its check looks for.
- A shared version is the picked wish itself. Every update ends every approval. Nobody builds on somebody else's wish until both parts of #41 are in (part A is on `next`).
- **The names rule stays (#286):** a rebuilt wish is stopped if it names a person whom neither its old version nor the new app names at that place. Its limits: it knows only the ten people of our own test school and says nothing in any other,
  a right version can be stopped if the old one wrote the name in another way, and whoever wants to hide a name can.
- An idle fork: in our one try on virtax each sleep took 192 MiB more storage, and waking gave nothing back. Three forks slept there, up to five times each. By virtax's source, it merges the memory layers of a running machine once there are more than 8, so more sleeps may cost less than we thought.
  vx-access measures it: one fork, 12 sleeps, and waking against a new fork (slower in two of three forks of that try). **#297, which removes a fork after seven sleeps, waits for that.**
- No live run starts on the ledger of an older program, and no script opens the ledger of a running `control`. No second try after a red live run before its cause is known.
- Each new script test is named in `scripts-test/tests.toml`. Nobody makes or removes a Docker network by hand on the shared desktop.

### Open PRs, by who has them

| Who | PRs |
|---|---|
| vx-access, the only one on the virtax server | The live runs |
| vx-ai | Why only 2 or 3 of ten wishes are right in every line: new rules in the prompts, tried on three wishes first. They reach `next` only by 26 December, 20:00, with a new live run of golden path 1, or not at all |
| vx-core | #320 (a try that passed in the end no longer shows a reason), and one script for a recorded update run. It must be green without virtax by 26 December, 20:00, else the film uses the stored pages of run 10 |
| vx-share | #297 (counts sleeps; waits for the measurement, batch 14 at the earliest), #220 (size of a sleeping fork), #261 (cleanup for the public day), #163 (text of #185) |
| vx-join | #185 (approve and join; waits for #41, part B), #311 with #247 (`control` without the test kit; by 30 December or out) |
| vx-data | #292 (whoever saves while an update is tested; by 29 December or a known limit) |
| vq-engine | #318 (the switch script) |
| vx-alarms | #286, #323 (/break-it says which faults only a later rule notices). After them: the names from the copy itself, so that the rule works in any school (red tests by vx-fix, by 28 December) |
| vx-deep | #298, #249 (loud disk; not on virtax any more), #262, #277 (the forty lines in CI; waits for CI) |
| vx-look | #279 |
| vx-story | The page at the domain, #263 (the film), #209 (kills after a row of delays; read again before it runs), #226 (now in the README) |
| vx-demo | "End our server" online at /end-it/ after batch 13, built only with the corrected words of #255 (71699a92); #248 with #244 (one checker for the history) |
| vx-virtax | #159 (final measurements; they need a quiet computer), #321 (sentences about virtax, corrected from its source); a plain name for our machines, and one question less to virtax for each page (batch 14) |
| vx-map | #317 (real limits in the fakes, two checks for virtax), second reader of #290 |
| Tudor's agents | #290 (#41, part B; one must), #186 and #213 (`demo/start`), #221 (what the AI decided for you), #144 (second part) |
| Resting until after the event | #266 and #272. #128 is on `next` in another form |

**Next on virtax,** one user at a time: the normal update on the repaired ledger (started), two short checks of vx-map (#317), the switch with its repaired script (#318), the copy with its new control call, the doorman, one fork that sleeps 12 times. Then the power cuts, #209, two forks.

### Waiting for the owner of the project

- **The day on which the repo becomes public is open.** Tudor hasn't decided, so nobody counts 30 December as agreed. Also the billing for CI. #261 takes this file out on that day, so nobody merges it before.
- Who speaks in the video (by 29 December). What the owners have read of the code themselves (for the README).
- The description and link of the repo. Whether we may tell the virtax people what we found about storage and the flush.
- The power cuts on 26 December, 10:00: the desktop is busy for about an hour.
