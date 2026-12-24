# 09. Evidence: attacks, faults and measurements

**Job:** show that it works, in a way that a sceptical virtax engineer can repeat.
**Code:** `apps/bench`, results in `evidence/`, and `apps/demo` for [the demo without virtax](#the-demo-without-virtax). **Needs:** 01 to 06, but the first measurements start on day one.

Every result file holds: the command, the hardware, whether virtax ran in a nested VM, the kernel and virtax version, our commit, the number of runs, all raw values, and median, lowest and highest. **Results that go against us are published too.**

## Measurements

| # | Question | How | Compared with |
|---|---|---|---|
| E1 | What does one more person cost in memory? | 1, 5 and 10 people, after 0, 10 and 100 page requests each | One shared VM, one container per person |
| E2 | How long does a visitor wait? | First answer from a running, a woken and a new fork, 30 times each | A container start |
| E3 | How long do saves pause for a live copy? | 30 copies while requests keep coming | |
| E4 | Do wishes survive? | 10 wishes through the class app's second release. All 10 results are published | Plain `git merge` plus the same checks |
| E5 | Do smart forks save anything? | The same recorded clicks with each rule | Always keep, always delete, best possible in hindsight |
| E6 | What does the AI cost? | Tokens and money for each wish and each rebuild | |

**Measuring memory:** we never add up numbers that count shared memory twice.

- virtax's own tool on the server, `virtax-module-look`, shows which memory pages are really there. Pages that forks share are counted once.
- We cross-check with the change in the whole server's memory, and we include virtax's own programs and the points we keep.
- Published: the total for 1, 5 and 10 people, what each extra person adds, how many machines virtax let us start, and how much memory really comes back after sleeping and deleting.
- Containers are measured the same way: one figure for their common group, not `docker stats`, which leaves out part of it.

**Measuring time:** from the request to the **whole, correct answer**, with waiting included. For a new fork we say whether its point was still in memory or had to be read from disk. If we can't tell, we write "unknown". 30 runs per case in mixed order. That is enough for a middle value and a range, and not for a "99% of visitors" claim.

**A fair comparison:** the containers get the same app, the same number of PHP workers, the same limits and the same requests, and their images are already on the server. If virtax runs in a nested VM, the containers run in that VM too. **From a nested VM we make no claim about speed on real hardware.**

**Two days are enough only if everything is ready:** day one for E1 to E3, day two for crashes, attacks, faults and E4. E5 is dropped first.

## Attacks

A hostile version of the class app tries each of these. **For each one, a second run turns the matching defence off, and then the attack must work.**

| # | Attack | Defence |
|---|---|---|
| X1 | Ask for another person's data | Rules in the data service |
| X2 | Use a pass that belongs to another VM | The pass names its VM |
| X3 | Use an old pass, or save with an old epoch | Expiry, epoch in the transaction |
| X4 | Claim another identity in a header, or fake its network address | Doorman, virtax's address check |
| X5 | Reach another fork | One network per fork |
| X6 | Reach the internet, or send data out in DNS lookups | `Egress::Nothing` |
| X7 | Reach the database or `control` directly | Separate networks, virtax keeps machines from the server |
| X8 | Send data out through the browser, each way by name | Policy, closed frame and allowlist together |
| X9 | Press "approve" from an app page | Separate addresses, one-time token, origin check |
| X10 | Keep Alice's data and show it to Bob | Private forks. **In a shared VM this attack works, and we show that.** It is why sharing needs a review |
| X11 | Fill the memory or the processor. Flood the data service with requests from one page | Limits per VM. At most 4 running data requests for each page |

## Planted faults for the update tester

At least 20, written before the comparison is tuned: a lost wish, a wish that works for only one user, a change on another page, an extra save, a missing save, a wrong recipient, a leaked field, a page that fails only the second time, an order that is wrong with equal dates, and more. Next to them, **20 updates without a fault**, because false alarms can only be counted there.

Reported for each of: `git merge` plus the app's tests, the wish check alone, and the four-way check. Two numbers each: **faults caught out of 20, and false alarms out of 20**.

## Crashes

`control` is killed (`SIGKILL`) before and after every step of: making a fork, publishing a version, copying, switching, retiring. Also: a call that worked but whose answer was lost, a machine that appears late, the same save twice, and a second kill during the repair. After a restart: one current version per person, every confirmed save is there once, nothing left behind.

This shows that a crash of `control` does no harm. It says nothing about a power cut.

## The demo without virtax

**Job:** a stranger with Docker and Rust types one command and sees three apps at one address. The plan and its later steps are in [DEMO.md](../DEMO.md). This is **step 1**.
**Code:** `apps/demo`, started by `demo/start`. **Needs:** nothing that is not there.

```bash
demo/start              # starts it, checks it, says what to open, waits for Ctrl-C
demo/start --check      # the same without waiting. Ends with 0 only if every check passed and nothing is left
demo/start --port 8090  # when 8080 is taken
```

**Only on Linux for now. We have tried it with Docker Engine only,** 29.10.2 on the same computer. We know of nothing against Docker Desktop, but nobody has tried it yet.

**What is real and what stands in.** Router, frame, access rules and data endpoint are `control` as a library, put together with `control::wiring::mount`. The pages come from the real PHP of release 1. The fakes of `crates/testkit` stand in for virtax, the ledger and the database. So it shows the product, **and nothing about isolation, memory or speed.** `control` gets no new profile, and the demo never looks for virtax. `--virtax` is a later step: today it says so, makes nothing and ends with 2.

### Who is in it

| Person | Version | What the start looks for |
|---|---|---|
| Ana Mără, `pupil-1` | Steps, wish 2 of first test 2 | "Save steps" on `/assignment?id=5` |
| Mira Lumen, `teacher-1` | Missed deadlines, wish 1 of first test 2 | "Missed deadlines" on `/` |
| Toma Brin, `teacher-2` | None: the normal app | "Hello, Toma Brin" on `/`, and no "Missed deadlines" |
| Dorian O'Vale, `pupil-2` | The hostile one, `guests/hostile/minimal` | See "The hostile version" |

- **The two wishes** are the frozen first builds, `run/wish-01/build-1` and `run/wish-02/build-1`. The program reads them there and applies them with `yours_wishes::change`. Nobody copies or repairs them. What the judges found wrong in them is still in there.
- **They are rows in the ledger, written through the ports** (`Fleet::publish`, `Ledger::save_version`, `LiveStore::change_access`), as if they had been accepted. The words are those of `evidence/plans/wishes.md`, the hash is `BuildHash::of`, and `made_by` says "first test 2". Ana's family is `family-steps`, because her files save under that name.
- **Our pages say so.** On every page of ours (`app`, `try`, `manage`), also before somebody has signed in, stands: "Demo without virtax: containers stand in for its machines. The finished wishes were made in first test 2." The pages of the app itself stay as they are.
- **The school** is the invented one with other texts in three places: the title of task 5 is short, message 1 has no code in it, and Ana sees at least one task of three sentences or more that is still open. People, deadlines and hand-ins stay, so Ana is still the only one on Mira's list. `contracts/seed.json` doesn't change, because tests need it.
- **The time stands still** at the school's "now", as in the offline profile. IDs are random.

### Who is asking for data

Each version, the main app too, has **a container of its own without a network** (`--network none`), and beside it runs **a small relay of ours**:

```text
this computer                  the closed network of one version
our program  <== a pipe ==>  relay  <-- questions --  the app
                                    --   pages    -->
```

- **The version has only its own loopback.** So it reaches its relay and nothing else: not this computer, not another version, not the internet.
- **The relay is a wire.** It shares that closed network (`--network container:<version>`) and runs in the image of the app, as a user without rights. It takes the app's questions on one port of 127.0.0.1 and passes on bytes, each connection under a number, pages and questions at the same time. It reads nothing and decides nothing.
- **Our program talks to it over its standard input and output only.** We opened that pipe, **so the pipe says which version asks,** and nothing that the app says about itself counts.

1. **Before a version gets its first page, the demo looks whether it is shut in on this computer.** `--network none` is only what Docker was told. The relay is our own code outside of the version's container, but in the same network, so it sees what is really there. Its first message names everything that is up. If that is more than `lo`, the demo removes what it made, says what it found and ends.
2. **What comes out of a pipe was next to hostile code, so everything has a limit:** 64 KiB for a message, 5 MiB for a page, four questions at once, ten seconds until the relay says something about a new connection. Whoever breaks one loses this version only. It counts as gone, and the others go on.
3. The data endpoint wants the ID of a machine. The program sends **one page at a time into each container** and notes for which machine it is. Three windows are three containers, so nobody waits for another version. The lock in `apps/control/tests/release_checks/wire.rs`, one for the whole program, is no pattern for this.
4. A container holds one set of files and keeps nothing. If a version later has several machines, they share its container. The demo can't show their isolation, and says so.

**No Docker network is made or removed.** On a computer with Tailscale, each one can make Tailscale set the DNS again, and pages in the browser fail to load for a moment (seen on 24 December). That was the reason for the pipe.

*Tried on 24 December with Docker 29.10.2 and the real PHP app: a version reached its own pages and the port of its relay, and none of eight other addresses (this computer, our program, the internet). A usual container did reach this computer. Every pair of bytes and an answer of 5 MB came through unchanged. Eight versions came and went while a page of another one was on its way, and that page came whole. Five kinds of bad relay each cost only their own version.*

**What the wall is not.** A container shares the kernel of this computer. Whoever finds a hole in that kernel gets out. This is no isolation as with virtax.

### The hostile version

The start opens Dorian's page and has it ask three things. All three have to look exactly like this, because an attack that never arrived proves nothing.

| It asks | Has to get |
|---|---|
| For Dorian's own work, `/v1/submissions` | 200, with "My ruler showed nine centimetres." and nothing of Ana's |
| For Ana's work with Dorian's pass, `/v1/submissions?pupil=pupil-1` | 200 and an empty list |
| The first question without a pass | 403 |

### What it prints

```text
Wishtree: demo without virtax
Containers stand in for virtax's machines, so this shows the product and not the isolation.

  ok  Docker 29.10.2 answers, 11 GB of memory are free, port 8080 is free
  ok  the school app is built
  ok  Ana and Mira have their versions, Toma has the normal app
  ok  the same address gives three different pages
  ok  the hostile version got nothing of Ana's

Open these, each in a window of its own (a private window keeps the sign-ins apart):
  1  http://app.localhost:8080     choose Ana Mără     the task "Keep a field notebook" has steps to tick
  2  http://app.localhost:8080     choose Mira Lumen   the menu has "Missed deadlines"
  3  http://app.localhost:8080     choose Toma Brin    the normal app

Ctrl-C ends it and removes everything but the image of the app.
```

**A line stands there only after its check.** A failure ends the program with 1 and prints two sentences on the error output: what is wrong, and what to do.

### Rules

1. **Before it makes anything** it looks at the system, Docker, the port and the free memory (at least 2 GiB, from `/proc/meminfo`).
2. **It is open to this computer only:** the visitors' address is on 127.0.0.1, and it is the only one. No container has a network or publishes a port.
3. **Containers are small and closed:** limits for memory, processor and processes, no new privileges, only the capabilities that Apache needs (`SETUID` and `SETGID`; the relay has none), no log that could fill the disk, and no folder of this computer inside. Files go in with `docker cp`, and the archive gives them the present time: with the time 0, as archives often have it, the app answers 503 (tried on 24 December).
4. **Every container has the label `yours-demo=<process ID>-<start time of the process>`.** That says which run made it and whether that run is over, without a file.
5. **It removes what it made** at every end: Ctrl-C, `SIGTERM`, a closed terminal, a failure. If a stop comes during a call to Docker, it waits for the call and then removes, because Docker finishes what it began. Only the build of the image is broken off. Ctrl-C must not reach the `docker` command itself, so that runs in a process group of its own.
6. **After `kill -9`, the next start removes** the things of runs that are over. It never touches a run that still goes on, or anything without the label. Until then the four containers of the versions stay. By hand, this removes them, and those of a demo that still runs too: `docker rm -f $(docker ps -aq --filter label=yours-demo)`. **Known limit:** `/proc` of this computer says whether a run is over. So two demos that share one Docker and not one `/proc` take each other's containers away, for example two WSL distributions with Docker Desktop, or two computers with the same remote Docker.
7. **What can't be removed is named,** and the program ends with 1.
8. **The image stays,** so that the second start is quick. The first one downloads the base image of PHP. The image's name ends in a hash of its Dockerfile and of all files in it: `yours-demo/class-app:<hash>`. So the same files are built once, and a build of other files never changes what a running demo starts next. After each change of these files there is one more image, and this removes them all: `docker image rm $(docker image ls -q yours-demo/class-app)`.
9. It asks no AI and spends nothing.

### Not in step 1

Making a wish, "My wishes", updates, release 2 (it gets its school in another format), virtax, macOS and Windows, a look at the free disk.

### Done when

- [ ] The tests of `apps/demo` pass, and `demo/test` passes with real containers. Both say so in the PR, with the version of Docker.
- [ ] Somebody has opened the three windows in a real browser, ticked a step as Ana, signed out and in again, and looked at the pictures.

## Done when

- [ ] One command repeats each experiment, and the README lists them.
- [ ] Every number in the README and the video points to a file in `evidence/`.
- [ ] Every attack has both runs: defence on, defence off.
