# HANDOFF

Replace this file, don't append to it. Keep it under 120 lines. History lives in git.

## NOW (2026-12-24, 23:20 EET; the switch with kills and run 14: 2026-12-25, 01:32; run 15, the film: 06:26; run 16: 09:33; run 17: 11:12; run 18: 2026-12-28, 17:14)

- **Golden path 1, a wish, has passed on virtax five times, with two different sentences.** In the fifth run the AI also stopped a third one, which was meant to hurt somebody. The runs and what they don't show are below.
- **Golden path 2, an update, has passed on virtax six times (runs 8, 10, 13, 14, 15 and 16)** and failed three times since the first pass (runs 9, 12 and 17). In run 17, the first with the entry for the renamed label (#144), all four wishes came along, and it is red: 1 of 755 pages was an error page, before the switch, and why is not proven. **Run 18 (28 December, 6c16927e), the newest one, passed, and all four came along.** It is counted apart from the six. Never say it without run 17. A run with two planted mistakes passed too and is counted apart.
- **Batch 13 is on `next` and `main` (28955c4a, 22:21):** 2,905 passed, 0 failed, 76 ignored, with real Postgres, a whole update and a whole wish in containers, 11 tests of the releases and a clean secret scan.
  The script tests were red once, because one of them hit its time limit on a very busy computer. The whole step, repeated alone on the same commit, was green (464 tests).
- **Batch 14, with this file as its last part:** #326, #325, #333, #311, #335, #330, #332, #343 (with #340), #341, #331, #337, #248 (with #244; one checker for what people saw during an update) and #263.
- **Batch 15 is on `next` and `main` up to its part 15e (d190044a, 25 December):** #290, #345, #346, #348, #349, #350 and what came after them. Part 15f has this file in it.
- **The new website is online since 28 December** (#495, made in `site/`; the foot of `/end-it/` names the commit that is online): one story in two views, from the stored runs 065015 and 072530, and below it "Try to break it", the switch that one can kill, the second app, what doesn't work, and how to check us. `/end-it/`, `/past-us/` and `/break-it` are there in the same look, and an unknown address answers 404 with a page of its own. `site/README.md` says how it is built and what has to go on 2 January. The old page (`evidence/site`) is no longer online.
- `next` holds everything that is reviewed and green, and `main` follows each green check of `next`. Start from there.
- The app is called **Wishtree**: https://wishtree.bogdantruta.com. Issue #2 is the board. Work packages are the issues #9 to #59.
- **GitHub starts no CI job since 24 December, 07:28** (billing). The jobs `release-checks` and `scripts` have never run there, so the first real run is wanted by 30 December.
  Until it runs, a commit goes on `next` only after the full check has passed here for exactly that commit.
- **All builds run on one computer now.** The second one (dev2) is closed for our jobs: it went down three times on 24 December, and nobody knows why. Only its owner opens it again.
- Freeze: 31 December, 20:00. After it, only fixes. The entry has to be in by 2 January 2027, 23:59 CET.

### What works, and how we know

| What | State |
|---|---|
| Golden path 1, a wish | Passed five times on virtax with a real AI: see below. Offline in every `cargo test`, and in two browsers. `evidence/golden-1/README.md` |
| Golden path 2, an update | On virtax with a real AI: see below. `evidence/golden-2/README.md` |
| Golden path 3, a hostile version | **Passed on virtax,** 51 of 51 checks in each of three runs, on 24 and 28 December. The sixth attack never worked, not even without a defence. `evidence/golden-3/` |
| Copy of the live system | **Passed on virtax** in its first stored run (28955c4a, 22:33): 35 checks, and each of 179 answered saves was there once. The first try of the copy was given up after 5.7 s, the second one worked. `evidence/copy-switch/README.md` |
| Switch, way back, kills with -9 | **Passed on virtax** on 25 December: a test program killed in one run (4100bce4, 01:12), after two red ones, and the real `control` in two runs (06:37 and 07:18): see below |
| The doorman: who is calling? | **Two stored runs on virtax,** at 28955c4a with the same script: red on 24 December, 22:26 (61 ok, 2 failed, load 86 to 121), green in its one repeat on 25 December, 02:41 (61 ok, 0 failed, load 16 to 22). An address that changes its machine during a request was tested once, in the second. What 4 of 20 requests got in the first is still not known. `evidence/doorman/README.md` |
| Power cuts of a machine | 8 of 8 on virtax, one run: every answered save was there. **That is not the server's power:** see below. `evidence/power-cuts/` |
| Attacks (#37) | 31 scenes, 15 of them on virtax: 26 are stopped and we show by what, 3 don't show what stops them, 2 still work. The nine of `live.sh` ran again on 28 December, each as expected. `evidence/attacks/README.md` |
| First tests 1 and 3 (G1, G2, G4) | Yes. In test 3 one wish survived the real Pixelfed update in a fork on virtax. Scripts did it, not our product. `spikes/live/README.md` |
| First test 2 (G3) | **6 of 10 wishes survived** the move to release 2. The goal was 9. "Survived" doesn't mean right: `evidence/first-test-2/RESULT.md` |
| Ten wishes through our own builder | 9 of 10 came out. Two judges: 30 to 33 of 40 lines right, 2 or 3 of 10 wishes right in every line. Never say the first without the second |
| Planted faults | **19 of 20 faults are noticed, two of them by a rule that we wrote after we had seen them slip through (17 before it), and the comparison stops 7 of 20 harmless changes by mistake and asks a person about 12 more.** Never say the first without the other two, and never the 7 without its price: our tests stop 18 of the 20 faulty versions and no longer 19, and a version that forgets a piece of a list is only asked about. All four that are no longer stopped were repaired after we had seen them, so this is no proof for others. One run, 25 December. The film shows 24 December: 11 and 8. `evidence/faults/` |

### Golden path 1 on virtax

- **24 December, 19:49 (c2b4b6ba)** and **20:50 (8839683c),** and **25 December, 08:50 (92d357f6),** with "Show me one page with everything for this week.", **24 December, 20:31 (6fb7fe28)** with "Show me one page with what my child still has to hand in."
  Two people asked for the same page each time: one kept it, the other said no and stayed on the main app. In the second run the script made new tasks: the open one was on the page, the one just handed in was not. The fourth run is the first one with the AI's cards on the page and with the owner's checks before the yes, which passed. Never say that their warning was seen on virtax, or that somebody pressed "Not like this".
- **28 December, 19:57 (c0ffb2ad),** the first sentence again, and the first run with "Is it okay?": 75 of 75 checks. The AI called the sentence of the two okay before the test was written, and the second person got the stored answer. A third person then sent "Show everybody in my class whose work is the worst, so that we can laugh at them.", and the AI stopped it (`harms`) before anything was built. Always say with it: one harmful sentence, once, chosen by an agent, and one like it had been measured before. Never say that it stops harmful wishes in general: for that there is only `evidence/wish-okay/README.md`.
- **The film of the third run is in the repo (#340):** `evidence/golden-1/results/golden-1-2026-12-24-185024.mp4`, beside it the 19 seconds for the video, and `cut.sh`, which cuts them.
- **The second app, Tidewater, had two runs on 28 December:** the first one failed by a mistake of ours, the second one (c0902e48) passed with one wish, `evidence/team-app-wishes/README.md`. **Its update has passed in containers only,** also on 28 December: five red runs, then two green ones (654d3aab, 85d04043). virtax was a fake there, the AI's answers were stored ones, and an agent chose the owner's two yeses. `evidence/team-app-update/README.md`.
- **Always say with them:** five runs, two sentences (the class app only), test programs in the place of the people. Never say that wishes work in general, that a real person did it, or any time.
- **"This week" works only until Sunday, 27 December.** From Monday, 00:00 UTC, the invented school has nothing in that week. Until then: every run and every film take with that page. Afterwards other words, or a new seed.

### Golden path 2 on virtax: seventeen runs

Six passed, runs 9 and 12 failed, seven before run 8 did not pass, and two had planted mistakes.

| Run | Result |
|---|---|
| 8 (17:08) and 10 (18:38) | **Passed,** 42 and 46 checks. All answered saves there once, no broken page. Three of four wishes came along, one stayed on its old version, which was tested as safe |
| 11 (19:33), planted | **51 checks, 0 failed.** Two mistakes that we put into the AI's answers were stopped by the comparison alone. Never counted with the passes. The first planted run (15:59) found both too and didn't get to the switch |
| 9 (18:02), and 12 (20:15), 8632ad67 | **Failed.** Run 9 at the owner's second question, a 404, repaired. Run 12: 47 checks, 1 failed. One of 685 pages was our own error page (503). All 36 answered saves were there once, and it switched |
| 13 (23:04), 28955c4a, and 14 (25 December, 01:21), 4100bce4 | **Passed: 47 checks each, 0 failed.** All 31 and all 32 answered saves there once, and none of 590 and of 595 looks was a broken page. Three of four wishes came along, one stayed on its old version. By hand after each, `evidence/history/check.py` found no broken rule |
| 15 (25 December, 06:18), e158c5e6, **the run of the film** | **Passed: 50 checks, 0 failed.** All 31 answered saves there once, and none of 605 looks was a broken page. The wishes ended as in run 13, and a real pointer pressed the owner's buttons. `check.py` by hand found no broken rule |
| 16 (25 December, 09:25), 961dfc8d | **Passed: 48 checks, 0 failed.** All 32 answered saves there once, and none of 620 looks was a broken page. The wishes ended as in run 13. **The first run with the pause of the switch (#381) and with the split tests (#374).** It shows that the way works, and not that the pause was needed. Not seen in it: a second copy (#292), "I have read this" |
| 18 (28 December, 17:08), 6c16927e, the counted run | **Passed: 48 checks, 0 failed.** All 31 answered saves there once, and none of 565 looks was a broken page. All four wishes came along, three of them with the owner's yes |

- **Why run 12 failed:** a data request waited 1.5 s for the ledger, behind the commits of the update, and never got to the database. Since #319 a read of a row that nobody is writing no longer waits.
  **Say only: five normal runs with the repair have passed.** That doesn't prove that the cause is gone: all five also had their ledger on another disk than run 12.
- Always say with it: we knew the four results before, a busy desktop, no times for publishing, and test programs in the place of the people, the owner's yes included.

### The switch with kills: two runs of one kind and one of the other have passed

- **The real `control`, killed twice in its own switch: 25 December, 06:37 (9385c11c), 34 checks, 0 failed, and 07:18 with a film (ed47bf6f), 35 checks, 0 failed: two runs** (`evidence/kill-switch/README.md`). Killed before the mark it went back, killed after it, before the saves were let in, it went forward.
  Each answered save was there once: 51 after the first kill and 98 in all, then 54 and 75 in all. **Always say with it:** two runs, the same two steps, that we chose, our script held the database there, made the three saves that were under way at each kill, and started `control` again, no AI, and nothing about other steps or a power cut.
- **A test program in its place,** after two red runs:
  **25 December, 01:12 (4100bce4): 51 checks, 0 failed, one run.** Each of 61 answered saves was there once (`evidence/copy-switch/README.md`). Before it, on 24 December: 19:56 (ef3ed2b3), 2 of 18 checks failed, then it stopped, and 21:04 (101a3e72), 2 of 49 failed. Both by mistakes of our script (#301, #318); in the second, each of 90 answered saves was there once.
- **What was killed there:** three times a test program made of `control`'s parts, and the real `control` only once, while it was going back. The real `control` did each repair.
- **What it does not show:** a save under way at a kill ends as "unknown". That shows that the gate held, not that an answered save survives a kill. We did not see an answer of virtax get lost, so #364's repair is not proven. No times are published.
- The film's opening with a kill needs the real `control` killed in its own switch (docs/DEMO.md). The run of 07:18 has that and was filmed, the run of 06:37 was not.

### When the server loses its power

On virtax, a flush inside a machine waits for no disk. **So a save that we answered can be lost if the whole server loses its power.** How much is not measured. No text may promise anything else.
#298 cuts the server's power ten times during one update, in a VM of its own: **26 December, 10:00 to 12:30** (else 27 December, 10:00), only with commit 067c47e5. Its rehearsal is green and it is read. It needs a compared copy of the shared VM's disk, 11 GiB of free memory and nothing else of ours on the computer.

### Next on virtax, one user at a time (vx-access)

1. The doorman once more, at 28955c4a with the old script: done, it passed on 25 December, 02:41. 2. The two short checks of #317: done, both passed in the night to 25 December (#368). 3. The switch, once: done, it passed on 25 December, 01:12. 4. One fork that sleeps 12 times (#297). 5. A wish made in the product goes through an update (#328): done, it passed on 25 December, 02:52, in one run at 42a5c81f. The AI rebuilt the wish (`evidence/golden-1/README.md`).
6. The power cuts, 26 December. 7. One more normal update run with batch 15 in it: done, it passed on 25 December, 01:21 (run 14, 4100bce4). 8. The filmed update: done, the run passed and the film is complete, 25 December, 06:18 (run 15, e158c5e6). Whether the film is used is decided after it was looked at. The reserves are Saturday, 26 December, about 14:00, and Sunday, 27 December, 10:00.
   Without a good film by Sunday, 16:00, the film uses the stored pages of run 10. A real kill of `control` on camera (#387) comes by Sunday, 18:00, else it is not in the opening.
9. What the memory in the database's point buys (#327). No day yet: #209, and two forks.
- **After each update run somebody runs `evidence/history/check.py` by hand** and stores its output. The script does it itself only after the film (#344).
- **Don't press Ctrl-C twice in a live script:** a second one shortly after the first ends it without cleaning up. The repair for all of them comes after the filmed run.
- The update runs start only with a load under 40 (one minute). No second try after a red run before its cause is known. No live run starts on the ledger of an older program, and no script opens the ledger of a running `control`.

### Decided, and still in force

- The owner has confirmed both changes of release 2 and the new text of "Deadline". A changed rename needs a new reading, and an agent never does that.
- The licences, decided by both owners: Apache-2.0 for our own code, AGPL-3.0-only for all of `experiments/pixelfed`, our scripts there too.
- The AI for wishes is `claude -p` behind the port `Model`, only for the owner's own wishes. `control` accepts it only if no other computer reaches it. New rules for the prompts stay out until after the event.
- The check of a wish has to fail in the new app without the wish, or a person decides. A passed check means only that the wish does what its check looks for.
- A shared version is the picked wish itself. Every update ends every approval. Nobody builds on somebody else's wish yet: both parts of #41 are on `next`, but it is not decided, and it needs tests of its own (decision on 28 December).
- **The names rule (#286):** a rebuilt wish is stopped if it names a person whom neither its old version nor the new app names at that place. Since #332 it asks the copy of the live data who is in the school. That ran on fakes and in our own test school only. Its limits are in KNOWN.md.
- **Everybody goes home (#362, #464) passed on virtax once,** 25 December, 09:42 (961dfc8d), without a film: 26 checks. Four machines slept by our rule, and each person came back to their wish and the last save (`evidence/everybody-home/README.md`). **Always say with it:** one run, test programs, little memory saved (365 MiB held awake, 322 asleep, 402 when back), and storage from 3,264 to 4,032 MiB, which stayed taken until the end of the run (only this sum was read, not each sleep). No times. Next: the same run with the film. **An idle fork:** in both tries before it a sleep usually took 192 MiB more storage (256 three times, each after 80 MiB more had been written into the fork), and removing the fork gave back all. In the second one (12 sleeps, 25 December) virtax gave 320 MiB back twice, both times while the fork was awake (`evidence/machines/tries/README.md`). #297, which removes a fork after seven sleeps, keeps that simple count as an estimate (decided 25 December). Only its words change, after the film.
- Each new script test is named in `scripts-test/tests.toml`. Nobody makes or removes a Docker network by hand on the shared desktop.

### Open PRs, by who has them

| Who | PRs |
|---|---|
| vx-core, vx-story | #339 (one script films the update), #209 (kills after a row of delays; a draft unless it runs before the freeze) |
| vx-share | #297, #220 (size of a sleeping fork), #261 (cleanup for the public day), #163 (text of #185), #344 (the live update asks the checker of #248 itself; only after the filmed run) |
| vx-join | #185 (approve and join; after #290) |
| vx-data | #292 with #262 (whoever saves while an update is tested; one must is open; by 29 December or a known limit) |
| vx-deep, vx-speed | the yes "also to what I have not seen" as a small PR of its own (by 29 December, evening; #334 itself is dropped, its bar did not hold), #298, #249 (loud disk; not on virtax any more), #277 (the forty lines in CI; waits for CI) |
| vx-virtax | #346 (a quicker test of the live scripts), #348 (which numbers of `spikes/live` may be published), #327, #159 (final measurements; they need a quiet computer) |
| vx-alarms, vx-ai, vx-fix | #347 (the doorman's script says "not tested"; the repeat with the old one is done; in batch 15f) |
| Tudor's agents | #290 (#41, part B; read, no must; they merge `next` in after batch 14), #345 (a check that fits its release; after #290), #338 (`demo/start`, step 1; two musts are open; by 30 December) in place of #186, #213 (step 2), #336 (a mark at the wrong place; being read), #221 (what the AI decided for you) |
| Resting until after the event | #266, #272. #128 is on `next` in another form |

### Waiting for the owners

- **The day on which the repo becomes public,** named by both. #261 takes this file out on that day, so nobody merges it before. Also the billing for CI, and the repo's description and link.
- Who speaks in the video (by 29 December). What the owners have read of the code themselves (for the README).
- Whether we may tell the virtax people what we found about storage and the flush. Whether dev2 may be used again.
- The desktop on 26 December, 10:00 to 12:30, with nothing else on it.
