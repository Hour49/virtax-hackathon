# How long `WhoIs` takes

**Nested VM on a shared desktop PC, not for publishing.** virtax 0.1.19, VM with 8 processors and 8 GiB, 24 December 2026.
Command: `apps/doorman/who_is.sh FILE`, one file for each run. Each line is one round: time, lag, stand-in, worker, answer
(`examples/who_is.rs` explains them). The lines with `#` are the counters before and after each situation.

Middle / 99 of 100 / slowest answer of the worker, in ms, with about 1,100 rounds each:

| Situation | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| The VM has nothing to do | 0.17 / 6.0 / 40 | 0.26 / 17 / 61 | 0.14 / 0.6 / 17 |
| Forks are made and removed, two at a time | 0.26 / 30 / 104 | 0.18 / 53 / 372 | 0.19 / 34 / 322 |
| Forks, and three machines use 12 processors | 0.21 / 25 / 106 | 0.20 / 28 / 134 | 0.20 / 37 / 226 |
| The same, and the VM gets 2 of its 8 processors | not run | 0.29 / 195 / 476 | 0.27 / 210 / 385 |
| Only the three busy machines | 0.59 / 6.9 / 25 | 0.53 / 5.0 / 8 | 0.18 / 6.4 / 85 |

The slowest of all 20,365 took **583 ms** (run 3, between two situations, while forks were removed).

- **The time goes into the worker.** When forks are made, the worker needs 280 to 370 ms for some answers, while a
  stand-in that is asked in the same way by the same process, a moment before, answers in 0.1 to 7 ms. We did not find
  out what the worker does then. It is not the socket and not our code.
- Only when the VM gets a quarter of its processors, waiting for a processor adds up to 0.2 s for everybody.
- Run 1 made forks only. Runs 2 and 3 also took a point of each fork.
- During runs 1 and 2, somebody else's program used 6 of the PC's 16 cores (load 16 to 25). In run 3 it was gone (load 11 to
  18). The slow answers were there in both cases.
