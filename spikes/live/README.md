# Quick live answers (W0-9, first test 1)

Throwaway code and its results, 24 December 2026. Everything ran on virtax 0.1.19 in a nested VM on a desktop PC. The PHP app is a stand-in with the server settings of spec 07, not the class app.

**What may be published from this file** (rule of 24 December 2026):

- **Times: no.** Other programs ran on the desktop too, and most runs did not record how busy it was. Two stay, because they say why our code waits: about 150 ms until a new fork answers (`docs/KNOWN.md`, spec 01) and 0.2 to 2.1 s until a point is ready (spec 05). Each stands with "seen in a nested VM, no measure of virtax's speed".
- **Counts and memory: yes,** if the text says "virtax 0.1.19, nested VM on a desktop, stand-in app" and how many runs there were.
- **"Up to 127 ms, in one test":** only as proof that the call for a point returns before the memory is taken. Never as a speed.

Until the evening of that day this file said that nothing in it was for publishing. By then our README, SPEC.md and the front page already used 22, 14 and 175 MiB, and the README also the 127 ms. [Where each of these numbers comes from](#the-numbers-that-we-use-elsewhere) is below.

**Two versions of the scripts.** A review found checks that proved less than they said. The scripts were corrected and partly run again on the same day. Old raw files are in `results/`, made by the scripts of commit `1e47f17`. New ones are in `results/again/`, made by the scripts as they are now. Every section says which one its numbers come from.

## Answers

| Question | Answer |
|---|---|
| **G1.** Can the data service tell two forks apart? | **Yes.** 3,208 calls begun by 44 machines, 3,202 answered, none of them as another machine. The other 6 got no answer |
| A new fork gets the address of a removed one | The new fork is reported, 20 of 20 |
| **G2.** Does a fork cost clearly less than a full copy, after real page requests? | **Yes, from the second person on.** One **more** person adds 22 MiB with a fork and 175 MiB with a whole machine, but for one person alone a fork costs about as much as a whole machine (182 and 218 MiB). The limit, written down before, was half of one more machine |
| How many forks run at once? | **30 of 256 MiB, or 15 of 512 MiB,** each after 100 correct pages. No more were allowed |
| And compared with a container? | **A container is cheaper:** 14 MiB for one more, against 22 for a fork |
| Can a host service reach `control`, and the server a VM? | Yes, both, with the VM's outgoing traffic blocked |
| Can Postgres be copied while people save? | Yes. 30 runs, 60 copies, no confirmed save lost. **The gate must stay closed until the point is *ready*** (0.2 to 2.1 s, counted with three later runs) |
| Is a changed PHP file served without a restart? | Yes, on the first request, 10 of 10. It adds about 2 MiB |

## The numbers that we use elsewhere

Each was counted again from the raw files on 24 December 2026. Paths are in `results/`. The values are lowest / **middle** / highest.

| Number | Command and raw files | Runs | Spread | Compared with |
|---|---|---|---|---|
| **22 MiB** for one more fork | `g2.py grid 1`, `2`, `3`: `g2-forks-256M-{5,10}-health-run{1,2,3}.json` | 3 | 21.0 / **21.8** / 23.7. One later run with a fuller check: 25.8 | A whole machine and a container, the next two lines |
| **175 MiB** for one more whole machine | the same: `g2-machines-256M-{1,5}-run{1,2,3}.json` | 3 | 168.8 / **174.7** / 196.1 | |
| **14 MiB** for one more container | the same: `g2-containers-{5,10}-run{1,2,3}.json` | 3 | 14.1 / **14.4** / 14.6. The later run: 12.9 | |
| Saves sent **up to 127 ms** after the call returned are in the copies | `postgres.py single 10`: `postgres-single.json` | 10 | The latest such save of each run: 9 / **24** / 127 ms. In ten runs of `free`: 7 / **19** / 45 | Saving held until the point is ready (`gate`, 10 runs): no such save in any run |
| **60 of 60** copies woke up locked | `postgres.py free 10`, `single 10`, `gate 10`: `postgres-{free,single,gate}.json` | 30, two copies each | None: all 60 | The same copies after their old connections were ended: 0 of 60 locked. We held a lock on purpose in every run and have no run without one |
| **20 of 20** times the new fork on a used address was reported as itself | `g1.py 20`: `again/g1-run2.json` | 1, with 20 forks one after another | None: all 20. Also 20 of 20 with the first scripts (`g1.json`) | An address that nobody had: 20 of 20. We asked for the used address on purpose each time. Without asking, tried once in each run, the next fork got it too |
| **3,208** calls begun by 44 machines, none reported as another machine | the same run | 1 | 3,202 answered, 3 failed, 3 still open. The run before (`again/g1-run1.json`): 2,684 begun, 2,677 answered | Nothing: we did not count calls without the doorman |

- **virtax:** `vx 0.1.19, built from bf8e61e60e770c839b10fc7e5bd153cf838e2e04`, in every JSON file.
- **The VM:** 8 processors and kernel 7.0.0-48-generic, in every JSON file. Its 8 GiB of memory are the setting of `infra/vm.sh`.
- **The computer:** a desktop PC with an AMD Ryzen 7 9800X3D (16 threads) and 32 GB of memory. The raw files here don't name it. We know it because the VM has always run on this one, and later result files do name it (`evidence/golden-3/results/`).
- **How busy it was** is not known for the lines of this table: only `first.py` wrote the load down.
- **The stand-in:** for the memory it is the PHP app. The saves came from four clients of a test program into a real Postgres 17.12, and the calls from a loop in each machine. None of it is our server.
- **The scripts** of the files directly in `results/` are those of commit `1e47f17`, and of `again/` those of `331043d`. The times in the raw files are UTC, so they say 23 December.
- **To count again:** `python3 spikes/live/summary.py` prints the memory, and `demo/drawings/draw.py` counts 127, 60 and 20 before it draws. The 3,208 is the sum of `asked` in `calls of each machine`.

## What our specs must change

1. **Spec 05, "Copy", step 3:** open the gate when the point is **ready**, not when the capture call returns. The call returns before the memory is taken: without a gate, the copies held saves that were sent up to 127 ms after it returned. virtax gives no other signal than "ready".
2. **Spec 05, copies:** the first thing to do in a copy is to end all old connections (`pg_terminate_backend`). They stay, and they hold their locks: the gate could not be closed in 60 of 60 copies until they were ended (we held it on purpose in every run, by a client in the middle of a save or by closing the gate). So "is saving open?" must be read from the `gate` row, as spec 02 says, never from the lock.
3. **Spec 01, "How a fork is made", step 5:** "running" does not mean that the network is up. It comes about 150 ms later. A call that starts before that can fail at once or wait for nothing until its own time limit, so use short time limits and try again (see "How long until a new fork answers").
   A program in the fork must also not trust what it read before the point: three forks finished a call that their source had begun, with the source's name in it.
4. **Spec 07, `/health`:** `opcache_compile_file` on a file whose functions are already loaded ends in an error 500. Ask `opcache_is_script_cached` first. The image's default site must be switched off too, or it hides ours.
5. **Spec 01, "Room":** the declared size is the limit, not the memory. 30 forks of 256 MiB used about 770 MiB together when virtax refused the next one. 256 MiB was enough for the stand-in.
6. **Evidence and video:** don't say that forks need less memory than containers. They don't here. What they give for the extra 7 MiB is a kernel and a network of their own.

## G1: telling forks apart

`doorman/` is a small static program that runs as a host service. It takes the caller's address from the connection, asks virtax `WhoIs` for every request, drops `Forwarded` and all headers that start with `x-`, adds the machine's ID and passes the request on to `control.py` on the server's own 127.0.0.1.

All numbers here are from the new scripts (`results/again/g1-run2.json`).

Every machine called it about ten times a second from its first moment and said its own host name. virtax gives each fork its own name, so every call could be judged. The doorman does not use the name. Each machine also wrote down every call it began and how it ended.

| Calls of the loops | |
|---|---|
| Machines that ran the loop | 44 |
| Calls they began | 3,208 |
| Answered, with the caller's own ID and address | 3,202 |
| Answered with another ID or address | **0** |
| Failed, and never reached `control` | 3 |
| Still open when the diary was read | 3 |
| Machines without an answer to a call of their own | 11 |
| Calls that a fork inherited in the middle | 36: 3 answered, 23 failed, 10 still open |

- **The numbers for each machine** are in the raw file, under "calls of each machine".
- **An inherited call:** the point was taken while the source was in the middle of a call. Each fork then ends that call, usually by waiting out its 2 s in vain. Three got through, with the source's name in them, and the doorman reported them as the forks that sent them. So the doorman was right, and the claim in the call was wrong.
- **Why 11 machines have no answer:** they were removed before the 2 s of the inherited call were over. 10 were still waiting for the inherited call, and one had just ended it. None of them had begun a call of its own.
- **The first scripts** (`results/g1.json`) counted only calls that reached `control`: 1,656 from 40 of 44 machines, 0 wrong. The four missing machines most likely have the same reason, because the loop had the same 2 s limit. The log of that run is gone, so we cannot show it.
- `results/again/g1-run1.json` is the first run of the new scripts: 2,684 calls begun, 2,677 answered, none as another machine. It lists one inherited call as wrong, because the script did not know about them yet.

| Tried | Result |
|---|---|
| Two forks of one point, two networks, 50 calls each in turns | 100 of 100 right |
| Fork 1 claims to be fork 2 in four headers | Reported as fork 1, with its own ID and address. `control` got nothing else that says who calls, `Forwarded` included. Sent to `control` without the doorman, all four claims arrive, so the check would see them |
| Fork 1, as root, sends from fork 2's address | No answer. From its own address, the same way of asking works |
| A new machine asks for the address of fork 2, running or asleep | Refused: `another net in the cluster has the address` |
| A caller that is no machine (the server itself) | 403 |
| Remove a fork, start the next one on its address, ask until it answers, 20 times | 20 of 20 right. In all later calls, never the removed fork |
| The same with an address nobody had, 20 times | 20 of 20 right |
| Right after sleep and wake, 20 times | 20 of 20 right |
| The next fork without asking for an address | Got the old address by itself. So this **will** happen |
| Server to a VM's port, egress none | Works |
| VM to a port of the server | No answer |

## How long until a new fork answers

New scripts, `first.py`. Each line is 40 new forks (the last one 60): half of them on the address of the fork removed just before, half on an address nobody had, in turns. A failed try is followed by the next at once. Milliseconds after virtax says "running" (lowest / middle / highest):

| | Limit of a try | First answer | More than one try |
|---|---|---|---|
| The fork calls the doorman | 200 ms | 121 / **149** / 182 | 0 of 40 |
| The same, computer busy with other work | 200 ms | -504 / **171** / 502 | 3 of 40, at most 3 tries |
| The same, a third time, still busy | 200 ms | -29 / **176** / 291 | 1 of 40, 2 tries |
| The server calls a web server in the fork | 200 ms | 212 / **215** / 224 | 40 of 40, 2 tries |
| The same | 20 ms | 97 / **150** / 162 | 40 of 40, at most 8 tries |
| As `g1.py` first did it (`vx machine exec`) | 3 s | 149 / **189** / 3176 | 17 of 40, 2 tries. **2 took more than 3 s** |
| The same with 60 forks, computer busy | 3 s | 63 / **300** / 3509 | 33 of 60, 2 tries. **9 took more than 3 s** |

- **A new fork can be reached about 150 ms after "running".** The 3 s of the first measurement (5 of 40) were the caller's own time limit.
- **The limit of a try decides what a person waits.** The server's first try always came too early, so with 200 ms the answer always took a little over 200. The router should try with a much shorter limit than 200 ms at first.
- From the create command to the first answer of the fork: 226 / **268** / 468 ms, on the busy computer 495 / **677** / 1695 and 353 / **592** / 1274. Copying the disk before that took about 25 ms more in the first run.
- A negative number means that the fork's call arrived before the `vx` command had returned. Other programs on the same computer used all its processors then (load 31 on 16 processors, read soon after the second run). The lines without "busy" were measured earlier, but we did not record the load then.
- One more run of the first line came before these and is not in the table: 144 / **178** / 467, and 11 of 40 needed a second try. Its log line had a mistake (it lost a column when the fork had no address), so we corrected the script and did not keep the file. All in all, 15 of 160 forks needed more than one try of 200 ms.
- Used address or new one: middle 147 and 159 ms in the first run, 164 and 178, and 161 and 178. A used address is not slower.

**Why some calls hang.** Not ARP and not the bridge. A fork wakes up with the address of the machine it was copied from. virtax's program inside it then sets the new name, takes the network interface down, changes the address, and brings it up again (`guest/init/src/nets/mod.rs`, commit 193b39d). A call that starts in between has one of two ends:

- It fails at once with "Network is unreachable", while the interface is down. This is harmless: the next try works.
- It gets a connection that is tied to the **old** address, and that connection never gets an answer. It waits until the caller gives up.

We looked into the forks while calls were hanging (`first.py hand 30`, busy computer, 60 forks): 9 calls hung, and all 9 connections came from the template's address, while the fork already had its own. In 8 of the 9, no packet of the call left the fork. In one, a single packet left with the old address and got no answer. So a longer limit never helps, and a new try does.

## G2: how many forks, and what each costs

The tables are from the first scripts (`results/g2-*.json`). The rule for "clearly less" is in [THRESHOLD.md](THRESHOLD.md), written before the first measurement. Three runs, each with new points and in another order. Each fork, machine or container answered the same pages, and every page was checked. For `/missing`, that check was too weak: it looked for the second row and not for the last.

**What one more person adds, in MiB, after 100 pages** (lowest / middle / highest of three runs):

| | The server's memory | Counted by virtax |
|---|---|---|
| Fork, 256 MiB | 21.0 / **21.8** / 23.7 | 7.8 / **7.9** / 7.9 |
| Fork, 512 MiB | 17.4 / **21.1** / 21.7 | 8.1 / **8.2** / 8.3 |
| Whole machine, 256 MiB | 168.8 / **174.7** / 196.1 | 157.6 / **157.6** / 157.6 |
| Whole machine, 512 MiB | 176.0 / **187.5** / 188.0 | 162.0 / **162.1** / 162.1 |
| Container | 14.1 / **14.4** / 14.6 | 14.2 / **14.7** / 14.8 (its cgroup) |

- **Run again with a full check** (`results/again/`, one run with 5 and 10 forks of 256 MiB, and 5 and 10 containers). Now each page must have all its rows, the right last row and its end. All 3,000 pages were complete. One more fork added 25.8 MiB (virtax's count: 7.9), one more container 12.9 (its cgroup: 14.8). virtax's count and the cgroup are as before. The server's figure for a fork is 2 MiB above the highest of the three runs before, and still far below half of a whole machine. Whole machines, 512 MiB and the two "how many at once" runs were not repeated.
- **The first fork is expensive:** about 160 MiB, because the point's memory has to be there. Ten forks took about 360 MiB in all, ten containers about 150, five whole machines about 940.
- **Most of a fork's own memory comes with the first pages:** 3.6 MiB at the start, 7.6 after 10 pages, 7.9 after 100 (virtax's count).
- The server's figure is about 14 MiB per fork higher than virtax's count. That part is outside the guest's memory. We did not look into what it is.
- **Sleeping and removing give everything back** by virtax's count: 0 left. The server's total moves by up to 100 MiB by itself, so it cannot show this more exactly.
- Warming the point with 40 pages instead of only `/health` saves under 1 MiB per fork.

All stages: `python3 summary.py`. "The server's memory" is `MemTotal - MemAvailable`, once it is calm. "Counted by virtax" is `virtax-module-look held`, which counts a shared page once. Containers ran with podman in the same VM and called `control.py` directly, not through the doorman.

## Postgres

Postgres 17.12, 512 MiB. Four clients saved without a pause. Ten runs each way, two copies each. The table is from the first scripts (`results/postgres-*.json`).

| | Saves go on | Each save one statement | Gate closed until ready |
|---|---|---|---|
| Confirmed saves lost | 0 | 0 | 0 |
| Saves sent after the capture call returned, in a copy | 10 of 10 runs | 10 of 10 runs | none |
| Saves sent after the point was ready, in a copy | none | none | none |
| Both copies the same | 10 of 10 | **1 of 10** | 10 of 10 |
| Longest wait of a client, ms | 59 / **91** / 111 | 64 / **83** / 145 | 257 / **347** / 1099 |

- **Longest wait** is the longest time one client went without a confirmed save. In the 0.8 s before, the middle was 4 to 10 ms.
- **Why copies differ:** a save that was on its way when the memory was taken is finished by each copy on its own. The rows are the same, only the time stamp of each client's last row differs. A closed gate prevents it.
- **The live database at the end:** the first scripts compared only each client's highest number. Now the whole sequence is compared, and the check does notice when one save in the middle is taken out. One short run (`free 3`): 24,495 confirmed saves, 24,495 rows, no gap.
- Each copy started, had no gaps, passed Postgres's index check (`amcheck`) and could save again.
- A half-finished save never showed up in a copy.
- **Clock:** a copy was 16 to 39 ms behind the server, the live database 7 ms or less in the middle. A point that was 5 s older made no difference.
- The first answer of a copy came after 0.4 to 1.8 s, with copying the disk and starting included.

## PHP after a patch

From the first scripts (`results/patch.json`). Ten forks of 256 MiB, each asked for 120 pages first. Then a page was changed in the running fork.

- Served on the first request, about 16 ms after writing, and never the old page again in 40 more.
- Memory added: 1.8 / **1.9** / 2.0 MiB, nearly all of it (1.7) by writing the file. 60 more pages without a patch add 0.1 MiB.

## Not checked

- The real class app, real hardware, an Intel computer, more than one processor per fork.
- A hostile program inside the VM beyond the attempts above.
- `WhoIs` under heavy load, or with many calls at the same instant.
- Postgres with a large database, or after a hard stop of the server.

## Run it again

Nobody else may use the VM, and no machine may be awake. Run one script at a time: a machine of another script can take an address that `g1.py` has just freed, and it disturbs every measurement.

```bash
infra/vm.sh start
spikes/live/setup.sh                                              # builds, pushes, adds the doorman to the cluster
infra/vm.sh ssh 'cd ~/live && python3 g1.py 20'
infra/vm.sh ssh 'cd ~/live && python3 first.py out 20'            # and: in 20, in 20 20, hand 30
infra/vm.sh ssh 'cd ~/live && python3 g2.py grid 1'               # then 2 and 3, about 7 minutes each
infra/vm.sh ssh 'cd ~/live && python3 g2.py again 1'              # only 5 and 10 forks and containers
infra/vm.sh ssh 'cd ~/live && python3 g2.py room 256M'            # and 512M
infra/vm.sh ssh 'cd ~/live && python3 postgres.py gate 10'        # and free, single
infra/vm.sh ssh 'cd ~/live && python3 patch.py 10'
```

`virtax-module-look` is not in virtax's release. We built it from virtax's source (commit 193b39d, `worker/kernel`), without changing the tool. Its build script also builds the kernel module, which needs Zig, so in a copy outside this repo we replaced that build script with an empty one. `setup.sh` takes the program from `build/target-look/release` in the VM's directory.

To take the doorman out again, run `infra/vm.sh install`, which applies the cluster file of `infra/`. The scripts write to `~/live/results/again/` in the VM.
