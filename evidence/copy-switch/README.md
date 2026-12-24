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

## 24 December 2026, 19:56, `switch` (`results/live-switch-2026-12-24-175636.txt`, commit ef3ed2b): failed

It did not get to its end. 16 checks were ok and 2 failed, and it stopped in the second `kill -9`. The merge check of another batch ran beside it, with a load of 56 on 16 processors at the start.

- **It stopped because the people who save had used up their messages.** Each of them sends 40 at most, and the run was too slow for that. That is a limit of our script.
- **"Nothing else is left" failed twice:** after the update that failed there were 3 machines, disks and networks in place of 2, and after going back 4 points in place of 6. We don't know yet
  if the product left something or removed something, or if the script no longer fits it.
- Up to there no save was lost: at the last count each of 170 answered saves was in the database once. The kill at the switch itself and the ones after it did not run.
