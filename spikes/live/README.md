# Quick live answers (W0-9, first test 1)

Throwaway code and its results, 24 December 2026. **Everything ran on virtax 0.1.19 in a nested VM and is not for publishing.** The PHP app is a stand-in with the server settings of spec 07, not the class app.

## Answers

| Question | Answer |
|---|---|
| **G1.** Can the data service tell two forks apart? | **Yes.** 1,656 calls from 40 machines, 0 reported as the wrong machine |
| A new fork gets the address of a removed one | The new fork is reported, 20 of 20 |
| **G2.** Does a fork cost clearly less than a full copy, after real page requests? | **Yes.** One more fork adds 22 MiB, one more whole machine 175 MiB. The limit, written down before, was half |
| How many forks run at once? | **30 of 256 MiB, or 15 of 512 MiB,** each after 100 correct pages. No more were allowed |
| And compared with a container? | **A container is cheaper:** 14 MiB for one more, against 22 for a fork |
| Can a host service reach `control`, and the server a VM? | Yes, both, with the VM's outgoing traffic blocked |
| Can Postgres be copied while people save? | Yes. 30 runs, 60 copies, no confirmed save lost. **The gate must stay closed until the point is *ready*** (0.2 to 1.5 s) |
| Is a changed PHP file served without a restart? | Yes, on the first request, 10 of 10. It adds about 2 MiB |

## What our specs must change

1. **Spec 05, "Copy", step 3:** open the gate when the point is **ready**, not when the capture call returns. The call returns before the memory is taken: without a gate, the copies held saves that were sent up to 127 ms after it returned. virtax gives no other signal than "ready".
2. **Spec 05, copies:** the first thing to do in a copy is to end all old connections (`pg_terminate_backend`). They stay, and they hold their locks: the gate could not be closed in 60 of 60 copies until they were ended. So "is saving open?" must be read from the `gate` row, as spec 02 says, never from the lock.
3. **Spec 01, "How a fork is made", step 5:** "running" does not mean that the network is up. The first answer came after 150 ms in the middle case, and after more than 3 s in 5 of 40, because the caller waited out its whole time limit. Use time limits well under a second and try again.
4. **Spec 07, `/health`:** `opcache_compile_file` on a file whose functions are already loaded ends in an error 500. Ask `opcache_is_script_cached` first. The image's default site must be switched off too, or it hides ours.
5. **Spec 01, "Room":** the declared size is the limit, not the memory. 30 forks of 256 MiB used about 770 MiB together when virtax refused the next one. 256 MiB was enough for the stand-in.
6. **Evidence and video:** don't say that forks need less memory than containers. They don't here. What they give for the extra 7 MiB is a kernel and a network of their own.

## G1: telling forks apart

`doorman/` is a small static program that runs as a host service. It takes the caller's address from the connection, asks virtax `WhoIs` for every request, drops `Forwarded` and all headers that start with `x-`, adds the machine's ID and passes the request on to `control.py` on the server's own 127.0.0.1.

Every machine called it about ten times a second from its first moment and said its own host name. virtax gives each fork its own name, so every call could be judged. The doorman does not use the name.

| Tried | Result |
|---|---|
| Two forks of one point, two networks, 50 calls each in turns | 100 of 100 right |
| Fork 1 claims to be fork 2 in four headers | Reported as fork 1. No claim got through |
| Fork 1, as root, sends from fork 2's address | No answer. From its own address, the same way of asking works |
| A new machine asks for the address of fork 2, running or asleep | Refused: `another net in the cluster has the address` |
| A caller that is no machine (the server itself) | 403 |
| Remove a fork, start the next one on its address, ask until it answers, 20 times | 20 of 20 right. In all later calls, never the removed fork |
| The same with an address nobody had, 20 times | 20 of 20 right |
| Right after sleep and wake, 20 times | 20 of 20 right |
| The next fork without asking for an address | Got the old address by itself. So this **will** happen |
| Server to a VM's port, egress none | Works |
| VM to a port of the server | No answer |

Milliseconds from "running" to the first answer: used address 27 / **152** / 3132, new address 112 / **149** / 3141 (lowest, middle, highest of 20). The used address makes no difference.

## G2: how many forks, and what each costs

The rule for "clearly less" is in [THRESHOLD.md](THRESHOLD.md), written before the first measurement. Three runs, each with new points and in another order. Each fork, machine or container answered the same pages, and every page was checked for its last row.

**What one more person adds, in MiB, after 100 pages** (lowest / middle / highest of three runs):

| | The server's memory | Counted by virtax |
|---|---|---|
| Fork, 256 MiB | 21.0 / **21.8** / 23.7 | 7.8 / **7.9** / 7.9 |
| Fork, 512 MiB | 17.4 / **21.1** / 21.7 | 8.1 / **8.2** / 8.3 |
| Whole machine, 256 MiB | 168.8 / **174.7** / 196.1 | 157.6 / **157.6** / 157.6 |
| Whole machine, 512 MiB | 176.0 / **187.5** / 188.0 | 162.0 / **162.1** / 162.1 |
| Container | 14.1 / **14.4** / 14.6 | 14.2 / **14.7** / 14.8 (its cgroup) |

- **The first fork is expensive:** about 160 MiB, because the point's memory has to be there. Ten forks took about 360 MiB in all, ten containers about 150, five whole machines about 940.
- **Most of a fork's own memory comes with the first pages:** 3.6 MiB at the start, 7.6 after 10 pages, 7.9 after 100 (virtax's count).
- The server's figure is about 14 MiB per fork higher than virtax's count. That part is outside the guest's memory. We did not look into what it is.
- **Sleeping and removing give everything back** by virtax's count: 0 left. The server's total moves by up to 100 MiB by itself, so it cannot show this more exactly.
- Warming the point with 40 pages instead of only `/health` saves under 1 MiB per fork.

All stages: `python3 summary.py`. "The server's memory" is `MemTotal - MemAvailable`, once it is calm. "Counted by virtax" is `virtax-module-look held`, which counts a shared page once. Containers ran with podman in the same VM and called `control.py` directly, not through the doorman.

## Postgres

Postgres 17.12, 512 MiB. Four clients saved without a pause. Ten runs each way, two copies each.

| | Saves go on | Each save one statement | Gate closed until ready |
|---|---|---|---|
| Confirmed saves lost | 0 | 0 | 0 |
| Saves sent after the capture call returned, in a copy | 10 of 10 runs | 10 of 10 runs | none |
| Saves sent after the point was ready, in a copy | none | none | none |
| Both copies the same | 10 of 10 | **1 of 10** | 10 of 10 |
| Longest wait of a client, ms | 59 / **91** / 111 | 64 / **83** / 145 | 257 / **347** / 1099 |

- **Longest wait** is the longest time one client went without a confirmed save. In the 0.8 s before, the middle was 4 to 10 ms.
- **Why copies differ:** a save that was on its way when the memory was taken is finished by each copy on its own. The rows are the same, only the time stamp of each client's last row differs. A closed gate prevents it.
- Each copy started, had no gaps, passed Postgres's index check (`amcheck`) and could save again.
- A half-finished save never showed up in a copy.
- **Clock:** a copy was 16 to 39 ms behind the server, the live database 7 ms or less in the middle. A point that was 5 s older made no difference.
- The first answer of a copy came after 0.4 to 1.8 s, with copying the disk and starting included.

## PHP after a patch

Ten forks of 256 MiB, each asked for 120 pages first. Then a page was changed in the running fork.

- Served on the first request, about 16 ms after writing, and never the old page again in 40 more.
- Memory added: 1.8 / **1.9** / 2.0 MiB, nearly all of it (1.7) by writing the file. 60 more pages without a patch add 0.1 MiB.

## Not checked

- The real class app, real hardware, an Intel computer, more than one processor per fork.
- A hostile program inside the VM beyond the attempts above.
- `WhoIs` under heavy load, or with many calls at the same instant.
- Postgres with a large database, or after a hard stop of the server.
- Why the first network packets of a new fork are sometimes lost.

## Run it again

Nobody else may use the VM, and no machine may be awake.

```bash
infra/vm.sh start
spikes/live/setup.sh                                              # builds, pushes, adds the doorman to the cluster
infra/vm.sh ssh 'cd ~/live && python3 g1.py 20'
infra/vm.sh ssh 'cd ~/live && python3 g2.py grid 1'               # then 2 and 3, about 7 minutes each
infra/vm.sh ssh 'cd ~/live && python3 g2.py room 256M'            # and 512M
infra/vm.sh ssh 'cd ~/live && python3 postgres.py gate 10'        # and free, single
infra/vm.sh ssh 'cd ~/live && python3 patch.py 10'
```

`virtax-module-look` is not in virtax's release. We built it from virtax's source (commit 193b39d, `worker/kernel`), without changing the tool. Its build script also builds the kernel module, which needs Zig, so in a copy outside this repo we replaced that build script with an empty one. `setup.sh` takes the program from `build/target-look/release` in the VM's directory.

To take the doorman out again, run `infra/vm.sh install`, which applies the cluster file of `infra/`. The raw results are in `results/`.
