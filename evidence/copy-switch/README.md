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
