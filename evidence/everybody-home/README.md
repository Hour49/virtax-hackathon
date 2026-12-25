# Everybody goes home

Four people have a version of the class app of their own, each in a machine of its own. Then nobody clicks any more. Our rule for idle machines
([spec 01](../../docs/specs/01-fleet.md), "Smart forks") has to put all four to sleep. After that one person after the other comes back, and each has to find
their wish and their last save.

```bash
evidence/everybody-home/live.sh                          # on virtax. Nobody else may be using the VM
python3 evidence/everybody-home/test_everybody_home.py   # the script on fakes, without virtax
cargo test --locked -p control --test everybody_home     # one visit, without virtax
```

The first one needs the VM of [infra](../../infra/README.md), with virtax's tool `virtax-module-look` in `~/live/bin` there (`spikes/live/setup.sh` puts it there).
It keeps everything it says in a file of its own in `results/`, also when it fails.

**It has run on virtax once, without a film, and passed** (25 December 2026, see "The run" below).

## What happens

1. `control` starts with its own wiring, on a new database. Four people get their version, with code and checks that are stored in `evidence/`. **No AI is asked:** it
   is off in the profile of this run.
2. People save messages. Then everybody opens their app once more, and the script looks for the same things as at the end. So a check that can't see anything is
   red before anybody sleeps.
3. Nobody asks for a page. The script only asks virtax for its list of machines, until the four are "hibernated" in one and the same list.
4. One person after the other opens their app, Cai (parent-2) first. The machine of that person has to run then, and the machines of those who haven't come yet have to sleep on.

| Person | Their wish | What has to be there when they come back |
|---|---|---|
| teacher-1 | who has missed two deadlines | their own last message |
| parent-1 | put messages away | the message that they put away last is still away, and others are there |
| parent-2 | everything for this week | the last message of their child. **They have nothing of their own to find:** a parent can't send messages in this app, and this wish saves nothing |
| pupil-3 | how many tasks are handed in | their own last message |

## The rules, written before the first run

**The run is red if**

- one of the four doesn't sleep in time. The limit comes from the times of our rule, and there is no number for it in the script
- one of the four sleeps too early: before the time of our rule has passed since the beginning of that person's last visit. The script looks every five seconds
- one of the four machines is removed, or somebody has another machine afterwards. Then it was not a sleep
- our own records don't say that it sleeps. Then it was not our rule that did it
- the visit of one person wakes the machine of another, also if it wakes a moment later: before the next person comes, the list has to stay as it should be for ten more
  looks, one second apart
- somebody misses their wish or their save, before or after, or gets a broken page. Our page "Starting" is not broken: they load it again, as it asks them to
- an answered save is not in the database exactly once
- a number about the memory is missing, or virtax gives no list. A missing answer is never taken for 0 or for "nothing"

**Memory is written down and never judged.** It is read five times each: while all four are awake, while all four sleep, and when all are back. Each time there are
three numbers: what virtax holds in memory for machines and points (its own tool counts shared pages once), what the whole server uses, and what virtax's storage
uses. The output has every value. **It is published as well if the memory doesn't fall.**

"It fell" is said only if all five looks while they slept lie below all five from before, by at least what one fork takes: 8 MiB in virtax's own count and 22 on the whole
server ([spec 01](../../docs/specs/01-fleet.md), "Memory of one more fork"), and 64 of storage (the try below). "It rose" is the same the other way round. Everything else is
"No clear change".

## When it is filmed

With `TAKE_FACTS` (an empty folder) a program that films can run beside it. [film.sh](film.sh) says what the two write there. Cai's window has been open since before
anybody slept. When all four sleep and the memory has been read, the pointer clicks in it. **The click is not in the place of a check:**

- virtax's list has to say that the click woke Cai's machine and no other.
- After that the test program visits as Cai, as in every run, and everything above is checked. The others come back when the film is over.
- Cai's first page after the sleep went to the browser then. So this run tries a visit to a sleeping machine with three people, and one without a film with four.
- If the film fails, the run goes on without it, and the check "the film of this run" is red.

The owner (teacher-2, who has no version) is in the profile of every run, so that the tree can be opened. The output says how long each person waited for their pages.
That is for us, on a busy computer, and nothing to publish.

## The run, 25 December 2026, 09:42 (`results/everybody-home-2026-12-25-074245*`, commit 961dfc8d)

**26 checks, 0 failed.** One run, one try, not filmed. The script ended by itself after 537 s.

- **All four machines slept by our rule,** and virtax's list and our own records both said so. Then parent-2, parent-1, pupil-3 and teacher-1 came back, one after the other. Each found their wish and their save (parent-2 has
  no save of their own to find). Each visit woke the machine of that person and no other, and each person had the machine from before. All 6 answered saves were in the database once.
- **Sleeping saved little memory here, and it cost storage.** What virtax holds in memory for machines and points fell from 365 to 322 MiB when the four slept, and it was 402 MiB when they were back, more than before. virtax's storage
  rose from 3,264 to 4,032 MiB and stayed there. That is 768 MiB for four sleeps together, as much as our rule counts with (192 for each). The whole server used 2,987, then 2,722, then 2,819 MiB. It used less at the end than at the
  beginning, with the same machines awake, so we can't say how much of that fall comes from the sleep. These are the middles of five looks each.
- **So this run shows that people get their app and their saves back. It does not show that sleeping saves much memory.**
- **What ran beside it:** three light script tests of ours, about 5 s together, in the first eight seconds (09:42:48 to 09:42:53, before anybody had a version), and the owner's other projects on the same computer during the whole
  run. The load was 11 at the start and between 5 and 16 during the run, on 16 processors (`-load.txt`, every two seconds).

The `.ledger` is `control`'s own, copied after it had stopped. `-saves.txt` has the answered saves.

## What it can't show

- It is one run, on one server in a VM on a desktop. It says nothing about how fast or how small this is on real hardware, so we give no times.
- Test programs take the place of the people. They ask over HTTP, as a browser does, but they draw nothing.
- Four machines sleep, with one short night. The main app and the database stay awake, because our rule is only for people's own machines.
- Sleeping isn't free: what was in memory goes to the disk. In our one try with one and two machines
  ([the file](../machines/tries/sleep-small-2026-12-24-73f893a5.json)) the storage grew when they slept. So the storage stands beside the memory here.
- Whoever stays away much longer finds their machine removed and gets a new one. Their saves are in the database and not in the machine, but this run doesn't show that.

**However it ends, it removes what it made,** also after ctrl+c or `kill`, and also if that comes twice. After `kill -9` nothing cleans up.
