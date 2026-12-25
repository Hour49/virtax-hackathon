# The real `control`, killed twice in its own switch, on virtax

The class app is updated from release 1 to release 2 while people save. The first `kill -9` of `control` comes before the mark of the switch, when the database is changed already: the next start has to go back. Then the owner begins
again, and the second one comes after the mark, before the saves are let in: the next start has to go forward.

**The script holds the database at both steps, so that the kill hits them, and it starts `control` again.** Neither happens by itself. The owner and the people are test programs, without a browser. There is no AI in it.

The script is `apps/control/tests/kill-switch-live.sh`, which is not on this branch: it is in pull request #395. It needs the VM of [infra](../../infra/README.md), and nobody else may use it. Each run writes everything it says into
a file of its own in `results/`, also when it fails. **The times in the files are not for publishing.**

## 25 December 2026, 06:37 (`results/kill-switch-2026-12-25-043751*`, commit 9385c11c): passed

One run, the first one of this script on virtax: 34 checks, 0 failed, 508 s. It ended by itself, and nothing of it was left in the VM.

- **Conditions:** the load was 13 at the start and 12 to 33 during the run (16 processors, `-load.txt`), and this computer had 2,459 open connections at the start. No merge check, no build and no container of ours ran beside it. Light
  jobs of ours did, all in its first three minutes: Python tests of the README's numbers until 06:38:06, and again from 06:39:49 to 06:40:40, when the first update had begun. Other programs of this computer's owner ran too.
- **Killed before the mark** (the ledger was at "switch: started", and the database had the columns of release 2 already): the next start of `control` went back. Release 1 was live on another machine of the database, without the new
  columns, everybody had the version that they had before, and there were as many points as before the update. Each of the 51 saves answered until then was there once.
- **Killed after the mark** (the ledger was at "let saves in: started"): the next start went forward. Release 2 was live on the same machine of the database, and it took saves again. Each of 98 answered saves was there once; the 51 from before are among them.
- **The kill hit what it should:** both times the program was the real `control`, it ended with 137, and its statement still waited in the database after it.
- **At each kill three saves were under way. That is no chance:** the script let three people save about a second before each kill, while the saves were held. Their senders never learned what became of them (`unknown` in `-saves.txt`, six in all). None is there twice. The run doesn't say how many of the six are in the database. No save was refused.
- **What became of the four versions** in the second update, by the ledger that the run left (not in this repository): git alone carried Élia's over. Without an AI the other three wishes could not be built again, so their people kept their old versions, and the owner was asked nothing. The script
  itself checks this only for Cai, whose old version was tested as safe.
- **Not in the raw files:** the script means to keep the ledger of each kill, but writes both into one folder, so only the one of the second kill was kept (not in this repository). The step of the first kill was read at that moment and stands in the output.

What this run does not show:

- It is one run, and two of the ten steps that a switch had then, one on each side of the mark. Since #381 it has twelve: the live database also stands still while its point is taken, and no run here has that. It says nothing about a kill at another step. `crates/updates/tests/run/crash.rs` has all of today's steps, on fakes.
- Nothing starts `control` again by itself here. The script does it.
- Only `control` was killed. The server, the database and virtax went on running.
