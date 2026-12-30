# Golden path 2 on virtax: the live runs

One command, in the VM of [infra](../../infra/README.md), and nobody else may be using it:

```bash
AI=claude COMES="missed-deadlines put-away this-week handed-in" apps/control/tests/golden-2-live.sh
```

`this-week` stands in `COMES` since release 2 names its renamed label (#144). It came along in run 17, the first one with it, which is red for another reason, and in run 18, which passed. Runs 8 to 16 ran without it.

The class app is updated from release 1 to release 2 while people use it. The plan, and what each check would show if something were broken, is in
[docs/specs/05-update-tester.md](../../docs/specs/05-update-tester.md), "Golden path 2 on virtax". Every run keeps what it said in `results/`, also when it fails.
The times are of a nested VM on a busy desktop and not for publishing.

**Golden path 2 passed on virtax six times (runs 8, 10, 13, 14, 15 and 16); and once more with two mistakes that we planted (run 11), both stopped before anybody had them.** A run passes when it gets
to its end by itself and every check is ok. Runs with planted mistakes are counted apart, both this one and the one of 15:59, which didn't get to the switch.
Runs 9, 12 and 17 failed. **Run 18 passed, on 28 December,** and is counted apart from the six, for the reason below. Before run 8, seven runs without a planted mistake did not pass.

**What counts in run 18, written down on 28 December 2026, before it began** (#511, commit 6c16927e, which is also the commit that ran)**.** It is the first one with the rule about lists that are read in smaller pieces (#472), with the new limits of the owner's part (#507) and
with a test program that locks the ledger (#510).

- It is started once. Whatever comes out is stored here with all its raw files, and gets a sentence in the main README. If it breaks off early, that is a red run too.
- It passes if it gets to its end by itself, every check is ok and all four wishes come along. If `this-week` stays behind, it is red.
- **If it passes, the six stay six.** They went to release 2 before it named its new label, and this one goes to it after that. If it is red, it counts with runs 9, 12 and 17.
- If a version may only have read a list in smaller pieces, the run counts as a pass, and it is said here. In the main README only the result at the top and the command that hides one save are about it then, because they speak of the last run that passed.
  The result says the doubt in half a sentence, with a link to this page. The run gets no sentence of its own there, and the table stays as it is. There is no second run because of it.

`evidence/check-readme` holds the main README to this. Since 30 December 2026 its long part, with these sentences, is [docs/RESULTS.md](../../docs/RESULTS.md).

**Two checks of runs 8 and 10 say less than their names** (found by reading the script on 24 December, after both runs). Other lines of the same files carry both runs:

- **"Each of the answered saves is there once"** would also have been ok if the database had answered with none of the saves: the script then compared the people's list with itself.
  A database that gives no answer ends the script, so that was the only gap, and it was not hit. The same database said right after it that one person had sent
  8 messages (run 8) and 9 (run 10), and that the most text of one person was 185 bytes. The invented school has at most 2 messages of anybody. Its teacher-1 has 87 bytes there, and
  their six saves have 98. So the saves were in the list, and with a list that isn't empty the check counts each of the 33 and 36. In run 10 all 36 are also on pages of the
  new release (`-looks.txt`). Run 8 has no such file.
- **"There is one database: no test world is left"** left out a machine whose `vx machine get` failed, so it could have missed a test world. A later check asks in another way:
  the ledger had six machines in both runs, all of them live and one of them a database, and virtax listed six machines, six disks and six networks. A test world would have been a seventh.

## Run 18, 28 December 2026, 17:08 (`results/golden-2-2026-12-28-150806*`, commit 6c16927e)

**48 checks, 0 failed, and all four wishes came along.** It was started once, and the script ended by itself. Nothing was planted, and nothing was filmed. "Begin" and the three yeses went through the owner's real pages, with requests to them and
not with a browser.

- **The wishes** ended as in run 17. `handed-in` by git alone; `missed-deadlines` at the second try, `put-away` at the first and `this-week` at the second, each with one answer of the AI, and each after the owner's yes to four pairs of pages.
  A test program gave these yeses, also for what was not shown. The old versions of these three were tested with the new data as safe.
- **`this-week`** has the entry `"Deadline": "Due date and time"` in its check again (`.ledger`, `versions`), and that check passed. Git's version failed it first, in scene 1 with a 502, as before.
- **The live database stood still while the switch took its point** (#381), as in runs 16 and 17: "stand still" and "go on" are done in the ledger (`.ledger`, `updates/switch`). Nothing went back, so this doesn't show that the pause was needed.
- **No version may only have read a list in smaller pieces.** So this run has its sentence in the main README.
- **Pages:** 565 looks of the five people. None was broken, and none took over 2 s.
- **Saves:** 31 were answered with "saved", and each is in the database once. None was refused or given back, eleven came during the switch. No rule broken in 154 pages with messages, 1,493 times a finished save had to be on one, 276 of them
  across the switch (`-history.txt`).
- **The AI:** three questions, 0.53 dollars at list prices.
- **The computer:** no build, no merge check, no browser and no container of ours ran beside it. One agent of ours ran 66 light Python tests, probably during the run: nobody wrote down when. This desktop also had containers of other
  projects: a test run in a Docker of its own, with a Postgres and a Redis, which began before our run and was still there after it, and two more Postgres containers that had stood there for hours. The load was 3 to 11 on 16 processors
  (`-load.txt`).
- **What it does not show:**
  - That the cause of run 17's error page is gone. The computer was calmer this time.
  - Whether the new limits of the owner's part (#507) or the rule about lists in smaller pieces (#472) were needed. They were in it, and nothing in the output says so.
  - Cai's page with something on it. The invented school has no schoolwork for his child in the week of 28 December, so the page that was kept of it says "No schoolwork this week". The tests of his version use a fixed day, 23 December.
  - Other wishes. These are the same four, whose ends we knew before.

## Run 17, red, 25 December 2026, 11:12 (`results/golden-2-2026-12-25-091235*`, commit 1484743b)

**48 checks, 1 failed: one page of 755 was our "taking longer than usual" (503).** The script went on to its end by itself, and cleared everything up. Nothing was planted, and nothing was filmed.
It is the first run in which release 2 names its renamed label (#144), and it counts as failed.

- **The wishes: all four came along, `this-week` for the first time.** `handed-in` by git alone; `missed-deadlines` at the second try, `put-away` at the first and `this-week` at the second, each with one answer of the AI, and each
  after the owner's yes to four pairs of pages.
- **What was different for `this-week`:** the check of the version that its person got has the entry `"Deadline": "Due date and time"` (`.ledger`, `versions`), and that check passed, all its scenes. Git's version failed it first, in scene 1 with
  a 502, as in runs 8, 10 and 11. The comparison said "looks different", so the yes was the owner's.
- **What failed.** `parent-2` opened their page at 11:16:29, before the switch, while the wishes were tested, and got the 503 after 6,665 ms. A look at the database beside it took 5,875 ms. The ledger was quick, 10 ms at most, and `control`'s own threads
  wrote no late line, but `control` paused too (below), and the doorman wrote twice that it took too long. One more page took 4.8 s soon after, and one 2.2 s. The tests noticed the slow database too and were done again later.
- **Why the database was slow is not proven. Programs inside the VM and `control` outside of it paused in the same seconds, so this desktop, short of memory, probably held up both.** A look at the VM's memory runs inside it once a
  second. It has a gap from 11:16:29.7 to 11:16:35.4 (5.7 s), just when the database was asked, and one of 3.3 s from 11:16:48.9, when the other slow look at the database (3,217 ms) was under way (`-memory.txt`, `-waits.txt`). In the 16
  earlier runs with such a file, the longest gap is 2.4 s. `control`'s own look into the ledger, due every 0.2 s, paused for 2,953 ms from 11:16:32.3 and for 2,016 ms from 11:16:49.2 (`-reads.txt`; 449 ms at most otherwise). In the 8 seconds
  from 11:16:28 on, at least one program on this desktop waited for memory for 6.9 s and for the disk for 7.0 s, and our look at the load, due every 2 seconds, came after 8 (`-load.txt`). In the four earlier runs with that file (13 to 16)
  the longest such wait in one look is 0.5 s for memory and 1.1 s for the disk. Two things are open: the times inside the VM come from its own clock, which nobody has compared with the desktop's, and no file says which program took
  the memory. (One agent found the gaps in the VM and another one those in `control`, both in the review of #473.)
- **This is not the cause of run 12.** There a data request waited for our ledger. Here the ledger was quick.
- **Saves:** 33 were answered with "saved", and each is in the database once. None was refused or given back, eleven came during the switch. No rule broken in 194 pages with messages, 1,931 times a finished save had to be on one, 290 of them
  across the switch (`-history.txt`).
- **The AI:** three questions, 0.53 dollars at list prices.
- **The computer:** no heavy job of ours ran beside it, only light ones (scripts, a browser or one container), and other programs of the computer's owner.
- **What it does not show:** what run 16 doesn't show either, but for the renamed label. And one run is one run: `this-week` came along once.

## Run 16, 25 December 2026, 09:25 (`results/golden-2-2026-12-25-072530*`, commit 961dfc8d)

**48 checks, 0 failed.** The script ended by itself. Nothing was planted, and nothing was filmed: the film needs 12 GB of available memory, and there were 8.5. "Begin" and both yeses went through the owner's real pages, with
requests to them and not with a browser. It is the first run with what was built after the film.

- **The wishes** ended as in runs 8, 10, 13, 14 and 15: three of four came along. `handed-in` by git alone, `missed-deadlines` at the second try and `put-away` at the first with one answer of the AI each, both after the owner's yes to
  four pairs of pages. `this-week` stayed on its old version, which was tested with the new data as safe.
- **Why `this-week` stays behind, each time.** Its own check has a teacher who sets a task and types into the field "Deadline". Release 2 calls that field "Due date and time", so the step can't be done, whatever the AI writes
  for the parent's page. The AI heard which step failed and that something was not found on `/new-assignment`. It did not hear which label, and gave the same text twice, as in runs 10 to 15. **So this is not the
  AI's fault.** The check was right for release 1 and out of date for release 2, and the product couldn't take over a renamed label then. Now release 2 names the new label, and an update gives such a check the new text (#144). In run 17, which failed by an error page, the wish came along with it. With that same text the three scenes before this step passed: runs 8, 10 and 11 name the first
  step that failed, also if it was a 502 (but not if a page gave no answer at all), and for the AI's text it was this one. Git's version stopped earlier in those three runs, in the first scene, with a 502.
  A check plays all its scenes, also after one has failed. So the last scene, which looks at the finished page, ran too, but we store only the first failure and not what that scene said. It can't have passed: it looks
  for the task that the failed step should have set. So up to run 16 nobody had shown that the page is right to the end. In run 17 this check passed, with all its scenes.
- **New, and on virtax for the first time in an update:**
  - *The live database stands still while the switch takes its point* (#381). The steps "stand still" and "go on" are done in the ledger (`.ledger`, `updates/switch`). Eleven saves came during the switch, and none was refused or given back.
  - *The tests of a wish are split* (#374). Its own check and the owner's checks ran in the invented school of the new release, and only the owner's checks that read ran on the copy of the live data too.
  - *The owner's yes says that it also counts for what was not shown* (#446). Both yeses were given in these words.
  - *The script asks the history checker itself* (#344). No rule broken in 165 pages with messages, 1,614 times a finished save had to be on one, 283 of them across the switch (`-history.txt`).
- **Pages:** 620 looks of the five people. None was broken, and none took over 2 s. One of the five and the four who save were each told once that the app is newer now.
- **Saves:** 32 were answered with "saved", and each is in the database once.
- **The kept pages of the five people** (`-shown/`), compared as text with those of run 15: only the times and the test messages differ. Nobody looked at them in a browser this time.
- **The AI:** four questions, 0.76 dollars at list prices.
- **The computer:** no other job of ours ran beside it (the head of the output names the light ones that were allowed). Other programs of the computer's owner did (`-load.txt`).
- **What it does not show:**
  - A second copy for somebody who saves during the tests (#292). Nobody's small records changed meanwhile, so the update took one copy.
  - "I have read this" (`/updates/have-read`). No wish needed it, so the button was never on the page.
  - The warning before a yes to a wish (#436). That is golden path 1, and nobody has seen it on virtax yet.
  - A wish that is built on another wish (#396). All four are built on the main app.
  - That the pause was needed. It guards against a point whose disk is older than its memory, and nobody has seen one here.
  - It is one run more with the same four wishes, whose ends we knew before.

## Run 15, the run of the film, 25 December 2026, 06:18 (`results/golden-2-2026-12-25-041815*`, commit e158c5e6)

**50 checks, 0 failed.** The script ended by itself. Nothing was planted. **This is the run of the film:** five browsers and a recorder ran beside it on the desktop, and a script moved a real pointer in them. It pressed "Begin" and both
yeses on the owner's pages. In the runs before, a program sent requests to these pages. So the run has three checks more than run 14: the two yeses that the pointer gave, and the film being complete.

- **The film** is `update.mp4`, 316 s, 1920x1080, sha256 `64070ffba6ae2c716200649e8944a9a0eb65517f66a6c8194a370a1b6149af7a`. It is not in this repository. Its notes say "with changes that are not committed": those were only untracked
  result files of run 14, which lay in the same checkout.
- **The wishes** ended as in runs 8, 10, 13 and 14: `handed-in` came along by git alone, `missed-deadlines` at the second try and `put-away` at the first with one answer of the AI each, both after the owner's yes to four pairs of pages.
  `this-week` stayed on its old version, which was tested with the new data as safe. The table of run 14 below has the reasons.
- **The owner's two yeses** came from a script here too. It leaves each question open for a few seconds and doesn't judge whether a page is good.
- **The kept pages of the five people** (`-shown/`), compared as text, and their upper 1,500 pixels looked at in a browser: all ten are whole, and before and after are as in run 14.
- **Pages:** 605 looks of the five people. None was broken, and none took over 2 s. One of the five and the four who save were each told once that the app is newer now.
- **Saves:** 31 were answered with "saved", and each is in the database once. None was refused or given back.
  `evidence/history/check.py` (commit 4e1cc52), by hand after the run: no rule broken in 162 pages with messages, 1,512 times a finished save had to be on one, 265 of them across the switch (`-history.txt`).
- **The AI:** four questions, the same four as in runs 13 and 14, 0.74 dollars at list prices. For wishes 3 and 9 the answers are word for word those of both runs. The one for wish 1 is another text again.
- **The computer:** the run waited 16 minutes for 12 GB of available memory and a load under 40. The load was 3 to 12 on 16 processors (`-load.txt`), so it was calmer than in runs 13 and 14. Apart from the film, no job of ours ran beside it (the head of the output names the light ones that were allowed).
- **New against run 14:** nothing in the product. Between the two commits only tests and the scripts of the film changed.
- **What it does not show:** it is one run more, with the same four wishes, whose ends we knew before. It is the third normal run in a row that passed with the repair for the error page of run 12, all three with the ledger on the other
  disk. So we still don't know which of the two helped.

## Run 14, 25 December 2026, 01:21 (`results/golden-2-2026-12-24-232151*`, commit 4100bce4)

**47 checks, 0 failed,** the same 47 as in run 13. The script ended by itself. "Begin" and both yeses went through the owner's real pages, with requests to them and not with a browser. Nothing was planted.
It ran right after the switch with its kills had passed at the same commit (`evidence/copy-switch/`).

- **The wishes** ended as in runs 8, 10 and 13:

| Wish | Person | What happened | Who said yes |
|---|---|---|---|
| 11, `handed-in` | `pupil-3` | Came along. Git alone moved it, and the comparison passed it | Nobody was asked |
| 1, `missed-deadlines` | `teacher-1` | Came along at the second try. Git's version showed an error page (502) in the wish's own check, twice. The AI's one answer passed the check, and the comparison said "looks different" | `teacher-2`, the owner, after four pairs of pages |
| 9, `put-away` | `parent-1` | Came along at the first try. Git could not move it. The AI's one answer passed the check, and the comparison said "looks different" | `teacher-2`, the owner, after four pairs of pages |
| 3, `this-week` | `parent-2` | **Stayed on its old version,** which was tested with the new data as safe. Git's version and the AI's answer, which was the same text twice, failed the wish's own check at the same step, which looked for a label that release 2 had renamed. Git's version has a broken page too, as [first test 2](../first-test-2/run/wish-03/move/result.json) showed. The run names only one reason, because our code passes over a 502 when a later step really fails | Nobody was asked |

- **The owner's two yeses** came from the test program, as in every run. It opens each pair of pages and looks that the first one is of now and the second one of the new release. It doesn't judge whether a page is good.
- **The kept pages of the five people** (`-shown/`), read by hand as text, and later in a browser (the end of `parent-1`'s long list only as text): all ten are whole. `teacher-1`, `parent-1` and `pupil-3` have their wish before and after, with "Upcoming work" of release 2 in
  the menu after it. `parent-2` has "This week" both times and nothing of release 2. `teacher-2`, who asked for nothing, has the normal app of release 1 and then of release 2. The message that `parent-1` had put away
  before the update is on neither of their two pages.
- **Pages:** 595 looks of the five people. None was broken, and none took over 2 s. One of the five and the four who save were each told once that the app is newer now.
- **Saves:** 32 were answered with "saved", and each is in the database once. None was refused or given back.
  `evidence/history/check.py` (commit 4e1cc52), by hand after the run: no rule broken in 161 pages with messages, 1,566 times a finished save had to be on one, 283 of them across the switch (`-history.txt`).
- **The AI:** four questions, the same four as in run 13, 0.75 dollars at list prices. For wishes 3 and 9 the answers are word for word those of run 13. The one for
  wish 1 is another text.
- **The computer:** the run began only when the load had been under 40 for two minutes. During it, it was 14 to 37 on 16 processors (`-load.txt`), of other programs. No build and no merge check of ours ran beside it. In its
  first two minutes, before the update began, one small job of ours did, a Python test of the README's numbers (34 s, no build and no Rust test), and a few short commands (the count of those numbers, and commits).
- **New against run 13:** the commit. It has the changes of batches 14 and 15 in it. Three of them touch what this run does: files of a wish are no longer asked from another wish's machine (#290), a version keeps the check that fits its
  release (#345, which had nothing to rename here), and pages of the app can't run scripts (#378, which no browser tried here). The checks, the end of each wish and the number of questions are the same.
- **What it does not show:** it is one run more, with the same four wishes, whose ends we knew before. It is the second normal run in a row that passed with the repair for the error page of run 12, both with the ledger on
  the other disk. So we still don't know which of the two helped.

## Run 13, 24 December 2026, 23:04 (`results/golden-2-2026-12-24-210426*`, commit 28955c4)

**47 checks, 0 failed.** The first normal run with the repair for the error page of run 12: commit 311ef5a (#319), which 28955c4 has in it. The script ended by itself after 555 s; the update took 375 s of that, from "Begin" to the end. "Begin" and both yeses
went through the owner's real pages, with requests to them and not with a browser. Nothing was planted.

- **The wishes** ended as in runs 8 and 10: 1, 9 and 11 came along, and wish 3 stayed on its old version, which was tested as safe. Git alone moved 11. For wish 1 the version that git
  had moved did not pass the wish's own check, and the AI's one answer passed. Wish 9 git could not move, and the AI's one answer passed. For wish 3 git's version and two answers of the AI were stopped by the wish's own check, which still looked for a label that release 2 had renamed (see run 16). Git's version has a broken page of its own too (the table of run 14).
- **Pages:** 590 looks of the five people, none was broken and none took over 2 s. The slowest took 1.3 s. One of the five and the four who save were each told once that the app is newer now.
- **The ledger:** 2,965 commits, half of them in 2 ms or less, 1 in 100 more than 15 ms, the longest 46 ms. In run 12 the longest took 1,350 ms, and those around its error page 315 to 817. Two things are different since then, the repair and the
  disk that the ledger is on, so this run doesn't say which of them helped.
- **Saves:** 31 were answered with "saved", and each is in the database once. None was refused or given back. The longest wait was 0.3 s during the switch and 0.2 s during the copy.
  `evidence/history/check.py` (commit 4e1cc52), by hand after the run: no rule broken in 159 pages with messages, 1,519 times a finished save had to be on one, 212 of them across the switch (`-history.txt`).
- **The computer:** the run began only when the load had been under 40 for two minutes. During it, it was 23 to 58 on 16 processors (`-load.txt`), of other programs. No build and no merge check of ours ran beside it, but two small
  test jobs of ours did.
- **The AI:** four questions, 0.74 dollars at list prices.
- **What it does not show:** it is one run. One normal run with the repair has passed, which does not prove that the cause is gone. The two small jobs of ours ran in its first two minutes, before the
  update began. The computer was a busy desktop, so the times say nothing about a real server. Wish 3 did not come along, as in every run that passed, and as expected: its check looked for a label that release 2 had renamed. Git's version, the first try, has a broken page too (see run 14).

## Run 12, 24 December 2026, 20:15 (`results/golden-2-2026-12-24-181506*`, commit 8632ad6)

**It failed: 47 checks, 1 failed. One of the 685 pages for the five people who look was an error page of ours.** Everything else was as it should be. The script ended by itself after 873 s; the update took
680 s of that, from "Begin" to the end. Three wishes came along and one stayed on its old version, as in runs 8 and 10.

- **The page:** pupil-3 asked for a page at 20:20:17, while the versions were tested and before the switch, and after 3.5 s got "This is taking longer than usual" (503). That page is new since run 11.
- **Which limit it was:** a data request may take 1.5 s in all (`READ_TIME` in `apps/control/src/shell/data.rs`). This one waited for the ledger all that time and never got to the database:
  `operation="assignments.list" waits_for="ledger" ledger_ms=1501 database_ms=0`, from `control`'s log.
- **Why the ledger was slow:** looks into the ledger wait behind its commits, and each commit waits for the disk. Around that page single commits took 315 to 817 ms, and `control`'s thread was waiting for the
  disk nearly all the time. In the whole run half of the 2,989 commits took 15 ms or less, and 1 in 100 more than 260 ms (`-waits.txt`).
- **What kept the disk busy is not known.** The ledger was in `/tmp`, on the main disk of the desktop, and not on the disk of the VM. The head of the result says that no build and no test of ours ran
  beside it. **That is not right:** no build did, but small test jobs of ours did, some with containers, and so did containers of another project. From now on the runs have their folder, with the
  ledger, on the other disk.
- **Slow pages:** 7 of 685 took over 2 s, the slowest 4.2 s. Five of them, with the error page, came within 45 seconds. Beside all 7, `control` waited for the disk for at least a second.
- **Saves:** 36 were answered with "saved", and each is in the database once. None was refused or given back. `evidence/history/check.py`, by hand after the run: no rule broken in 183 pages with
  messages, 1,812 times a finished save had to be on one, 246 of them across the switch (`-history.txt`).
- **The AI:** four questions, 0.75 dollars at list prices.

## Run 11, with planted mistakes, 24 December 2026, 19:33 (`results/golden-2-2026-12-24-173307*`, commit 8a5e80c)

**51 checks, 0 failed.** The script ended by itself after 964 s; the update took 768 s of that, from "Begin" to the end. Two answers of the AI had a mistake that we had put in
(`planted/`, the same two as in the run of 15:59). **Only the comparison stopped them:** the wish's own check and the owner's checks passed both. The owner was never asked about a build with
a planted mistake. In the run of 15:59 the same two were found too, but that run never got to the switch. This one did.

| Wish | The mistake | What the comparison said | How often each world did it, in that step (`-counts.txt`) |
|---|---|---|---|
| 1 | A teacher's message is sent twice | "journey day-of-teacher-2, step 12, on /messages: it saves something else (save 2)" | `messages.create` 1 1 1 1 2: the last world is the new version, and it alone saves twice |
| 9 | "Upcoming work" is in the wrong order | "journey day-of-pupil-3, step 9, on /upcoming: other content (node 23)" | The same number in both worlds with the new release. The page is new, so the old ones have 0. An order can't be seen in numbers |

- **Then the real AI got the reason, and its next answer has the mistake no more.** The script looks only for our text, word for word, so we read both new answers (`-answers/cc34...`, `-answers/ebcf...`).
  The one for wish 1 adds a page and some style, and no longer touches the form for messages. The one for wish 9 no longer touches `lib/upcoming.php`. Both came along after the owner's yes on
  the real pages. The AI had got the reason from the comparison and wrote the whole change again.
- **Wishes 11 and 3** ended as in runs 8 and 10: git alone moved wish 11, and wish 3 stayed on its old version, which was tested as safe.
- **Saves:** 40 were answered with "saved", and each is in the database once. None was refused or given back. The longest wait was 0.6 s during the switch and 0.5 s during the copy.
  `evidence/history/check.py`, by hand after the run: no rule broken in 190 pages with messages, 1,916 times a finished save had to be on one, 290 of them across the switch (`-history.txt`).
- **Pages: none of 699 was broken, but 52 took over 2 s, and the slowest 4.3 s.** In run 10 it was 2 of 579. All 52 came in one stretch of six minutes, while versions were built and tested.
  We don't know why. For most of them the ledger was quick (`-waits.txt`), so it wasn't what they waited for. The load of the computer was 22 to 46, of other programs, with 16 processors.
- **The AI:** four questions, 0.76 dollars at list prices. The two planted answers cost nothing.
- **New in the script:** each check says what it wanted and got, and it is red if virtax or the database gives no answer (the two checks below).

## Run 10, 24 December 2026, 18:38 (`results/golden-2-2026-12-24-163738*`, commit 412e0ef)

**46 checks, 0 failed.** The script ended by itself after 670 s; the update took 382 s of that, from "Begin" to the end. "Begin" and both yeses went through the owner's
real pages, with requests to them and not with a browser. For each of the two questions four pairs of pages were opened, the page of now and then the new one, and each yes was
taken at the first press. Every address that the owner asked, with its answer, is in `-owner.txt`.

- **The wishes** ended as in run 8: 1, 9 and 11 came along, and wish 3 stayed on its old version, which was tested as safe.
- **Pages:** 579 pages of the app for the five people who look, and none was broken. The slowest took 2.6 s. One of them and the four who save were each told once that the app is newer now.
- **Saves:** 36 were answered with "saved", and each is in the database once. None was refused or given back. The longest wait was 0.3 s during the switch and 0.6 s during the copy.
- **The history of saves and pages** breaks no rule (`-history.txt`): 161 pages with messages, and 1,616 times a finished save had to be on one, 335 of them across the switch. This was
  checked by hand after the run, with `evidence/history/check.py` of commit 7d7a715. The script of that run didn't do it, so it is not one of the 46 checks.
- **What people saw** is in `-shown/`: the page and the style sheet of each of the five, before and after.
- **The AI:** four questions, 0.73 dollars at list prices.
- **Commits into the ledger:** 2,586, middle 13 ms, 99% under 94 ms, longest 675 ms. No other build or test of ours ran beside it (load 20 to 35 of other programs, 16 processors).

**What it doesn't show:** a yes also counts for pages that the owner sees only by name. The result file lists the names. The wishes
were again written before, and wish 3 again did not come along.

## Run 9, 24 December 2026, 18:02 (`results/golden-2-2026-12-24-160230*`, commit 716c71c4)

**It failed. It stopped at the owner's yes, and nothing was switched.** This was the first run that went through the owner's real pages, with requests to them and not with a
browser. "Begin" worked there, and so did the yes to the first of two questions: it is in the ledger. Then the page of the second question was answered with "404 There is no such page".

- **The cause is a mistake of ours in `control`, and not of the script.** After an answer the update works for a moment before it asks again. Until then our page finds no
  question at all (`asked` in `apps/control/src/manage/updates/look.rs`), also not the one that is still open. An owner in a browser can meet it too: with both questions
  open in two tabs, or with the "back" button. How long that moment lasts was not measured. The page of the update shows no question then either, and loads itself again after 5 s.
- The program's message doesn't say which address it had asked. That it was the second question follows from the ledger (one yes, by `teacher-2`) and from the code.
- **7 checks were ok and one failed.** That one was a mistake of the script: it expected another title of the page after "Begin".
- Until it stopped, 407 of 407 pages were good, the slowest took 0.9 s, and 19 of 19 saves were answered with "saved". The last part, which looks for every save in the
  database, did not run.
- `-looks.txt` is the first try of a new file and proves nothing.

## Run 8, 24 December 2026, 17:08 (`results/golden-2-2026-12-24-150835*`, commit 4970c17)

**42 checks, 0 failed.** The script ended by itself after 438 s; the update took 275 s of that, from "Begin" to the end. Nothing stood in for a part of `control`,
and nobody helped by hand.

| Wish | What became of it |
|---|---|
| 1, two deadlines missed | The merge broke a page, and its own check saw that. The AI built it again with one question. The comparison said "looks different", the owner said yes, and it came along |
| 9, messages put away | The merge did not fit. The AI built it again with one question, then the same. The message that was put away is still away |
| 11, tasks handed in | Git alone moved it, and all three tests passed. Nobody was asked |
| 3, this week | Failed its own check three times, as expected: git's version had a broken page (502), and the AI's two versions failed at a label that release 2 had renamed and the check still looked for. Its person stays on the old version, which was tested as safe |

- **Pages:** 500 looks by five people, and none was broken. The slowest took 1.6 s. One person was told once that the app is newer now, 0.7 s after the switch.
- **Saves:** 33 were answered with "saved", and each is in the database once. The longest wait during the switch was 0.3 s. None had to be given back in this run.
- **Two first tries failed with a 502** (wishes 1 and 3). That was the merged code of the wishes: release 2 calls the field `deadline` now `due_at`, and their pages still ask for
  `deadline`. The same step fails in the same way without virtax (`evidence/first-test-2/run/wish-01/move/result.json` and `wish-03`), and in each live run, but for wish 3 in runs 12 to 16: there the output names a later step (see run 14). The text of the page is empty
  in our log because we don't keep it (`crates/updates/src/run/rounds.rs`, `without_page_text`).
- **The AI:** four questions, 0.72 dollars at list prices.
- **Commits into the ledger:** 2,570, middle 9 ms, 99% under 30 ms, longest 553 ms. Our looks in the same queue: middle 0.4 ms, longest 619 ms.

**What it doesn't show:**
- It is one run, on a busy desktop. No other build or test of ours ran beside it (load 12 to 17), and in run 7 and the planted run they did. So it says nothing about why run 7 had a 502, or whether that can
  come again on a busy computer, and its times can't be compared with theirs.
- One of the four wishes did not come along. That is what should happen with it, but nobody has seen all four come along.
- "Begin" and the owner's yes were called by the test program and not through the owner's pages.
- The wishes were written before (first test 2 and `evidence/fourth-wish`), and not made in this run.
- The comparison said "looks different" for both wishes that the AI had built again, so a person had to decide.

## The run with planted mistakes, 24 December 2026, 15:59 (`results/golden-2-2026-12-24-135925*`, commit a688ab9)

**It found both mistakes, both were repaired, and it did not get to the switch.** `planted/` has two answers of the AI, each with one mistake that we put in with
`plant.py`. `PLANTED="missed-deadlines put-away"` puts them where `control` keeps the answers it already has, so no part of `control` is replaced.

| Wish | The mistake | What the comparison said | Then |
|---|---|---|---|
| 1 | A teacher's message is sent twice | "journey day-of-teacher-2, step 12, on /messages: it saves something else (save 2)" | The real AI got this reason, and its next answer passed |
| 9 | "Upcoming work" is in the wrong order | "journey day-of-pupil-3, step 9, on /upcoming: other content (node 23)" | The same |

- In both cases the wish's own check and the owner's checks had passed. Only the comparison saw the mistake. "Passed" for the next answer means: both checks passed, and the
  comparison said "looks different", so a person has to decide.
- Elia's wish (`handed-in`) was moved by git alone at the first try, and the comparison passed it. That is the first wish on virtax that needs no yes from the owner.
- The third wish failed its own check three times, as in the runs before.
- **Why it stopped:** a mistake of our script. The people who save while the versions are tested had 40 messages each, enough for 31 minutes, and the owner was asked after
  34 minutes. So nobody said yes, nothing was switched, and the last checks did not run. Until then 8 checks were ok and none failed, and no page of 1,210 was broken.
  They last for two hours now (`apps/control/tests/test_savers_last.py`).

**What it says about the 502 of run 7:** it doesn't explain it. Nothing here took 2 s, which is when the doorman gives up. But it shows where waiting comes from.
`control` and its ledger are on the computer itself, the machines are in the VM. Load 29 to 46, 16 processors.

| | While a version is built (its worlds and its point), 179 s | The rest, 1,914 s |
|---|---|---|
| Commits into the ledger | 4.0 a second | 1.3 a second |
| One commit: middle, 99% under, longest | 25, 149, 702 ms | 24, 84, 623 ms |
| Our look into the ledger, in the same queue as the data requests | 0.5, 91, 861 ms | 0.5, 33, 628 ms |
| `SELECT 1` in the live database, through virtax | 52, 254, 389 ms | 59, 248, 1,273 ms |

- The longest looks came right with the longest commits: 861 ms with 702, 628 with 623. So whoever asks the ledger does wait behind its commits.
- The database did not get slower while versions were built.
- Run 7's 502 came while a version was built, too. There our script also read the ledger file from outside, about 13 times a second, and now it doesn't. That fits the ledger as
  the cause, and it is no proof: this run had no 502 to look at. When exactly virtax made a point is not written down, only when a version was built.

## Run 7, 24 December 2026, 15:10 (`results/golden-2-2026-12-24-131008*`, commit 6e3604e)

The script ended by itself after 1,572 s. **34 of 35 checks were ok, and one failed: two of 1,028 pages were not the app.** Two wishes were rebuilt by
the real AI (four questions, 0.73 dollars at list prices, with the two for the third wish), compared, accepted by the owner, and came along. The third wish
stayed on its old version, which was tested as safe. All 114 answered saves are there once.

- **One 502,** for `parent-2` at 15:25:46: a data request took `control` longer than the 2 s that the doorman waits. **We don't know what it waited for.** virtax
  was making the point of a new version then, by the times in `-steps`.
- **Our own script may have a part in it.** It had the ledger file of the running `control` open a second time and read it about 13 times a second. With this kind of file a
  reader and a commit stand in each other's way, and every data request waits behind the commits. Its own looks waited over a second 23 times, up to 4.4 s
  (`-ledger-waits`). A full test run of ours was also going on, on the same computer.
- **One 409,** for `teacher-2` during the switch. By its status and the code it was our page "The app is newer now", which spec 03 asks for. The script did not
  know it yet, and did not write its title down. It counts this page on its own now.

## Run 6, 14:43 (`-124332*`)

Stopped in the middle, between 9 and 10 minutes after "Begin", by a mistake of the script: its second look into the ledger file found it locked, and the script gave up.

## Runs 1 to 5

They are in the table of the spec. Run 5 was helped by hand at its end (`-115037-by-hand.txt`), so it doesn't count.

**One stored file was changed afterwards:** in four lines at the end of `golden-2-2026-12-24-103540.txt` (run 1), the folder of our checkout is shortened
to `<checkout>`. It said only where the script lay on our computer. Nothing else in the file was touched.
