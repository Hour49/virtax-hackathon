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

**So we still don't know whether it is the lock.** On 28 December 2026 `measure quiet` waited from 14:43 to 14:53 for a load under 4, and then gave up, as planned:

    not run: after 10 minutes the load is still 4.12

The work was that of other projects on the same computer, and it was falling: about 13 at 14:46, and 4.12 at the end. We didn't raise the limit after the fact, although it was missed by little.

**The trial before it** ran at 14:42 with three versions, on the busy computer. Its files are `results/trial*.jsonl`. It showed two mistakes in `waiting.py`, both repaired before `measure quiet` began, each with a test: it took a shared lock of the gate, which has nearly the same name, for the lock of the saves, and it looked for the person of a save in the wrong statement. As said above, nothing about the lock is concluded from the trial.

It may get one more try, with the same command and the limits above. If the computer isn't quiet then either, the answer stays "not known":

    evidence/team-app-many/measure quiet   # needs Docker; waits up to 10 minutes for the load, then takes about 8
