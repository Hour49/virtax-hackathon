# Why does a save take seconds when 60 people press at once?

**Written on 28 December 2026, before the run.** In four runs a save took 0.3 to 4.2 seconds in the median, by what was pressed. All saves of an app run one after the other: each takes one lock in Postgres and keeps it until it is written to the disk. The desktop was busy with other work in all four. Which of the two is it?

## What we know from the runs before

- 120 presses at once took about twice as long as 60. That fits any queue.
- People with an app container of their own waited as long as the 44 who share one. So it is not the four PHP processes of a container.
- A tick doesn't take the lock and took as long as a task. **That doesn't clear the lock:** the data service has 16 connections to Postgres, and a save that waits for the lock keeps one of them. So a tick can wait behind it.

## What we measure

One run of `whole-wish.sh many`, the same as the ones before, with nothing else of ours on the computer. Nothing in the product changes. Postgres logs each statement of the 15 moments at which everybody presses, and that costs some time too. For each press:

| Part | How |
|---|---|
| Waiting for the lock | how long the statement took that asks for it |
| Having the lock | from its answer to the end of the transaction, and how much of that is the commit |
| The rest | all other time from the press to the next page: router, PHP, waiting for a connection, reading the page that comes after |

And for each of the 15 moments: **for which part of the time, from the first press to the last page, somebody had the lock.** This decides, because a queue is where the work never stops. Who waits in front of it, and where, can mislead, as with the tick.

`load.py` writes every second the load, and how many of the 16 threads work for our run and for anything else: one minute before, during, and half a minute after.

## What each result would mean

| Result | We say |
|---|---|
| The lock is taken at least 80 % of the time in at least 12 of the 15 moments | **The lock** is what everybody waits for |
| It is taken less than 40 % of the time in at least 12 of the 15 | **Not the lock** |
| Anything else | **Partly the lock**, with the numbers |

About the busy computer, compared with the runs before (a new task: 0.7 s in the fastest run and 2.1 s in the slowest):

- **Not the lock, and a new task takes less than 0.35 s:** it was the busy computer.
- **Not the lock, and it takes 0.35 s or more:** neither of the two. It is the work for 60 pages at once, and we don't know which part of it.
- **The lock, and a new task takes less than 1 s:** the lock is the queue, and a busy computer makes each turn longer. The part of the commit says how much of a turn is the disk.
- **The lock, and it takes 1 s or more:** the lock, also without other work.

## When the run says nothing

- **About a quiet computer,** if the load of the last minute before the start is above 4, or if other programs use more than 4 of the 16 threads on average while everybody saves. Other projects use this computer too, and we can't stop them. How long the lock was taken still counts then, for a computer with that load.
- **About anything,** if more than 5 % of the saves with the lock can't be matched to a press.
- **About virtax,** in any case. There the database is on another disk and another machine.

It is one run, so it has no spread. It counts whatever comes out, also if it is red or if the computer wasn't quiet, and it is not repeated for a nicer result. Before it, we try the tools once with three versions on the busy computer. That trial is stored as `trial`, and nothing is concluded from it.

## What may follow

If it is the lock, a lock for each team could help, or saves that share one write to the disk. That would be a proposal only.

## What came out: the run didn't take place

**So we still don't know whether it is the lock.** On 28 December 2026 `measure quiet` waited from 14:43 to 14:53 for a load under 4, and then gave up. This is all that it wrote:

    not run: after 10 minutes the load is still 4.12

Other projects were working on the same computer, and tests of ours too. We didn't record who used how much. We didn't raise the limit after the fact, although it was missed by little.

**Why it didn't run anyway.** The plan above says that the part of the time in which the lock was taken counts on a busy computer too. Not to start above a load of 4 was an order for that afternoon, and stricter than the plan. So the question about the lock stayed open because of a limit that only the question about the busy computer needs.

**The trial before it** ran at 14:42 with three versions and 47 people, on the busy computer: the load was 12 before it, and other programs used 4.9 threads while everybody saved. Its files are `results/trial*.jsonl`. `waiting.py` prints for it that the lock was taken 4 to 17 % of the time in the 15 moments, and "verdict: not the lock". **That doesn't count.** We had said so before we saw it: a trial is for the tools, and it had fewer people and fewer versions.

It showed two mistakes in `waiting.py`, both repaired before `measure quiet` began, each with a test: it took a shared lock of the gate, which has nearly the same name, for the lock of the saves, and it looked for the person of a save in the wrong statement. With them, not one save fitted a press, and it gave a verdict all the same. Since the review it gives none if more than 5 % fit no press.

## The second try: what we decided before it

**Written on 28 December 2026 at 15:05, after the first try was given up and before the second.** One rule is another one now, the first in this list. The second try is on the same evening:

- It waits up to 10 minutes for a load under 4, and **then it starts also above it**.
- If the load is above 4 at the start, or other programs use more than 4 threads while everybody saves, it answers only whether it is the lock, for a computer with that load. It says nothing about the busy computer then. The plan above said so from the start.
- The limits of 80 %, 40 % and 12 of 15 moments stay as they are, and so does the one of 5 %.
- `load.py` also writes down which other programs used the most, by general names such as `node` or `cargo`. Any other name is "another program". A part of the work has no name, and the names don't say whose work it was: tests of ours can be in it too.
- It is one run, and it counts whatever comes out.

**We decided this after the trial had printed "not the lock".** The trial still doesn't count.

    evidence/team-app-many/measure evening   # needs Docker; waits up to 10 minutes, then takes about 8

## What came out of the second try

**It is not the lock, and it is not only the busy computer.** What makes 60 presses at once slow is the work around the saves, and we don't know which part of it.

The run was on 28 December 2026. `measure evening` began to wait at 15:08, started at a load of 3.87, and everybody saved from 15:13:44 to 15:14:02. It passed: 1,160 presses, no save lost, none there twice. Its files are `results/evening*.jsonl`, and the program was that of acd4db42.

| What the plan asks | Result |
|---|---|
| Saves with the lock that fit no press | 0 of 1,180 |
| Part of the time in which the lock was taken | 4 to 20 %, under 40 % in all 15 moments: **not the lock** |
| Load of the last minute before the start | 3.87, under the limit of 4 |
| Other programs while everybody saved | 0.6 threads, under the limit of 4 |
| A new task, median | 0.59 s, which is 0.35 s or more: **neither of the two** |

| Median of a press | All | Waits for the lock | Has the lock | The rest |
|---|---|---|---|---|
| Comment, pressed twice | 1.12 s | 0 ms | 1 ms | 1.11 s |
| List of 4 tasks | 0.77 s | 0 ms | 7 ms | 0.76 s |
| Move of the same task | 0.28 s | 0 ms | 0 ms | 0.28 s |
| Task | 0.59 s | 0 ms | 2 ms | 0.59 s |
| Tick, which doesn't take the lock | 0.61 s | 0 ms | 0 ms | 0.61 s |

The runs before took 0.7 to 2.1 s for a task, on a busier computer. So other work can make it longer, but on a quiet one it is still more than half a second. This is one run, so there is no spread.

**What we looked at only afterwards,** because no wait at all seemed too good to be true, and which decides nothing: in the log of Postgres no save waited for the lock for even 0.1 ms, at most two saves were open at the same time, and our run used 1.6 of the 16 threads on average. So the presses already come to the database nearly one after the other, and the computer isn't full. That looks like a queue or a delay somewhere before the database. It can be in `control`, in the containers of the app, or in the test itself, which plays the 60 people in the same program as `control`. We haven't looked for it.

**What follows for the lock:** nothing. A lock for each team would not make these saves faster.
