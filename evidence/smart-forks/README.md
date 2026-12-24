# Smart forks: is the rule better than a fixed choice?

An idle fork takes memory, and whoever comes back to a sleeping or deleted one has to wait. Our rule keeps a fork until its memory has cost
as much as bringing it back ([spec](../../docs/specs/01-fleet.md), "Smart forks"). This program plays the same clicks with the rule, with two
fixed choices, with the guesses that we had before, and with the best that somebody could do who knows when everybody comes back.

**This is a calculation with invented clicks, and not a measurement.** Nobody clicked like this, and no machine ran.

```bash
cargo run -p bench --bin e5 -- apps/bench/src/policy/clicks/{lonely-user,school-day,rush}.jsonl
```

It has no clock and doesn't use virtax, so it prints the same text each time: [the whole output](results/e5-2026-12-24.md), from commit
eb833a0. The rule in it is the function that the server uses, and not a copy.

## What came out

In GiB x seconds: memory, disk and waiting in one number. Lower is better.

| Clicks | Always keep | Always delete | Guesses from before | **The rule** | Best possible |
|---|---|---|---|---|---|
| One person, three visits in a day | 1,268.0 | 242.2 | 374.5 | **135.3** | 80.7 |
| 24 pupils on a school day | 29,637.4 | 26,119.1 | 12,763.5 | **8,347.8** | 6,577.4 |
| 40 people in three minutes, room for 25 | 5,073.8 | 2,116.8 | 2,432.0 | **1,380.6** | 740.0, out of reach |

The rule costs less than both fixed choices in all three files, also if a waited second is worth a quarter or four times as much.

## Where the rule loses

- **Against our old guesses, in the rush, if waiting is worth four times as much:** 4,974.1 for the rule and 4,548.8 for the guesses (sleep after
  10 minutes, gone after 24 hours). It keeps forks awake for longer then, and nobody comes back.
- **People wait longer than with the guesses:** 28.1 seconds in place of 16.7 on the school day, for all 24 pupils together. The rule saves
  memory for that.
- **Somebody who comes back every 8 minutes** is served better by always keeping, and **somebody who never comes back** by always deleting.
  Both are worked out by hand in [the tests](../../apps/bench/src/policy/tests/by_hand.rs).
- **It costs up to 1.9 times the best possible** in these files. The rule promises at most twice, plus up to a minute for each pause, because the
  server looks only once a minute.

## What the numbers rest on

- **What a second of waiting is worth is our choice:** as much as 1 GiB of memory for one minute. No measurement can give that.
- **The size of a sleeping fork was never measured.** We take 256 MiB, the most that it can be. If it were 22 MiB, a fork would be
  removed after 7 hours and not after 36 minutes, and this table would be another one.
- 22 MiB for an awake fork, 112 ms for a wake and 294 ms for a new fork come from a virtax in a VM, with a stand-in for the app or a tiny
  program. That a byte on disk costs a fiftieth of one in memory is a guess.
- [`make.py`](../../apps/bench/src/policy/clicks/make.py) wrote the clicks before the rule was built, and they have not changed since. We have no recorded ones.
