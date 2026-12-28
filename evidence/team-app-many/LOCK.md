# Why does a save take seconds when 60 people press at once?

**The answer has two parts. In the runs up to the second try it was our own test: it let their pages through to the app one after the other.** With the repaired test a new task takes 0.26 s in the median, and by the limits of our plan the verdict is **"partly the lock"**: in one run, in containers, a save waited 3.4 ms for it in the median and 54.6 ms at most, but while saves were running, the lock was taken nearly all the time with comments and new tasks. What the rest of a press is, we haven't measured. How we got there, with each plan as it was written before its run, stands below. The result is at the end.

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

**By the limits of the plan the result is "not the lock", and "neither of the two". We don't use it, because the run could not have shown anything else:** see "Where the presses wait" below.

The run was on 28 December 2026. `measure evening` began to wait at 15:08, started at a load of 3.87, and everybody saved from 15:13:44 to 15:14:02. It passed: 1,160 presses, no save lost, none there twice. Its files are `results/evening*`, and the program was that of acd4db42.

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

## Where the presses wait

No save waited for the lock for even 0.1 ms, although 60 people press at once. That looked wrong, so we read the log of Postgres and then the code of the test. **The place is in our test:** `apps/control/tests/release_checks/wire.rs` brings each page to the app's container. It has a lock of its own, `one`, with the comment "One page at a time, so we know whose app asks", and keeps it until the page is there. All containers of this test share it, also those of people with a version of their own.

The stored times fit that. In each of the 15 moments all pages together took as long as they take one after the other:

| Moment | Pages | It lasted | For each page |
|---|---|---|---|
| Everybody comments, each pressed twice | 240 | 1.40 to 1.60 s | 5.8 to 6.7 ms |
| Everybody does their own work | 120 | 0.72 to 0.81 s | 6.0 to 6.8 ms |
| Everybody who works in a team moves the same task | 56 | 0.46 to 0.55 s | 8.2 to 9.9 ms |

A press that is saved leads to a second page, so it counts as two. And no save overlapped another one in the log.

**What follows:**

- **Whether the lock would hold up many saves at the same time is not known.** The plan had a hole: it asked what the presses wait for, and not whether the test lets them come together. Two sentences of "What we know from the runs before" fall too. People with a container of their own waited as long as the others because of this queue, so that says nothing about the four PHP processes. And that 120 presses took twice as long as 60 fits this queue, and not just any.
- **The six runs before are touched too.** 60 people pressed at the same moment, and their saves reached the app one after the other. The [README](README.md) says what that leaves.
- `wire.rs` is a part of the test and not of the product. There the doorman finds out whose app asks. How the product behaves when many save at the same time, this test has not shown.
- The test gets repaired, and then runs once more. Until then this question is open.

## The third try, with the repaired test: what we decided before it

**Written on 28 December 2026 at 15:32, before the run.** The repair: the address of the container says whose app asks, as on virtax the doorman knows the machine. Pages of one machine run together, and different containers don't wait for each other. Machines with the same files share a container and take turns there.

- **It answers one question only: is it the lock?** The limits are the ones from the start: the lock is taken at least 80 % of the time in at least 12 of the 15 moments, or under 40 % in at least 12, or else "partly". Again it says nothing if more than 5 % of the saves fit no press.
- **The question about the busy computer falls away.** Its limit of 0.35 s came from the times of the runs before, and those were mostly our queue.
- **It says nothing if the saves didn't meet.** A moment counts if at least 5 saves *with the lock* were open at once, from their BEGIN to the end of the transaction, by the log of Postgres. That is more than one container can have, and ticks don't count. With fewer than 12 such moments of 15 there is no verdict. That can also happen because the database is quick and the saves are over before they meet. Then we say "nothing" too.
- **What still keeps presses apart:** each container has 4 PHP processes, as in the product, so of the 44 people in the normal app at most 4 have a page running and the others wait in front of PHP. There are 11 containers: the normal app, one for the four versions of `busy-people`, one for the four of `paste-a-list`, whose versions take turns there, and eight for `waiting-for`, whose files differ. So at most 44 pages run at once. And there are 16 connections to Postgres.
- **So "not the lock" would mean: not at this width.** It would not mean that the lock never holds up more saves than these, and it would not say what the presses wait for instead.
- We also say of how many of the 300 double presses both saves were open at once.
- We also say how long a save waited for the lock, in the median and at most, whatever the verdict is.
- It waits up to 10 minutes for a load under 4, and then starts also above it. The load is told beside the result.
- It is one run, and it counts whatever comes out.

**What we knew when we wrote this:** a run without the measuring had passed with the repaired test, with 24 saves open at once and 0.24 s for a new task in the median ([README](README.md), run 8). It doesn't say how long saves waited for the lock. With the rule for saves that meet, the second try would have had no verdict: `waiting.py` finds 0 such moments of 15 in it. The two points about saves that meet and about what keeps presses apart came from the review, at 15:36, still before the run. So the number 5 was chosen after run 8 had shown 24. Before that, this list had asked for 4 saves of any kind at one moment only, which one container alone can have.

    evidence/team-app-many/measure together

## What came out of the third try

**"Partly the lock".** This time the saves met in all 15 moments, so the run has a verdict.

It was on 28 December 2026, from commit 7049eba1. `measure together` waited from 15:41:06 to 15:43:36 for a load under 4, and everybody saved from 15:46:44 to 15:46:50. It passed: 1,160 presses, 680 rows, no save lost, none there twice, and up to 24 saves open at the same time by the count of the test program, from the app's question to our answer. Its files are `results/together*`.

| What the plan asks | Result |
|---|---|
| Saves with the lock that fit no press | 0 of 1,180 |
| Moments in which at least 5 saves with the lock were open at once | 15 of 15: 16 when everybody comments, which is all connections that there are, and 6 in the others, by the log of Postgres |
| Part of the whole moment in which the lock was taken, from the first press to the last page. **This decides** | 25 to 66 %: 49 to 56 % when everybody comments, 63 to 66 % with their own work, 25 to 31 % with moves |
| Part of the time from the first save's BEGIN to the last one's end. Added after the run, by the review, and decides nothing | 88 to 92 % when everybody comments, 95 to 98 % with their own work, 32 to 37 % with moves |
| At least 80 % in 12 moments? Under 40 % in 12? | 0 and 5 moments, so neither: **partly the lock** |
| Load of the last minute before the start | 3.83 |
| Other programs while everybody saved | 3.3 threads, and 5.8 for our run, of 16 |

| Median of a press | All | Waits for the lock | Has the lock | The rest |
|---|---|---|---|---|
| Comment, pressed twice | 453 ms | 2.3 ms | 2.0 ms | 444 ms |
| List of 4 tasks | 252 ms | 34 ms, its four saves together | 13 ms | 208 ms |
| Move of the same task | 104 ms | 0 ms | 1 ms | 103 ms |
| Task | 263 ms | 8 ms | 3 ms | 252 ms |
| Tick, which doesn't take the lock | 44 ms | 0 ms | 0 ms | 44 ms |

- **713 of 1,180 saves waited at least a millisecond.** In all, waiting for the lock was 1 to 3 % of the time of a press, and 12 % for the list of four tasks.
- **Once saves are in the database, they do queue.** The table counts the whole moment, from the first press to the last page, as the plan says. Counted only from the first save's BEGIN to the last one's end, the lock was taken 88 to 98 % of the time with comments and their own work, and 32 to 37 % with moves. The review found that. It is no second verdict, but it means that the short waits don't show that the lock hardly matters.
- **Of 88 of the 300 double presses both saves were open at the same time,** and each of these comments is there once.
- **`waiting.py` prints 17 where the table says 16.** The log has whole milliseconds, so the next save on a connection can seem to begin before the last one has ended. If each connection counts once, it is 16 in all five moments with comments. The review found that with a count of its own.

**What it doesn't say**

- **Where the rest of the time goes.** `waiting.py` doesn't look at that. We counted it afterwards, from the same log ([below](#where-the-rest-of-a-press-goes)).
- **How it is with more saves at once than here.** While everybody worked, the lock was taken for up to 66 % of the time. With more containers and connections it can be more, and we haven't tried that.
- **Anything about virtax.** The database there is on another disk and another machine.
- It is one run, so there is no spread.

**What follows:** saves wait for each other, and in this run nothing was lost by it. How much shorter a press would be with a lock for each team can't be said from this run.

## Where the rest of a press goes

**In this run, nearly all of it was the wait for one of the four PHP processes of the normal app.** 44 of the 60 people have that app, they press at the same moment, and it is one container. We asked this after the run, and counted it on 28 December 2026 from the log of the third try. Nothing ran again for it.

A press is two pages: the save, and the page that comes after it. A move that is refused is one. `control` looks at the person before it lets a page through to the app, and the page's first question is who the person is. Between these two the page waits:

| Median of a press | Presses | All | Before its pages begin | Its pages run |
|---|---|---|---|---|
| Task, normal app | 220 | 267 ms | 238 ms | 23 ms |
| Move, normal app | 220 | 116 ms | 97 ms | 12 ms |
| Comment, normal app | 220, each twice at once | 492 ms | 458 ms | not known |
| Tick, `waiting-for` | 40 | 44 ms | 12 ms | 24 ms |

- **Its part:** 88 % of the time of a new task in the normal app was before its pages, 82 % of a move, and 92 % of a comment. Starting PHP and connecting to it is in that too. For those who tick, that and everything else took 12 ms for both pages: they have a container of their own. So of the 238 ms, about 226 are the queue.
- **Why we say that it is this queue:** in the ten moments with tasks and moves, never more than 4 pages of the normal app ran at once. In the five moments with ticks, up to 8 pages of `waiting-for` ran at once, each in its own container, through the same `control` and the same database.
- **The lock is in this queue too.** A save that waits for the lock keeps its PHP process, and those behind it wait with it. With new tasks, the pages of the normal app ran 5.1 s in all, and 1.7 s of that, a third, they waited for the lock. With moves it was 5 %. So the 3 % of a press further up is only its own wait, and not what the lock costs those behind it.
- **It is concluded, and not seen.** Apache doesn't log who waits in front of it. A run with 8 processes would show it: with moves the wait should be about half. With new tasks it can't get that short, because the lock was taken 63 to 66 % of the time, and more processes don't change that. We haven't done such a run.
- **It isn't only the test.** The app's own settings say four processes (`guests/team-app/config/apache.conf`), and on virtax the normal app is one machine with them too. The times there are not measured.
- **For `busy-people` and `paste-a-list` the wait has another reason too:** four versions share a container here and take turns, which is our test.
- This doesn't say that more processes would help: a page may take 64 MiB, and the machine has 256.

      evidence/team-app-many/pages.py evidence/team-app-many/results/together-pages.jsonl --saves evidence/team-app-many/results/together-waiting.jsonl

`results/together-pages.jsonl` has one line for each page. `pages.py` made it from `together.jsonl` and the log of Postgres, which is too large to keep here (67 MB).
