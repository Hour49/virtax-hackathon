# Smart forks: is the rule better than a fixed choice?

An idle fork takes memory, and whoever comes back to a sleeping or deleted one has to wait. Our rule keeps a fork until its memory has cost
as much as bringing it back ([spec](../../docs/specs/01-fleet.md), "Smart forks"). This program plays the same clicks with the rule, with two
fixed choices, with the guesses that we had before, and with the best that somebody could do who knows when everybody comes back.

**This is a calculation with invented clicks, and not a measurement.** Nobody clicked like this, and no machine ran.

```bash
cargo run -p bench --bin e5 -- apps/bench/src/policy/clicks/{lonely-user,school-day,rush}.jsonl
```

It has no clock and doesn't use virtax, so it prints the same text each time: [the whole output](results/e5-2026-12-24-sleeps.md), from commit
31a28aa6. The rule in it is the function that the server uses, and not a copy.

**The rule changed on 24 December 2026.** Until then it took a sleeping fork for 256 MiB, however often it had slept. Then we measured, once and
on a busy computer, that each sleep after one page takes 192 MiB more and that waking gives nothing back in the first four sleeps
([raw values](../machines/tries/sleep-small-2026-12-24-73f893a5.json)). Now it counts the sleeps, and so does the bill of every choice here. The
[output from before](results/e5-2026-12-24.md) is still there, and its numbers can't be compared with these.

## What came out

In GiB x seconds: memory, disk and waiting in one number. Lower is better.

| Clicks | Always keep | Always delete | Guesses from before | **The rule** | Best possible |
|---|---|---|---|---|---|
| One person, three visits in a day | 1,340.8 | 243.0 | 585.5 | **138.6** | 82.4 |
| 24 pupils on a school day | 31,337.1 | 26,123.9 | 25,013.3 | **9,308.0** | 7,100.1 |
| 40 people in three minutes, room for 25 | 5,297.2 | 2,116.8 | 2,455.0 | **1,383.8** | 742.0, out of reach |

With our price for waiting, the rule costs less than both fixed choices in all three files. With a quarter and four times of it, it does so in
five of six cases.

## Where the rule loses

- **Against always deleting, on the school day, if waiting is worth a quarter:** 8,191.2 for the rule and 6,596.5 for deleting. The rule then
  puts forks to sleep after 95 seconds, hundreds of times in this file, and each sleep makes the fork dearer.
- **Against our old guesses, in the rush, if waiting is worth four times as much:** 4,977.3 for the rule and 4,571.8 for the guesses (sleep after
  10 minutes, gone after 24 hours). It keeps forks awake for longer then, and nobody comes back.
- **People wait longer than with the guesses:** 29.8 seconds in place of 16.7 on the school day, for all 24 pupils together. The rule saves
  memory and disk for that.
- **Somebody who comes back every 8 minutes** is served better by always keeping, and **somebody who never comes back** by always deleting.
  Both are worked out by hand in [the tests](../../apps/bench/src/policy/tests/by_hand.rs).
- **It costs up to 1.9 times the best possible** in these files. The rule promises at most twice for one pause, plus up to a minute because the
  server looks only once a minute. For many pauses together it promises nothing: somebody who comes back eight times, each time just after the
  fork fell asleep, costs 2.05 times the best possible. That is in the same tests.

## What the numbers rest on

- **What a second of waiting is worth is our choice:** as much as 1 GiB of memory for one minute. No measurement can give that.
- **The room of a sleep was measured in two runs,** on a busy computer: three forks that slept four times each, and
  [one that slept twelve times](../machines/tries/often-2026-12-25-5f44be55.json). 64 MiB for the disk of a fork and 192 more for each sleep.
- **The 192 MiB are an estimate for a fork that writes little.** The forks had answered one page between two sleeps. After 80 MiB more were written
  into each of the three, the next sleep took 256 MiB (`full_mib` in [the first run](../machines/tries/sleep-small-2026-12-24-73f893a5.json)). The
  rule doesn't notice that, and keeps a fork that writes a lot longer than it is worth.
- **Where virtax merges, it counts too much.** In the second run virtax merged layers of the fork's memory right after it woke from the 6th and
  from the 11th sleep, and gave 320 MiB back each time ([its log](../machines/tries/often-2026-12-25-5f44be55-pool.txt), the last two lines). After
  twelve sleeps the fork held 1,728 MiB, and our count says 2,368. Half an hour of sleep gave nothing back, removing the fork gave back everything.
  So the rule removes a fork that sleeps often sooner than it has to. We leave it like that: two merges in one run are not enough to count on.
- **The two runs don't agree if waking is faster than a new fork,** and the rule rests on that. In the first it was slower for two of the three
  forks, from the request to the whole page:

  | Fork | New | Woken |
  |---|---|---|
  | 1 | 2,473 ms | 4,239 ms |
  | 2 | 3,831 ms | 5,612 ms |
  | 3 | 2,067 ms | 1,441 ms |

  Other programs used 15.8 of the computer's 16 processors. In the second run (5.8 processors) the one fork woke eleven times in 277 to 308 ms, a
  middle value of 288, and five new forks took 332 to 393, a middle value of 367. That is 79 ms between them, and the rule takes 182. After the half hour
  asleep, waking took 712 ms, once. Nobody made a new fork at that moment to compare it with. All these times prove little. If waking is
  not faster, sleeping never pays: the rule would then remove idle forks without ever putting one to sleep, and the results above would not hold.
- 22 MiB for an awake fork, 112 ms for a wake and 294 ms for a new fork come from a virtax in a VM, with a stand-in for the app or a tiny
  program. That a byte on disk costs a fiftieth of one in memory is a guess.
- [`make.py`](../../apps/bench/src/policy/clicks/make.py) wrote the clicks before the rule was built, and they have not changed since. We have no recorded ones.
