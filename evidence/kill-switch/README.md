# The real `control`, killed in its own switch, on virtax

**In the two runs of 25 December** the class app is updated from release 1 to release 2 while people save. The first `kill -9` of `control` comes before the mark of the switch, when the database is changed already: the next start has to go back. Then the owner begins
again, and the second one comes after the mark, before the saves are let in: the next start has to go forward.

**In the run of 28 December** there is one kill more, before these two: while the machine of the live database stands still for its snapshot. The next start has to let it go on, and stay with release 1.

**The script holds the database at both steps, so that the kill hits them, and it starts `control` again.** Neither happens by itself. At the kill while the database stands still, it stops `control` first (SIGSTOP) and kills it a second later. The owner and the people are test programs, without a browser; in the run of the film, Cai's browser is on the screen too. There is no AI in it.

The script is `apps/control/tests/kill-switch-live.sh`. It needs the VM of [infra](../../infra/README.md), and nobody else may use it. Each run writes everything it says into
a file of its own in `results/`, also when it fails. **The times in the files are not for publishing.**

## 28 December 2026, 21:44, today's switch, three kills (`results/kill-switch-2026-12-28-194438*`, commit 53cc616b): passed

One run, the first one of this form: 48 checks, 0 failed, 556 s, virtax 0.1.19, no AI. It ended by itself, and nothing of it was left in the VM. Three updates one after the other, and `control` killed once in each.

- **Killed while the database stood still** (`-killed-pause.ledger`: "stand still: started"): our script heard from virtax that the machine of the database stands still, and stopped `control`. A second later virtax still called the machine `paused`, and wanted it so. Then came `kill -9`. After it the
  machine still stood still. The new `control` let the same machine go on. Release 1 was live, everybody had the version that they had before, and there were as many points as before the update. Counted after the restart, each of 93 answered saves was there once.
  By virtax's events the machine stood still once in this run, and for longer than in an update without a kill, because our script waited a second (`-events.json`).
- **Killed before the mark** (`-killed-before.ledger`: "switch: started"): the next start went back to release 1, on another machine of the database, and everybody had their version. Counted after the restart, each of 132 answered saves was there once; the 93 are among them.
- **Killed after the mark** (`-killed-after.ledger`: "let saves in: started"): the next start went forward. Release 2 was live on the same machine of the database. Counted after the restart, each of 204 answered saves was there once. That is all of the run: the 132 are among them.
- **These numbers are not those at the kills.** The people went on saving after each restart, and the script counted some seconds later. Before the three kills 15, 108 and 150 saves had an answer (`-saves.txt`).
- **At each kill three saves were under way,** made by the script as in the runs below. They got no answer (`unknown` in `-saves.txt`, nine in all), so nobody learned what became of them, and none is there twice. At the first kill they had come as far as our stopped program.
- **Who has which version after the third kill** the script itself checks only for Cai: he kept his old version, which was tested as safe. By the ledger at the end (not in this repository) git alone carried Élia's over, and the other three kept their old ones, because no AI was there to build them again.
- **Conditions:** the load was 0.18 at the start and 7 at most (`-load.txt`), the VM was empty (`-vm.txt`), and this computer had 183 open connections at the start. Other programs of this computer's owner ran beside it. No other job of ours was started through our queue meanwhile.

## 25 December 2026, 07:18, the run of the film (`results/kill-switch-2026-12-25-051828*`, commit ed47bf6f): passed

35 checks, 0 failed, 354 s. It ended by itself, and nothing of it was left in the VM. The commit is one after the run below: the script now keeps the ledger of each kill. No program changed. There is one check more than below: the film being complete.

- **The film** is `kill.mp4`, 140 s, sha256 `daef9c08769c4f78777944cdab4534896c3ac4fdc674e487553c70a7535e9144`. It is not in this repository. It shows the second kill. **Our script types the kill in a terminal, moves the pointer and starts `control` again.** What the take
  did, with its times, is in `-take.txt`. The film's notes say "with changes that are not committed": those were only the stored results of the two runs, not code.
- **Conditions:** the run waited 20 minutes for memory, for a merge check and for a quiet computer. Then the load was 7 to 15 on 16 processors (`-load.txt`), and this computer had 3,215 open connections. Beside it ran the film (browser windows, a terminal and a recorder)
  and other programs of this computer's owner. No test, build, container or merge check of ours did.
- **Changed in the raw output:** in one line, the shell's own word about the killed program, the folder of this computer was cut to `...`.
- **Killed before the mark** (`-killed-before.ledger`: "switch: started"): the next start of `control` went back to release 1, on another machine of the database. Counted after the restart, each of 54 answered saves was there once (15 had their answer before the kill), and everybody had the version that they had before.
- **Killed after the mark** (`-killed-after.ledger`: "let saves in: started"): the next start went forward. Release 2 was live on the same machine of the database, and each of 75 answered saves was there once; the 54 from before are among them. **The database had release 2 already
  at this kill**, so the film does not show a kill before the new release.
- **At each kill three saves were under way,** made by the script as in the run below. They got no answer (`unknown` in `-saves.txt`, six in all), and none is there twice. In this run a teacher, Mira, saves in the place of the pupil Élia.
- **What became of the four versions** in the second update, by the ledger at the end of the run (not in this repository; the two that are were copied at the kills): git alone carried Élia's over. Git's version of Cai's wish failed its own check, and without an AI nobody could write another one. So Cai kept his old
  version, which was tested as safe, and the app says that above it. The same holds for the wish of Mira. For the fourth wish there was no version of git's to check, and its author kept the old one too.

## 25 December 2026, 06:37 (`results/kill-switch-2026-12-25-043751*`, commit 9385c11c): passed

One run, the first one of this script on virtax: 34 checks, 0 failed, 508 s. It ended by itself, and nothing of it was left in the VM.

- **Conditions:** the load was 13 at the start and 12 to 33 during the run (16 processors, `-load.txt`), and this computer had 2,459 open connections at the start. No merge check, no build and no container of ours ran beside it. Light
  jobs of ours did, all in its first three minutes: Python tests of the README's numbers until 06:38:06, and again from 06:39:49 to 06:40:40, when the first update had begun. Other programs of this computer's owner ran too.
- **Killed before the mark** (the ledger was at "switch: started", and the database had the columns of release 2 already): the next start of `control` went back. Release 1 was live on another machine of the database, without the new
  columns, everybody had the version that they had before, and there were as many points as before the update. Counted after the restart, each of 51 answered saves was there once (30 had their answer before the kill).
- **Killed after the mark** (the ledger was at "let saves in: started"): the next start went forward. Release 2 was live on the same machine of the database, and it took saves again. Each of 98 answered saves was there once; the 51 from before are among them.
- **The kill hit what it should:** both times the program was the real `control`, it ended with 137, and its statement still waited in the database after it.
- **At each kill three saves were under way. That is no chance:** the script let three people save about a second before each kill, while the saves were held. Their senders never learned what became of them (`unknown` in `-saves.txt`, six in all). None is there twice. The run doesn't say how many of the six are in the database. No save was refused.
- **What became of the four versions** in the second update, by the ledger that the run left (not in this repository): git alone carried Élia's over. Without an AI the other three wishes could not be built again, so their people kept their old versions, and the owner was asked nothing. The script
  itself checks this only for Cai, whose old version was tested as safe.
- **Not in the raw files:** the script meant to keep the ledger of each kill, but wrote both into one folder, so only the one of the second kill was kept (not in this repository). The step of the first kill was read at that moment and stands in the output.

What these runs do not show:

- **The two runs of 25 December.** These are two runs, and two of the ten steps that a switch had then, one on each side of the mark, the same in both. Since #381 it has twelve: the live database also stands still while its point is taken, and these two don't have that. Three updates without a kill have it (runs 16, 17 and 18 in `evidence/golden-2/README.md`). The two runs say nothing about a kill at another step. `crates/updates/tests/run/crash.rs` has all of today's steps, on fakes.
- **The run of 28 December.** It is one run, and three moments that we chose in today's twelve steps. At the first one no snapshot had been asked for yet, so it says nothing about a kill while the snapshot is taken or waited for. It says nothing about a kill at another step either.
- Nothing starts `control` again by itself here. The script does it.
- Only `control` was killed. The server, the database and virtax went on running.
