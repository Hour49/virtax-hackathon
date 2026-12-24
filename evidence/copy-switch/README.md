# A copy, a switch, and `kill -9` in the middle, on virtax

```bash
apps/control/tests/copy-switch-live.sh switch    # an update that fails, one that works, and `control` killed around the switch
apps/control/tests/copy-switch-live.sh copy      # a copy of the live system while people save, and what it can reach
python3 apps/control/tests/test_copy_switch_live.py    # what a run stores, on fakes, without a VM
```

The first two need the VM of [infra](../../infra/README.md), and nobody else may use it. Each run writes everything it says into a file of its
own in `results/`, also when it fails: command, commit, date, version, computer, every check, and how it ended. The earlier runs of 24 December
2026 kept no files.

A file of `switch` is what the page "Try to break it" shows about a dead controller
([09-evidence.md](../../docs/specs/09-evidence.md)). **The times in the files are not for publishing.**

## 25 December 2026, 01:12, `switch` (`results/live-switch-2026-12-24-231213.txt`, commit 4100bce4): passed

One run, 51 checks, 0 failed, 382 s. It is the first stored run of `switch` that passed.

- **Conditions:** the load was 28 at the start, 19 to 42 during the run (16 processors, `-load.txt`), and this computer had 10,088 open connections at the start. No merge check ran beside it. Up to one build and
  light jobs of ours were allowed, and other programs of this computer's owner ran.
- **Each of 61 answered saves is in the database once,** at the end and at each of the five stops as far as they had come. In each stop, three people had sent a save while the switch kept everybody out.
- **9 times somebody did not learn what became of their save:** three at each of the three kills of the test program (`unknown` in `-saves.txt`). None of these saves is there twice. The run doesn't say how many of them are
  in the database.
- **15 saves were not sent on.** Their senders were told that nothing was saved (`nothing`), and none of these is in the database. No save was refused.
- **What was killed:** three times the test program made of `control`'s parts, and once the real `control`, while it was going back. The real `control` did each repair: it went back after a kill before the switch, also
  at the second try, and forward after the kill right after the switch, in the same database machine.
- **At each of the five stops there was exactly what should be there.** After the update that failed, that includes its app, which stays until the update is cleared up. At the last stop only the database and the main app
  were left, with its two points.
- **`control` also cleared up the two updates that had worked,** which the two stored runs before this one had not shown. For the first of them the output shows it: 4 points became 2. For the last one the script waits for
  `control`'s own line about it, and would have failed without it.

What this run does not show:

- The unknown saves show that the gate held, not that an answered save survives a kill.
- We did not see an answer of virtax get lost, so #364's repair is not proven.

## 24 December 2026, 22:33, `copy` (`results/live-copy-2026-12-24-203353.txt`, commit 28955c4): passed

35 checks, 0 failed, 293 s. The first stored run of `copy`. The computer was very busy (a load of 50 to 114 on 16 processors, in `-load.txt`), and no merge check ran beside it.

- **No save was lost or refused: each of 179 answered saves is in the live database once.** Every save that was answered before the copy began is in the copy, and none that was sent after it ended.
- **The first try of the copy was given up,** because people had waited for too long (5.7 s). The second one took 0.9 s. A save waited for 6.0 s at most. That is what `control` should do on a slow server.
- **A test world reaches nothing of the live system:** not the live database, not the internet, no name, and with the pass of the live app the doorman refuses it. The script also asks from places that do have a way, so
  "blocked" is not just a question that never got through.
- **An address that is used again:** with the ID of the machine that is gone nobody is reached, and the new machine at its address was not asked. This is the first run on virtax with the stricter check of #310, which wants virtax's own answer that there is no such machine.
- Everything of the update is gone at the end.

## 24 December 2026, 21:04, `switch` (`results/live-switch-2026-12-24-190446.txt`, commit 101a3e7): failed

49 checks, 2 failed, 299 s. It got to its end this time, with the repaired script and all kills. Both failed checks are about what is left over, and no save was lost.

- **Every save that was answered with "saved" is in the database once: 90 of 90 at the end, and all so far after each of the five stops.** In each stop, three people had sent a save while the switch kept
  everybody out. In the three stops with a kill, nobody knew at first what became of these saves (`unknown`, three at each kill, 9 in `-saves.txt`; the output itself counts them only for the first kill): that shows that the gate held, and not that an answered save survived.
- **Killed before the switch, `control` went back** (ready 1.0 s after its start), also when it was killed again in the middle of going back (0.8 s). **Killed right after the switch, it went
  forward** (1.1 s): the new release was live, in the same database machine, and at the end no machine, disk, network or point was left over. A test program made of `control`'s parts was killed in the middle of the switch,
  and the real `control` did each repair.
- **Failed: after the two kills, and after the next switch, one app too many was there,** with the two points of its release (3 machines and 8 points in place of 2 and 6, then 3 and 6 in place of 2 and
  4). It was the app of release 3, whose update had gone back. The next start of `control` removed it.
- **Why:** `control` clears up one update after each start and then waits. Our test program had left two of them, so the third had to wait for one more start. The ledger of the run shows it: the first
  `control` after a kill cleared up update 1, the next one update 2, and the last one update 3, with the app and the points of release 3. Updates 4 and 5 are not cleared up in it at the end. The product doesn't get there: it refuses to begin an update before the last one is cleared up, also after a restart
  (`no_update_begins_before_the_last_one_is_cleared_up`).
- **Repaired in the script, and it passed on virtax on 25 December (above):** the real `control` clears up each update before the next one begins, and each update has a release of its own. An offline test runs the whole script on a
  small model of `control` (`apps/control/tests/test_switch_clears_up.py`). The script of this run fails in it with the same two wrong counts, and a third one at the end.

Beside it, other jobs of ours ran, but no merge check. The times are not for publishing.

## 24 December 2026, 19:56, `switch` (`results/live-switch-2026-12-24-175636.txt`, commit ef3ed2b): failed

It did not get to its end. 16 checks were ok and 2 failed, and it stopped in the second `kill -9`. The merge check of another batch ran beside it, with a load of 56 on 16 processors at the start.

- **It stopped because the people who save had used up their messages.** Each of them sends 40 at most, and all of them together lasted 98 seconds. That was a
  limit of our script. They pause for longer now.
- **"Nothing else is left" failed twice, and both times the script expected the wrong number.** Since 24 December, 14:24 (29514a8) a switch starts the new main app
  first. When it goes back, that app stays until the update is cleared up. The test program has no clearing up, so there were 3 machines in place of 2. The real
  `control` clears up by itself after its next start: it removed the app, the base and the school of release 2, so there were 4 points in place of 6. That is what
  [05-update-tester.md](../../docs/specs/05-update-tester.md) asks for ("When it is over"). We found this by reading the code, because the script had not kept
  the ledger. An offline test shows the same on fakes (`the_new_app_of_a_switch_that_went_back_goes_when_the_update_is_cleared_up`). The script expects these
  numbers now, uses a new release after each start, and keeps the ledger. The next run is the one above.
- Up to there no save was lost: at the last count each of 170 answered saves was in the database once. The kill at the switch itself and the ones after it did not run.
