# Power cuts: is every answered save still there?

Four clients save without a break. At eight moments we take a point, and go on. Then a new machine starts from the **disk alone** of each point,
without its memory. That is what is left when a machine dies at that moment. The database in it has to repair itself, and to have every save that
was answered before the cut. Meanwhile the live database goes on and must not start again.

```bash
evidence/power-cuts/live.sh          # on virtax. Nobody else may be using the VM
python3 evidence/test_live_run.py    # without virtax, about a minute
```

The first one needs the VM of [infra](../../infra/README.md) with room for five machines of 512 MiB. It writes everything it says into a file of its own
in `results/`, also when it fails: command, commit, date, version, computer, every cut, and how it ended. The raw numbers stay in the folder
that its first lines name.

**24 December 2026, 16:40, on virtax: 8 cuts, 0 failed** (`results/`, commit 8a8a5a7, one run). Every save that was answered before a cut is there after it, with none missing in
between, and each database repaired itself. The live database never started again, and all four clients went on saving.

| A cut fails if | Shown on fakes |
|---|---|
| A save is missing that was answered before it, or one in between | yes |
| The database has the memory of the live one, so it wasn't a cut | yes |
| Its log doesn't say that it was not shut down properly | yes |

**What it doesn't show**

- What the machine had given to its disk without a flush is kept here. A real cut of the server's power can lose that. So this is the death of a
  machine and not of the server.
- A point is taken while virtax works normally. A crash of virtax itself is something else.
- The cuts hit saves, and not the switch of an update. That is the next step.

**However it ends, it removes what it made,** also after ctrl+c or `kill`. The test cuts both scripts here and in [what-is-left](../what-is-left/README.md)
off at 58 calls, a third of them twice, and looks for what stayed. After `kill -9` nothing cleans up; the first lines of the output have the
command for that.
