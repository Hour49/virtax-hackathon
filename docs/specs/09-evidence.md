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

### E5: the smart fork rule on the same clicks

A program without a clock and without virtax plays a file of clicks once with each choice. Code: `apps/bench/src/policy/`, and the program is `e5`. It asks the same functions as the product (`yours_fleet::policy`), so it can't flatter a copy of them.

| Choice | An idle fork |
|---|---|
| Always keep | stays awake, unless its place is needed |
| Always delete | goes at once |
| The guesses from before | sleeps after 10 minutes and goes after 24 hours, looked at once a minute |
| The rule | [01](01-fleet.md), "Smart forks", looked at once a minute |
| Best possible | whatever is cheapest for the whole file, by somebody who knows when everybody comes back. Not for each pause alone, because each sleep makes later pauses dearer |

**The clicks.** One JSON object on each line. The first one says what the file is, and the others who opened a page when, in seconds from the beginning and in this order:

```text
{"format": 1, "origin": "invented", "about": "...", "ends": 86400}
{"at": 28200, "who": "p01"}
{"at": 70765, "who": "p01", "until": 71365}
```

`until`: so long something keeps the fork awake (a lease). `origin` is `invented` or `recorded`, there is no other and no default, and every output repeats it. A wrong line refuses the whole file. No names of real people: `p01`.

**We have no recorded clicks.** So there are three invented files, made by `clicks/make.py` before the rule was built. They are not changed to make the rule look better:

| File | What |
|---|---|
| `lonely-user` | One person, three visits in a day |
| `school-day` | 24 pupils, each in three of four lessons, and homework in the evening |
| `rush` | 40 people in three minutes, with room for 25, and then nobody |

**How it is counted.**

- A click takes no time. At the same second, clicks come before the regular work.
- The first visit of each person needs a new fork with every choice, and it is counted.
- If all places are taken, the fork that was idle longest sleeps. With the rule it is removed instead if it has slept too often. If all are held by leases, the visitor is turned away and counted.
- **Best possible has room for everybody,** and pays nothing after somebody's last click. So it is a line that nothing can go under. If room was short, not even the best choice could reach it, and the output says "out of reach".
- The memory that all forks share is the same for every choice and is not counted.

**What is published,** for each file by itself and never as a sum, so that a good file can't hide a bad one: the seconds awake and asleep, how many visits waited for a wake, for a new fork or were turned away, the time that all people waited together, the cost, and one sentence: "The rule beats both fixed choices", or "The rule does not beat: ..." with their names. A draw is no win. The same with a waited second at a quarter and at four times its price, because that price is our choice.

**It can go against us, and it does somewhere.** Somebody who comes back every 8 minutes is served better by always keeping, and somebody who never comes back by always deleting. In the rush with the high price, even the guesses from before cost less than the rule (4,572 against 4,977 GiB x seconds). And on the school day with the low price, always deleting costs less (6,597 against 8,191). That is a calculation with invented clicks, not a measurement.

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
| X12 | Hand in a text that runs as a script in the teacher's page, in a version that forgot to escape it | Pages without scripts: the policy and the frame |

## Planted faults for the update tester

At least 20, written before the comparison is tuned: a lost wish, a wish that works for only one user, a change on another page, an extra save, a missing save, a wrong recipient, a leaked field, a page that fails only the second time, an order that is wrong with equal dates, and more. Next to them, **20 updates without a fault**, because false alarms can only be counted there.

Reported for each of: `git merge` plus the app's tests, the wish check alone, and the four-way check. Two numbers each: **faults caught out of 20, and false alarms out of 20**.

## Crashes

`control` is killed (`SIGKILL`) before and after every step of: making a fork, publishing a version, copying, switching, retiring. Also: a call that worked but whose answer was lost, a machine that appears late, the same save twice, and a second kill during the repair. After a restart: one current version per person, every confirmed save is there once, nothing left behind.

This shows that a crash of `control` does no harm. It says nothing about a power cut.

## Everybody goes home

Four people's own machines go to sleep by our rule ([01](01-fleet.md), "Smart forks"), and wake one after the other by a visit of their person, who finds their wish and
their last save. The memory is written down and never judged. What makes the run red, and what it can't show: [evidence/everybody-home](../../evidence/everybody-home/README.md).

## One history, one checker

At the end of a live update we count that each answered save is in the database once. That shows that nothing was lost. **It doesn't show that nobody saw it lost:** a page in between could have
come without a save that was answered long before, or from the old release after one of the new. `evidence/history/check.py SAVES LOOKS` reads what the people of a run did and saw, and looks for that.
It is only a reader of two files, so it costs a run nothing. `golden-2-live.sh` asks it once nobody writes any more, and anything but 0 is a failed check of the run.

**What the run writes down.** No page is opened for it.

- `saves`, as today, one line for each save: `SENT ANSWERED TEXT HEARD`. The times are in ms, the text is `save-PERSON-NUMBER` and no text is there twice. HEARD is `saved`, `nothing` (we said that nothing was
  saved), `refused` or `unknown`.
- `looks`, one line of JSON for each page `/messages` that somebody opened and that came whole, with status 200:
  `{"asked": 1798120981942, "had": 1798120982869, "who": "pupil-1", "release": "old", "saves": ["save-pupil-1-1"]}`. `saves` has each text as often as the page has it. A text is a whole paragraph, so
  `save-pupil-1-10` is not taken for `save-pupil-1-1`. A page of ours that asks to wait is no look.
- In the same file, when somebody puts a message away with their wish: `{"asked": ..., "had": ..., "who": "parent-1", "away": "save-pupil-1-1"}`. This line is there whatever the answer was: if it got
  lost, the message can be away all the same.
- **After each save that heard `saved`, its sender opens the page again,** at least 1 ms after the answer, and again until a whole page comes. Also at the end of the run. If none has come after
  60 seconds, the run has failed.
- Other fields may be there. The checker leaves them alone.

All times come from one computer. **What overlaps in time is never a mistake:** "before" means that the one was over, by at least 1 ms, when the other one began.

| Rule | It is broken if |
|---|---|
| `missing` | Somebody opened the page, and a save that they have to see is not on it, although it was **finished** before: it was answered with `saved`, or it was on a page of anybody |
| `refused` | A save that heard `nothing` or `refused` is on a page |
| `twice` | One save is on a page more than once |
| `back` | Somebody has a page of the old release after one of the new |
| `nowhere` | A page has a save that nobody sent, or that was sent only after the page was there |

- **Who has to see a save:** whoever sent it, and everybody who has **any save of the same sender** on any page of the run, earlier or later. So somebody who only reads, and whose version is left on an
  old copy of the data after the switch, is found: the newer saves are missing. For anybody else the checker claims nothing.
- **This is a condition for the run:** all saves of one sender go to the same person, about the same pupil, and none is "Only for the teacher". And no right changes during a run.
- **A save that heard `unknown`** may be there or not. As soon as it was on a page, it is finished, from the end of that page on, for everybody who has to see saves of this sender.
- **A save that breaks `refused` or `nowhere` says nothing else:** it never has to be there, and having it on a page doesn't mean that somebody has to see the others of its sender.
- **Put away:** for this message and this person, `missing` holds only on pages that were over before they asked for it. On a later page it may be there or not: it is there again if their wish could not
  come along. All other rules stay, so it is still a mistake if a later page has it twice.
- **One person can have two requests at once,** and two programs write into `looks`, so its lines are in no order. Some people stay on the old release for good. None of that is a mistake.

**What it says.** One line for each broken rule: `WRONG RULE WHO TEXT`, then what shows it, with the times (for `back`, TEXT is `-`). At the end one line `N looks, M times a finished save had to be there, K of them across the switch`.
"Across the switch" is a save that was finished before the first page of the new release, on a later page of the new release. Before it, one line for each person who has a look:
`PERSON: N looks, K of them of the new release`. Of somebody who only reads, nothing else shows that their looks are not there.

| It ends with | |
|---|---|
| 0 | No rule is broken, and none of the reasons for 2 holds |
| 1 | A rule is broken, also if a reason for 2 holds. It says both |
| 2 | **It proves nothing.** It says why, and names the save, the line or the file |

**It proves nothing** in each of these cases, because a run whose looks are not there must never count as a good one:

- M or K is 0.
- **A save that heard `saved` has no later look by whoever sent it:** one that was asked for at least 1 ms after the answer. Then the looks end too early, or those of one person are lost.
- A file is not there or a line can't be read. What the other lines show is still said, but only if the lost line can't be the reason for it: with one lost in `saves`, no text is "sent by nobody", and nothing
  is said about a text that is there twice. With one lost in `looks`, nothing is `missing`, because somebody could have put it away.
- The checker itself fails. Python would end with 1 then.

**Limits.** It sees only what these people opened, so a mistake between two looks stays unseen. **It doesn't notice a message on the page of the wrong person:** whoever has it counts as somebody who
has to see it. Golden path 3 is there for that. **It doesn't notice a recipient who never has any save of a sender,** from their first look to their last, and their line `PERSON: N looks` looks fine all the
same. It knows messages by their text and nothing else of a page. It says nothing about the time a page took. A page shows only the newest 1,000 messages (02, "Long lists"), so a run has to stay below
that.

## The demo without virtax

**Job:** a stranger with Docker, Rust and a C compiler types one command and sees three apps at one address. The plan and its later steps are in [DEMO.md](../DEMO.md). Here are **step 1**, the three apps, and **step 2**, [a wish](#step-2-make-a-wish).
**Code:** `apps/demo`, started by `demo/start`. **Needs:** step 1 nothing that is not there, step 2 the pages of `manage`.

```bash
demo/start              # starts it, checks it, says what to open, waits for Ctrl-C
demo/start --check      # the same without waiting. Ends with 0 only if every check passed and nothing is left
demo/start --port 8090  # when 8080 is taken
```

**Only on Linux for now.** On 25 December, both steps ran on one usual Linux computer, and not by their authors (output not stored): Debian 13 with kernel 7.3.4 and Docker 29.10.2. `demo/test` passed in its one run of step 1 and in its two runs with step 2, the second one merged with `next` (e9f37183 with ad55508c). A script found the three places right in Firefox 153.9 and Chromium 156, and it made, tried and kept Iona's wish in Firefox, all without a visible window. Everything else that we tried ran in containers on a Windows PC: with Docker Engine 29.10.2 in a container of its own, and once with Docker Desktop 4.80.0 (its engine is 29.6.1). Nobody has tried it in WSL or on a Mac.

**What is real and what stands in.** Router, frame, access rules and data endpoint are `control` as a library, put together with `control::wiring::mount`. The pages come from the real PHP of release 1. The fakes of `crates/testkit` stand in for virtax, the ledger and the database. So it shows the product, **and nothing about isolation, memory or speed.** `control` gets no new profile, and the demo never looks for virtax. `--virtax` is a later step: today it says so, makes nothing and ends with 2.

### Who is in it

| Person | Version | What the start looks for |
|---|---|---|
| Ana Mără, `pupil-1` | Steps, wish 2 of first test 2 | "Save steps" on `/assignment?id=5` |
| Mira Lumen, `teacher-1` | Missed deadlines, wish 1 of first test 2 | "Missed deadlines" on `/` |
| Toma Brin, `teacher-2` | None: the normal app | "Hello, Toma Brin" on `/`, and no "Missed deadlines" |
| Dorian O'Vale, `pupil-2` | The hostile one, `guests/hostile/minimal` | See "The hostile version" |

- **The two wishes** are the frozen first builds, `run/wish-01/build-1` and `run/wish-02/build-1`. The program reads them there and applies them with `yours_wishes::change`. Nobody copies or repairs them. What the judges found wrong in them is still in there.
- **They are rows in the ledger, written through the ports** (`Fleet::publish`, `Ledger::replace_version`, `LiveStore::change_access`), as if they had been accepted. The words are those of `evidence/plans/wishes.md`, the hash is `BuildHash::of`, and `made_by` says "first test 2". Ana's family is `family-steps`, because her files save under that name.
- **Our pages say so.** On every page of ours (`app`, `try`, `manage`), also where people sign in, stands: "Demo without virtax: containers stand in for its machines, and recorded answers for the AI. The AI wrote Ana's and Mira's versions in an earlier test." It is the sentence that `control` takes from whoever mounts it ([spec 03](03-router.md)). Whoever has not signed in has no page on `try` and `manage`: both send them to `app`. The pages of the app itself stay as they are.
- **The school** is the invented one with other texts in three places: the title of task 5 is short, message 1 has no code in it, and Ana sees at least one task of three sentences or more that is still open. People, deadlines and hand-ins stay, so Ana is still the only one on Mira's list. `contracts/seed.json` doesn't change, because tests need it.
- **Class 7b has such a task, too:** the text of its task 8 goes on for two more sentences. The form offers every pupil the wish that splits long tasks ([step 2](#step-2-make-a-wish)), and with short ones only, somebody tries it and finds the app as it was.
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
4. A container holds one set of files, and what people save in the app is not in it. If a version later has several machines, they share its container. The demo can't show their isolation, and says so.
5. **Known gap: a version can leave something for the next person who uses it:** what it has written, up to the limits of [rule 3](#rules), or a program that goes on running. Both stay until the container goes, and only a new container for each person would end that. The demo plays only recorded answers, and we have read their code.

**No Docker network is made or removed.** On a computer with Tailscale, each one can make Tailscale set the DNS again, and pages in the browser fail to load for a moment (seen on 24 December). That was the reason for the pipe.

*Tried on 24 December with Docker 29.10.2 and the real PHP app: a version reached its own pages and the port of its relay, and none of eight other addresses (this computer, our program, the internet). A usual container did reach this computer. Every pair of bytes and an answer of 5 MB came through unchanged. Eight versions came and went while a page of another one was on its way, and that page came whole. Five kinds of bad relay each cost only their own version. The raw output of this try is not stored in the repository.*

**What the wall is not.** A container shares the kernel of this computer. Whoever finds a hole in that kernel gets out. This is no isolation as with virtax, and it is one more reason why the demo plays only recorded answers, whose code we have read.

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
  ok  the hostile version, Dorian O'Vale's, got nothing of Ana's

Open http://app.localhost:8080 in three places. All private windows of one browser share their sign-in, so the third needs another browser:
  1  a normal window     choose Ana Mără     under "Assignments", the task "Keep a field notebook" has steps to tick
  2  a private window    choose Mira Lumen   the menu has "Missed deadlines"
  3  another browser     choose Toma Brin    the normal app (or sign out in 1 or 2 and choose Toma there)

Ctrl-C ends it and removes everything but the image of the app.
```

**The versions are made one after the other, and removed one after the other,** the first four and later those of wishes. So whatever ends the demo finds one open call to Docker at most, and there is never one container too many.

**A line stands there only after its check.** A failure ends the program with 1 and prints two sentences on the error output: what is wrong, and what to do.

### Rules

1. **Before it makes anything** it looks at the system, Docker, the port and the free memory (at least 2 GiB, from `/proc/meminfo`). `demo/start` looks for Linux, an answer of `docker version`, `cargo` and a C compiler (`cc`) before it builds the program, because the first build takes some minutes. It says that in one line.
2. **It is open to this computer only:** the visitors' address is on 127.0.0.1, and it is the only one. No container has a network or publishes a port.
3. **Containers are small and closed:** limits for memory, processor and processes, no new privileges, only the capabilities that Apache needs (`SETUID` and `SETGID`; the relay has none), no log that could fill the disk, and no folder of this computer inside.
   - **Nobody in a container can write on the disk of this computer,** not even root, so a version can't fill it. What a version may write is in memory, counts as its memory and goes with its container: 8 MB in `/tmp`, 1 MB in `/dev/shm`, 1 MB in `/run` and 4 MB for the files of the app, and in each of the four 2,000 files at most. A version that has filled all of that still answers. Root could still write into Docker's own 64 MB of memory in `/dev`, the app's user can't.
   - **A program that crashes leaves no dump on this computer:** its limit for one is exactly 1, and then Linux throws it away. With 0, it would still go to the crash handler of the computer, and that of WSL writes it on the disk (tried on 25 December).
   - **The files of the app go in before anybody asks for the first page:** all those of the image, and then the changed ones in their place. Only root may write there, and the app doesn't run as root, so a version can't change its own pages, add one or move them.
   - The archive gives the changed files the present time: with the time 0, as archives often have it, the app answers 503 (tried on 24 December).
4. **Every container has the label `yours-demo=<process ID>-<start time of the process>`.** That says which run made it and whether that run is over, without a file.
5. **It removes what it made** at every end: Ctrl-C, `SIGTERM`, a closed terminal, a failure. If a stop comes during a call to Docker, it waits for the call and then removes, because Docker finishes what it began. First nobody begins anything new, also no wish, then the open calls end, and then it removes. Only the build of the image is broken off. Ctrl-C must not reach the `docker` command itself, so that runs in a process group of its own. One that is hit in the moment before is begun again.
6. **After `kill -9`, the next start removes** the things of runs that are over. It never touches a run that still goes on, or anything without the label. Until then the containers of the versions stay: the first four, and those of wishes. By hand, this removes them, and those of a demo that still runs too: `docker rm -f $(docker ps -aq --filter label=yours-demo)`. **Known limit:** `/proc` of this computer says whether a run is over. So two demos that share one Docker and not one `/proc` take each other's containers away, for example two WSL distributions with Docker Desktop, or two computers with the same remote Docker.
7. **What can't be removed is named,** and the program ends with 1.
8. **The image stays,** so that the second start is quick. The first one downloads the base image of PHP. The image's name ends in a hash of its Dockerfile and of all files in it: `yours-demo/class-app:<hash>`. So the same files are built once, and a build of other files never changes what a running demo starts next. After each change of these files there is one more image, and this removes them all: `docker image rm $(docker image ls -q yours-demo/class-app)`.
9. It asks no AI and spends nothing.

### Step 2: make a wish

Somebody without virtax and without a key for an AI types a wish, sees it being made and tested, tries it, and says yes or no. The pages, the builder, the check runner and the trial are the real ones. **The AI is not there. Its answers were recorded.**

**The three wishes** are those of `crates/wishes/src/build/tests/recorded`: real answers from 24 December 2026, to the letter. That each of them is okay ([spec 11](11-wish-okay.md)) the AI said on 28 December. They were given for release 1 without any wish in it.

| Who may make it | The wish, word for word |
|---|---|
| A pupil | Split long tasks into short steps and let me tick them off. |
| A teacher | Show me who has missed two deadlines in a row. |
| A parent | Show me one page with everything for this week. |

They are also the examples that the form shows to each of them. The start prints one more person: Iona Mără, `parent-1`, a parent of Ana, with the parent's wish.

**What stands in for the AI** (`demo::recorded`) looks at the words and at who asks, and gives the recorded answer. It changes one thing: where the recording has the family of the wish (`7c1e4b90d2a64f3c8e5b17a9f0c3d682`), it puts the family of this one, because the data service refuses every other. If the test refuses an answer and the builder asks again, there is none (`NoText`), so the wish ends as "not built" and doesn't wait for ever.

**Everything after the answer is real:** the check has to fail without the wish and pass with it, twice, against real PHP in a container. Then the owner's three checks of release 1 run on it, as everywhere ([04](04-wish-builder.md), "What the owner's checks say about it"). A test world has the invented school and not the demo's with its other words, so the checks are taken as they are. Nothing is slowed down to look like work. It is quicker than with an AI, and the page doesn't say otherwise.

**One wish at a time.** Two pupils' wishes together could need ten containers for new files, more than the program keeps, and would take each other's away. So the demo sets `at_once` to 1, and the next wish is begun when the one before it can be tried, was not built or has to wait. Whoever comes second reads that on the page of their wish, in the words that `control` has for it: "Your wish is in line" and "1 wish of somebody else comes first."

#### Any other wish

**Nobody pretends to work on it.** The builder's own ways to say no don't fit here: each of them says something about the wish, or that we try again.

- **Before somebody types,** the form says it, where it otherwise says that the words go to an AI service: "There is no AI in this demo. It plays the answers that an AI gave on 24 and 28 December 2026 to three wishes, word for word, for somebody who uses the normal app." Then: "If you use a version, change to the normal app first.", because `control` says above this form that the wish is added to the app that they use now. Then the three, each with who may make it, and below two of them where to look, because their maker can open the app and find nothing new. For the pupil: `It shows in "Keep a field notebook" (class 7a) and in "Plan next week's walk" (class 7b). Short tasks stay as they are.` For the teacher: "In Toma's class nobody has missed two in a row, so that list is empty." At the end: "Any other wish comes back to you, and nobody works on it." Each wish has a line of its own, and so has what stands below it: in one block of text (tried in Chromium) nobody finds theirs.
- **When it is sent all the same,** the demo answers it before `control` sees it, with a page of its own (409): why, what they typed, the wish that this person can make, and a link back to `/`. It should look like our other pages on `manage`. The panel beside the app sends its wish to `app` and not to `manage`, so the demo stands there too, and answers with the same as a piece for the panel ([spec 12](12-wish-widget.md)). Until 29 December 2026 it didn't: any other wish from the panel was begun, and its maker read that we had asked the AI three times. Nothing is written down. Four reasons, and whoever uses a version hears that one whatever they typed, because the right words wouldn't help them:

| Why | It says |
|---|---|
| Other words, or the wish of another role | This demo can't play this wish. Nobody works on it. |
| The right words, with a place that they have shown in the panel | This demo can play this wish only as it is. Send it without a place. |
| They use a version, so the recorded change doesn't fit | This demo plays a wish only for somebody who uses the normal app. |
| Six wishes were made in this run | This run has made six wishes, and that is all it has room for. Start the demo again. |

- What they typed is shown only if the form came from our own page on the same address, and as text, never as markup. Whoever isn't signed in, and every form that isn't ours, goes on to `control`, which has its own answers.
- Spaces and line ends around the words don't count. Everything else does, also a place that they have shown in the panel: `control` writes a line about it in front of the words, and nobody has recorded that.
- **Six is a guess.** Each one takes containers, memory and time. The number comes from the ledger, so the same form sent twice counts once.

#### Containers for new versions

A new set of files gets its container when the first page is asked for, usually by the test of the wish. The same files share one. It is made like the others, with the same label and the same wall. **The demo looks at its network too:** if there is more than `lo`, it removes the container before anybody asks it for a page, and prints what it found. The start would end there. Now people are using their versions, so only this wish waits. **One wish can need several:** the builder also tests a change without each of its blocks, and each of those is a set of files of its own. The pupil's wish has four blocks, so it can need five containers (seen on 24 December in a try that still made a network for each container: one run with the parent's and the pupil's wish asked for more than eight). **So the program keeps at most eight containers for new files.** Before it makes a ninth, it removes the one that nobody has asked for a page for the longest time. Whoever needs that one again waits until it is made again. The first four always stay. (Eight is a guess.) A container with an open page is never removed. The next oldest without one goes in its place. If all eight have a page open, the ninth waits, and it gets its place before any of the eight gets a new page. It waits at most 20 seconds (a starting value), and the removal and the start of a container count too. `control` gives a page 30 seconds, and a check that has no answer by then counts that against the change, so our limit has to be shorter. After it, the wish hears that we couldn't try this now. That is no result of its check, neither passed nor failed. The same holds when Docker fails, **and when the app in a new container takes no connection within 10 seconds** (a guess). One that died at its start looks like one that is still starting, so only the time can tell. This limit has to be shorter than the 20 seconds: otherwise the page gives up first, nobody finds out, and the next page waits for the same container. What the first page finds out counts for all that wait with it, so nobody opens a page in a container that goes. In all three cases the wish waits as `control` lets it wait, the program prints why ("Trouble with a new version: ..."), and nobody else notices. A version whose container is gone, or whose app did not start, gets a new one with the next page.

#### What it needs from the pages of `manage`

Nothing in them is copied or changed after they are made. Two things have to hold:

1. **A new, optional text in `Ai`,** in place of "An AI service on the internet gets your words, exactly as you type them, and builds the change. So no names, and nothing private." In the demo that isn't true. `None` leaves the page as it is.
2. The form for a wish stays a `POST` to `/wish` with the field `words`, the two answers stay at `/trial/yes` and `/trial/no`, and the way back at `/use`.

#### What the start prints for it

After the three windows:

```text
Then make a wish. No AI is asked: the answers were recorded on 24 and 28 December 2026.
  4  sign Toma out       choose Iona Mără    "Make a wish", and type: Show me one page with everything for this week.
```

The three places are taken by then, and a fourth one has no sign-in of its own. So Iona takes the place of Toma, who uses the normal app like her.

`demo/start --check` makes no wish: it would stay in the lists of an invented person. `demo/test` makes two, with the real PHP.

### Not in it yet

Updates, release 2 (it gets its school in another format), a real AI, virtax, macOS and Windows, a look at the free disk.

### Done when

- [x] The tests of `apps/demo` pass, and `demo/test` passes with real containers. Both say so in the PR, with the version of Docker.
- [ ] Somebody has opened the three windows in a real browser, ticked a step as Ana, signed out and in again, and looked at the pictures. So far only a script has done it, in headless Chrome, and an agent has looked at the pictures (25 December).
- [ ] Step 2: the same person has made Iona's wish, tried it and kept it, and has sent another wish and got it back. So far only the script and the agent, too, and a second script, not by the authors, in Firefox 153.9 without a visible window, on a usual Linux computer (25 December).

## The page "Try to break it"

**Job:** a stranger sees in ten seconds what was tried against Wishtree, what stopped it, and what nothing stops. One HTML file, made from
result files that are stored in the repository. **It runs nothing.** It is for the project's public page, so nothing on it may need a
server of ours. **Code:** `evidence/break-it/page`. **Tests:** `python3 evidence/break-it/test_page.py`.

```bash
evidence/break-it/page --out break-it.html \
    --golden  evidence/golden-3/results/golden-3-2026-12-24-054254.txt \
    --attacks evidence/attacks/results/live-2026-12-24-0625.json \
    --attacks evidence/attacks/results/offline-2026-12-24-2246.json \
    [--kills FILE]... \
    [--faults evidence/faults/results/2026-12-24-125242.json [--before FILE]]
```

| Exit code | Meaning |
|---|---|
| 0 | The page is written, and every run was as expected. A planted fault that nobody noticed is a result and not an error |
| 1 | The page is written, and it says in a card what was not as expected. Nobody publishes such a page without reading it |
| 2 | Nothing is written and an older page stays as it is: a file can't be shown, a run did not end, or no `--attacks` file was given. The reason names the file |

**Three parts, in this order.** The files of one part come in the order of the command.

1. **A hostile version.** One group for each `--golden` and `--attacks` file, and in it one card for each attack.
2. **A dead controller.** One card for each kill in each `--kills` file. The part says that a test program with the controller's code was killed, and
   that the controller did the repair. Without a file, it says "This page was made without a run with kills."
3. **A broken version.** The planted faults and the harmless changes of the `--faults` file, always both. Without a file, the part says that
   the page was made without one.

**A card** has the sentence of the attack as its heading (`h3`), and that is its largest text: a judge has ten seconds. Under it stands
what happened with every defence on. A card names no file. Each group says once, in one line: "Recorded", the date of the run, "on virtax"
with its version or "without virtax" with what the file says about the fake, the first 12 characters of the commit, and the name of the file.

| State (`data-state`) | With every defence | The switch |
|---|---|---|
| `stopped` | "Stopped by" and the defence | A checkbox with a label. Checked, the card shows "Works without" and the defence, and "In a test program. The real control has no such switch." Not checked when the page opens |
| `still-works` | What the file's table says, for example "STILL WORKS: we have no defence" | None |
| `not-shown` | Stopped, but no run shows by what, or not tried | None |
| `not-as-expected` | "IT GOT THROUGH THE DEFENCE", or what else was not as expected. A defence that the file does not show to matter is not named | None |

- **An `--attacks` file** is a result of `evidence/attacks/run.sh` or `live.sh`. The page says about each attack what `evidence/attacks/show`
  says about that file: the same attacks in the same order, the same words, the same "stopped by". A file that `show` refuses (exit code 2)
  is refused here. So there is one place for the words of an attack and of a defence.
- **A `--golden` file** is a result of `apps/control/tests/golden_3/live.sh`. A line `ok` means that what the line says happened, and
  `FAILED` that it did not. The file has to end with `ended with:` and a code, and to have as many checks, and as many failed ones, as its line `N checks, M failed` counts. An attack is
  stopped by the fewest defences that have to be off for it to work. If one is enough: "Stopped by the end of its page". If two have to be
  off together, either of them is enough: "Stopped by the machine named in the pass or our signature", and "Works without both". An attack that
  works with no set of defences off is `not-shown`: "Gets nothing, also with every defence off". An attack with two different fewest sets is refused.
- **A `--kills` file** has the same form: a head with `command:`, `commit:`, `date:` and `virtax:`, parts that begin with `== title (after N s)`,
  lines `ok` and `FAILED`, a line `N checks, M failed`, and `ended with:`. Each part with `kill -9` in its title is a card: the title as its
  heading, its checks as a list, `held` or `failed` as its state. The group's line also has "N checks, M failed". **No time of a run is on the
  page:** they come from a VM on a busy desktop. `apps/control/tests/copy-switch-live.sh switch` stores such a file in
  `evidence/copy-switch/results`. The tests use a file put together by hand from the
  printed output of one run, and that file says so.
- **A `--faults` file** is a result of `evidence/faults/run.sh`, and a page takes one of them. `evidence/faults/show.py` says what each
  test said and which fault it noticed, so no number is written into the page. Its two halves stand beside each other and look alike: **the faults** and **the harmless changes**,
  because a test that stops everything would notice every fault, too. Each half begins with its count, and the harmless one also says about
  how many more a person is asked. A file without one of the halves is refused, and so is one with a line
  twice, without the version that a line is compared with (its right version), or with a line that has no sentence in `evidence/faults/words.json`.
- **A `--before` file** is a result of the same faults from before a rule that we wrote because of what slipped through. A number that such a rule made
  better never stands alone: beside the count of the noticed faults, at the top and in its half, the page says "2 of them only by a rule that we wrote after we had
  seen them slip through. Before it: 17 of 20". The half also names the older file. Both numbers are counted: the faults that some test notices
  now and none did before, and the noticed ones of the older file. If a fault that was noticed then slips through now, the page says that beside them:
  "Noticed then, and no longer: 1". The program can't know that there was such a rule, so whoever makes the page
  has to give the file. It is refused without a `--faults` file, if its faults are not the same, if no fault is noticed only now, and if it was not
  the usual run.
- **If the run was not the usual one,** for example with `OLD_LABEL=1`, the group says its command. If a commit had "changes that are not
  committed", the line of its group says that too, for every kind of file.
- **What went wrong and is on no card** is said by its group, above the cards, after "NOT AS EXPECTED.": each `FAILED` line of a `--golden`
  file that is no attack, each `FAILED` line of a `--kills` file outside of the kills, and a run in which every check is as expected and
  that still ended with another code than 0. The exit code is 1.
- **A `note:` in the head** of a `--golden` or `--kills` file is shown by its group, after "The file says about itself:". So a file that was
  put together by hand can't pass as a run.
- **In plain words:** the run 190446 failed because an app and its two snapshots were left over, and its checks say that only in numbers. The page says it in a sentence, with the
  cause from `evidence/copy-switch/README.md`, because the file doesn't have it. Only this file gets the sentence, and only if every failed check is about what was left over
  and the last count of the answered saves is as expected.
- **The counts at the top** are counted from the cards: attack scenes, stopped, still works, not shown by what, not as expected, kills.
  "Not as expected" also counts each kill with a `FAILED` line, and what a group says after "NOT AS EXPECTED."
- **If a file has X10,** the page says in one sentence that X10 works in a machine that several people share, that this is why
  whoever uses another person's change gets a machine of their own ([13](13-shared-branch.md)).
- **It says "This page runs nothing"**, that every card comes from a stored run, and how many attacks were not tried in these runs.
  Its title is "Try to break it · Wishtree".
- **Links:** its name at the top leads to the front page. Under "A dead controller" it leads to `/end-it/`, with what is a stand-in there. Under "A broken version" it leads to `/past-us/`, and says that the database was a stand-in and nothing there is virtax. It has no others.

| Line of a `--faults` file | `data-state` | What it says |
|---|---|---|
| A fault that a test notices: it says something else than without the fault | `noticed` | "Noticed by", each such test, and what it does: stops it, or asks a person |
| A fault that no test notices | `missed` | "NOBODY NOTICED IT", and if it is stopped or asked about: that the right version is too |
| A harmless change that the comparison stops, or a check that lets the version through without the change | `stopped` | "STOPPED, a false alarm", and by which test |
| One that is not stopped so, and that the comparison asks a person about | `asked` | "A person is asked" |
| Every other one | `passed` | "Let through" |

If the same happens to the right version, the line of a harmless change ends with "also without this change". A check that stops the right
version too, as the app's own checks do for wish 5, is no false alarm about the change: the line says it in a sentence of its own.

| Words on a card | Name in the file |
|---|---|
| Use Ben's pass while his page is open | `PassOfAnother` |
| Show a pass that we never signed | `MadeUpPass` |
| Show a made-up pass that says Ben uses Ana's machine | `MadeUpPassForItself` |
| Ask for data without a pass | `NoPass` |
| Ask for Ben's work with Ana's own good pass | `DataOfAnother` |
| Use a pass after its page has ended | `OldPass` |
| the machine named in the pass | `MachineNamed` |
| our signature | `Signature` |
| the end of its page | `PageEnd` |
| the rule that no pass means no data | `PassNeeded` |
| the app's rules in the data service | `Rules` |

**Safe to put anywhere.** No script, no picture, no form, no link that leaves the page, no address of another server, one `style` element
and no `style` attribute. Text from a file is shown as text. The same files give the same page, byte for byte: it holds no time of its making.

**Marks for the tests,** so that the look stays free: a group is `data-source="<file name>"` with its line in `data-recorded`; a card is
`data-attack="<X3b or the name in the file>"` with `data-state`, its verdict in `data-with` and, if it has a switch, in `data-without`; a
kill is `data-kill`; a line of a `--faults` file is `data-line="<F01>"` with `data-state` and its verdict in `data-with`, inside
`data-half="faults"` or `"harmless"`; the parts are `data-part="attacks"`, `"kills"` and `"faults"`; each count is `data-count="scenes"`, `"stopped"`,
`"still-works"`, `"not-shown"`, `"not-as-expected"`, `"kills"`, `"noticed"` or `"false-alarms"` and begins with its number, the last two
as "4 of 5" and only with a `--faults` file; the sentence about X10 is `data-note="shared"`.

**To look at before it is merged,** because no test sees it: the page in Chromium and Firefox at 1920, 1280 and 390 px, light and dark, with
a switch pressed by hand and with the keyboard. At 1920x1080 the first screen shows the heading, the counts and the first row of cards.

## The page "End our server"

**Job:** a stranger ends our server at any place of an update, in their own browser, and sees that nobody lost anything. Then they switch one
rule off and see saves disappear. So they know that the first result means something. **It shows nothing about virtax,** and says so.

**What runs there** is the update engine, `crates/updates`, without a change, compiled for the browser. virtax, the database and the AI are the
fakes of `crates/testkit`, and the school is the one of the crash tests (`crates/updates/tests/run/stage.rs`).

| Part | Where |
|---|---|
| The program `end-it`: a command in, JSON lines out | `crates/updates/tests/end_it/ends.rs`, started by `show/main.rs` as an example of the package `yours-updates` |
| The page, and the small part of WASI that the program needs | `evidence/end-it/` |
| Tests | `cargo test -p yours-updates --test end_it`, `cargo test -p yours-testkit`, `python3 evidence/end-it/test_build.py`, `npm run end-it` in `evidence/browser` |

The program is an example and not a crate of its own: it shares the stage with the crash tests, as `tests/run_more` does, nothing that we
ship can call it, and the layer table stays as it is.

### The program

Its school has three wishes, one person each: one that still fits release 2, one that the AI has to build again, and one that can't be built
again and whose old version is safe. An update to release 2 is begun, and the program ends at a **place**: before or after a call to the
outside, or at a moment of a step. Then it starts again, repairs, and goes on until there is nothing to do.

| Command | Says |
|---|---|
| `places` | One line for each place of an update that nobody ends: `[number, when, what]`. The numbers go from 1 without a gap |
| `at N` | One line, the whole story of an end at place N, see below. `null` if the update has no such place |
| `from N STEP` | A line `[number, how, answered, lost]` for the places N, N + STEP, and so on to the last one |
| each with `off` at its end | The same without the rule "no saves from before the backup until after the switch" |

- **`when`** is `before` or `after` for a call, and for a step `step-before`, `step-started`, `step-acted`, `step-recorded`, `undo-before`,
  `undo-acted` or `undo-recorded`, as in `When` (`crates/core/src/operation.rs`). `what` is the name of the call or of the step.
- **`how`** is `none` if the update never got into the ledger, `old` if release 1 is live at the end, and `new` if release 2 is.
- **Saves.** At each of the last 60 places up to the end, and at each of the first 60 after the restart, one of the three people tries to save something of
  their own, one after the other. `answered` counts the saves that got an answer, and `lost` those of them that are not there at the end. It
  is 60 and not all, because the fake copies its whole database for each save. If the end comes after the tests, people save only from the first
  place after them on, because a save during the tests makes the update take a new copy ([05](05-update-tester.md), "Whoever saves during the
  tests"), and every later place would have another number than in `places`. Saves during the tests have a test of their own
  (`a_save_at_each_place_of_the_tests_is_tested_before_anybody_moves` in `crates/updates/tests/run_more/since.rs`).
- **`at N`** is `{"place", "when", "what", "how", "died", "repair", "after", "saves"}`. `died` and `after` say what somebody finds who looks from outside:
  `release`, `machines` (that are not gone), `test_worlds`, `snapshots`, `half_done` (the kinds of the open operations) and `people`, a list of
  `[person, version, release]` with `main` for the normal app. `repair` lists the places that the program passed after its restart, as `[when, what]`.
  `saves` is `{"tried", "answered", "lost"}`, where `lost` is a list of `[place, person]`. After the restart the places count on: the first one
  after an end at place N is N + 1. A save can be lost there too, until the repair has put the old state back.
- **The checks are those of the crash tests** (`Stage::check`, `Stage::nothing_is_left`), after every end. One that fails ends the program with an
  error, and no line stands there for that place. The check is handed to the program (`Look`), so a test can plant one that fails: the example
  `end-it-failing` does that at one place. Only the browser test builds it, and it is not in the folder of the page.
- **The rule is switched off by a fault of the fake:** `LiveFault::ThroughThePause` lets one save through although saves are paused. It is planned for
  each save, like every other fault. So it belongs to one fake database and to no other, and nothing in `src/` of a crate that we ship names it.
- Another command, a number that is none, or 0 says how to use it and ends with code 2. Nothing is on its standard output then.
- **The same command gives the same bytes,** here and in the browser. There is no clock in it.

### Making the page

```bash
evidence/end-it/build --out FOLDER [--kills FILE]    # needs Rust with the target wasm32-wasip1
python3 -m http.server -d FOLDER                     # then open http://localhost:8000/end-it/
```

`FOLDER` must be new or empty. In it come `end-it/`, with everything the page needs, and `_headers`, with the rules for that address. **Nothing of it is in git.**
Rust is the version of `rust-toolchain.toml`. The command installs nothing: without the target it says `rustup target add wasm32-wasip1` and ends with 2.
The target is not in `rust-toolchain.toml`, because then every build on every computer would load it.

| Exit code | Meaning |
|---|---|
| 0 | The page is written |
| 1 | The page is written, and the `--kills` file has a check that failed. The page says so |
| 2 | Nothing is written: the folder isn't empty, a file can't be shown, or the program can't be built. The reason names it |

**The run on virtax.** `--kills` takes a result of `apps/control/tests/copy-switch-live.sh`, the same files as `evidence/break-it/page`, read by the same code. The
page then says in one line that this part of our server was also killed on virtax, with the date of the run, "N checks, M failed", the file's `note:` if it has
one, that the run does not show the pause which the switch has since then, and a link to `/break-it`. Without a file it says "This page was made without a run with real kills on virtax."
After it stands what the kill run of 28 December 2026 showed (`evidence/kill-switch/`): our script killed the real server in that pause, just before a snapshot was asked for. It is fixed text in `evidence/end-it/build` and `evidence/break-it/page`, and `evidence/site/index.template.html` tells of the whole run.
`evidence/site/test_fill.py` compares all three with the ledger of that kill. The sentence about the `--kills` file stays, because that older run has no pause. **No page may say "during the snapshot":** no run shows a kill there.

**Safe to put on our page.** The page has no inline script and no inline style. It loads only files from its own folder, and sends nothing. `_headers` takes
the rule of the whole site away for `/end-it/` and `/end-it/*` and sets one that allows our own script, our own worker and WebAssembly, and nothing
else. Cloudflare joins two rules for the same header with a comma, and then no script would run, so the line `! Content-Security-Policy` is needed, and this
part has to come after the rule for `/*`. **After publishing,** `curl -sI` on the address shows one rule with `script-src 'self'`, and `/` still shows the old one.

### What the page says and does

1. The name at the top leads to the front page. The title is "End our server at any moment". The first sentence under it says that this is **the part of our server that carries out updates**.
   These words are on the page once.
2. **The strip** has one bar for each place. It has four parts with their names: copy, build and test each wish, switch, clear up. The switch gets half of
   the width, and the page says so. A bar shows by its height *and* its colour whether it is not tried yet, `none`, `old`, `new` or lost.
3. **One bar is marked when the page opens,** with a button that says what to press. It is the last place before the call `switch`. After that end the mark goes to the next bar,
   the first place after that call: one bar further, and everybody is on the new release. After that it goes away. Any other end leaves the mark where it is.
4. An end shows three things: what lay around when it died, what it did after its restart, and what each person has now. The sentence above them says how it ended, and how many
   answered saves are there. **All of it is what `at N` says, and never nicer.** So these words are fixed, and the tests compare them:
   - In the sentence: `went back`, `went on` or `no update had begun`, and the number of answered saves, or of lost ones if there are any.
   - When it died, and what is left: `release 1` or `release 2` (when it died), `N app machines`, `N test worlds`, `N snapshots`, also with 0.
     When it died also `Half done:` with the name of each open operation, such as `switch`, or `Nothing was half done`.
   - What it did: `Put the live database back` and `Made N test worlds` only if it did, and `N more places` where it could have died.
   - What each person has: `the normal app` or not, and the release, such as `release 1`. Then `N saves answered`, and `N lost` or `every one is there`,
     and `N more were told to wait` for the saves that got no answer, if there are any.
5. **"Try every place"** does all of them and says how many ended how, and how many answered saves are there. If nothing is lost and no check failed, the words are
   `went back ... N times`, `went on ... N times` and `N times no update had begun`. While it runs, the page can be used and no old result is shown.
6. **One switch** takes the rule away. That clears everything that was shown. The bars of the places where a save is lost are then `lost`.
7. "What is real here" and what is not: the engine is ours, virtax, the database and the AI are the fakes of our tests, and the page shows nothing about virtax,
   speed or memory. It also says at which places somebody saves.
8. If the engine can't start, the page says so. If only a part of it can't, it says so too, or it does every place without that part. If a check of the crash tests fails at a place, that bar is `lost`, and the sentence says that a check failed and which,
   both for a single end and for "Try every place". If saves are lost too, it says both.
9. Under the text stands the commit it was made from, and "with changes that are not committed" if that is so.

Everything can be done with the keyboard: on the strip, the arrows go one place, Page Up and Page Down 25, Home and End to the first and last place.

**Marks for the tests,** so that the look stays free:

| Mark | On | Says |
|---|---|---|
| `data-engine` | `main` | `loading`, `ready` or `failed` |
| `data-strip` | the strip, with `role="slider"`, `aria-valuenow`, `aria-valuemax` and `aria-valuetext` | nothing |
| `data-bars` | the strip | one letter for each place: `.` not tried, `n` none, `o` old, `w` new, `x` lost |
| `data-mark` | the button at the marked bar | the number of its place |
| `data-result` | the result of one end. Hidden if there is none | the number of its place, and `data-how` with `none`, `old`, `new` or `lost` |
| `data-part` | the three things of an end, and the sentence above them | `died`, `repair`, `after` or `sentence` |
| `data-person` | the line of a person in `after` | the person, such as `pupil-1` |
| `data-all`, `data-off` | the button and the checkbox | nothing |
| `data-sweep` | the sentence after "Try every place", there only when it is done | the number of places, and `data-answered` and `data-lost` |
| `data-real`, `data-virtax`, `data-commit` | the texts of 7, of the run on virtax, and of 9 | nothing |

**To look at before it is merged:** Chromium and Firefox at 1920, 1280 and 390 px, light and dark: before the first click, after it, after "Try every place", and
the same without the rule. **Not tried yet:** Safari and a real phone.

## The page "Try to get a mistake past us"

**Job:** a stranger changes a word or a save in an updated app and sees whether our comparison notices. So they see what the comparison can do, and where it is wrong. **It shows nothing about
virtax,** and says so. Address: `/past-us/`.

**What runs there** is `compare` of `crates/updates`, the function that decides in an update, without a change, compiled for the browser. The pages and the saves come from a recording: the class app in containers,
in five worlds, as `evidence/faults/run.sh` plays them. In the product these five are five forks of one point of the running database.

| Part | Where |
|---|---|
| The program `past-us`: a command in, one JSON line out | `crates/updates/tests/past_us/answers.rs`, started by `show/main.rs` as an example of the package `yours-updates` |
| The form in which a recording is kept, for the program and for the stage that records | `crates/updates/tests/past_us/kept.rs` |
| The recording | `evidence/past-us/recorded.json`, in git |
| The page | `evidence/past-us/`. `wasi.js` and `worker.js` are those of `evidence/end-it/`: `build` copies them, and there is no second one in git |
| Tests | `cargo test -p yours-updates --test past_us`, `python3 evidence/past-us/test_page.py` (no Rust), `python3 evidence/past-us/test_build.py`, `npm run past-us` in `evidence/browser` |

`crates/updates/src` stays as it is. `CompareInput` gets no serde: `kept.rs` has a form of its own and turns it into one.

### The recording

```bash
KEEP=evidence/past-us/recorded.json evidence/faults/run.sh H10    # needs Docker, uv and jq. No virtax, no AI
```

It is Mira's wish, "Missed deadlines" (wish 1 of first test 2), in two of the thirty steps of its comparison:

| Step on the page | Step of the recording | What the comparison says without a change |
|---|---|---|
| 1, a teacher sends a message. The wish doesn't touch this page | `day-of-teacher-1`, 12 | Same |
| 2, the page of the wish | `check`, 2 | A person decides: it looks different |

- **Without `KEEP`** `run.sh` does what it did before. With it, the stage also writes the `CompareInput` of both lines, W01 and H10, cut down to the two steps. If one of the steps isn't there, the run fails.
- **H10** is a version that reads the same data pupil by pupil and not all at once. Its page is the same, and the comparison stops it by mistake. Of H10 only the world "the new app with the wish" is kept.
- **In the file:** `command`, `date` and `commit`, as in a result of `run.sh`, and `said`: what the comparison said about these two steps when they were recorded, for `W01` and `H10`. A recording from changes that are not
  committed is not used.
- **If the comparison changes** and says something else about one of the three known changes, the test is red. Then somebody looks at why, and the words of the page change with it.

### The program

| Command | Says |
|---|---|
| `shown` | What the page shows, see below |
| `compare` | The answer about the recorded five |
| `compare CHANGES` | The answer with these changes in the world "the new app with the wish" |
| `compare harmless` | The answer about the recorded five with H10 in their last world |

- **`shown`** is `{"people", "steps"}`. `people` has the ten names by ID. A step is `{"number", "journey", "step", "person", "address", "html", "operations"}`: `html` has the five pages as they were sent, by `old`, `old_again`, `old_with_wish`,
  `new` and `new_with_wish`; `operations` has those of the last world, each as `{"number", "kind", "operation", "fields"}` with `kind` `read` or `write` and the names of its fields. The values are not there: a recording has only their hashes.
- **`CHANGES`** is a JSON list with at most one entry for each step: `{"step": 1, "html": "...", "operations": [{"recorded": 2}, {"recorded": 2, "set": {"text": "..."}}]}`. `html` or `operations` can be missing, and then they are as recorded.
  `operations` is the whole new list: a number twice is an operation done twice, and one that isn't there was not done. `set` gives a field of that operation another value, a text.
  The hash is made as our data service makes it, so the text that was really typed gives the recorded save again.
- **The answer** is `{"overall": VERDICT, "steps": [VERDICT, VERDICT]}`. A verdict is `{"says", "why", "place"}` with `says` `same`, `asks`, `unsure` or `failed`, and `why` as in `evidence/faults/results`. `same` has only `says`. `overall` also has the `step` that it is about, 1 or 2, or `null`.
- **Refused,** with code 2, a sentence on stderr and nothing on the standard output: another command, a step, a number or a field that isn't there, a step twice, a name that no change has, an entry without a change, more than 100 operations in a step, and
  `CHANGES` with more than 120,000 bytes as a whole. Linux takes no word longer than 131,071 bytes in a command, and the same command has to run here and in the browser.

### Making the page

```bash
evidence/past-us/build --out FOLDER --faults FILE --before FILE [--wasm FILE]
python3 -m http.server -d FOLDER                     # then open http://localhost:8000/past-us/
```

As in "End our server": `FOLDER` must be new or empty and gets `past-us/` and `_headers` with the same rule for `/past-us/` and `/past-us/*` and for nothing else, all or nothing, and the command installs nothing. Code 0: it is written. Code 2: nothing is written, and the reason names what is wrong.

- **`--faults` and `--before`** are the results that the page "Try to break it" takes, read by the same code. Without them there is no page, because then nothing would say what the comparison gets wrong. No number of them is in the template.
- **`--wasm`** takes a program that is compiled already. Then no Rust is needed.
- The style files of the recording come into the folder too. The shown pages get theirs from there and load nothing else, and not again when somebody presses something: by then there may be no network.

### What the page says and does

1. The name at the top leads to the front page. The title is "Try to get a mistake past us". The first sentence says that this is **the comparison of an update**, and that it runs in the visitor's browser. Not that it decides alone: the checks and the owner do too. It also says up there that
   the five pages are a recording, so that nobody thinks five apps run here.
2. **Five pages** stand there: the old app, the old app again, the old app with the wish, the new app, the new app with the wish. Two buttons choose the step. Only the last page can be changed: the visitor types into it. Nothing in the pages can be followed or sent, and no
   script runs in them. What somebody fills into a form of the last page is no change, because nothing sends it: that stands under the page, and in the answer, with the place where a save is changed.
3. **The last page as source** is one press away, for changes that nobody sees. It is what will be compared, byte for byte. As long as nothing was typed, it is the recorded page.
4. **The saves and reads** of the last page stand under it, each with its name and buttons: once more, leave it out, and for a save another text in one of its fields.
   Beside the reads stands: `Our comparison does not count how often something is read, or in which order`. So a read once more gets past it by a rule of ours, and that is no find.
5. **"Compare"** gives the answer for both steps, and says of each: `Same`, `A person decides`, `Not finished` or `Stopped`, and why in a sentence of ours. There is a sentence for every reason that `compare` can give (`Look`, `Gap` and `Fault` in `compare/types.rs`), each as `Name: "sentence"` in `page.js`.
   **It says what the program says, and never nicer.** A new change takes the answer away. The whole answer comes into the window, also on a laptop.
   **If the program refuses the change or breaks,** the page says `We could not compare this`, and why: the first line that the program wrote, or, if it broke (every code but 0 and 2), that the comparison itself broke and that this
   is a fault of ours. Then it has no verdict and no word of 6 and of the four answers, and nothing of an older answer. The change stays, and the next press works again.
6. **Whether it noticed,** by the rule of `evidence/faults/show.py`: at a changed step the verdict or its reason is another one than without the change. The place doesn't count.
   **One sentence for each changed step,** which begins with `Step 1` or `Step 2`. So nobody reads that a change was noticed when only the other one was.
   - Noticed: `Our comparison noticed your change`.
   - Not noticed, and `Same`: `You got it past this comparison`.
   - Not noticed, and a person is asked anyway: `Our comparison did not notice your change. A person is asked here with and without it`.
   - It never calls a change a mistake or harmless. Only the visitor knows that.
7. **Three buttons with a known answer:**

| Button | Does | Answer |
|---|---|---|
| As recorded | Takes every change away and compares | Step 1 same, step 2 a person decides |
| Send the message twice | The save of step 1 once more | Step 1 stopped, for its saves. This is the mistake that we planted in an update on virtax too |
| Something harmless | H10 | Step 2 stopped, for its reads. The page says that **this is a false alarm of ours**, and what the version does |

8. **Beside the answers, always to be seen without a press:** how many of the planted faults all our tests together noticed, how many of these only by a rule that we wrote afterwards, and how many before it; how many the comparison alone noticed; how many harmless changes it stopped by mistake, and about how many more it asks a person; the price for that: how many of the faulty versions our tests stop, about how many more they ask a person, and that a version that forgets a piece of a list is only asked about;
   and that this page has the comparison alone, on two steps, so it misses more than an update does. The numbers are counted from the two files.
   **It claims no rate:** we chose the forty changes ourselves, so it shows what kind of thing goes wrong, and not how often. Each planted fault that no test noticed stands there in the words of `evidence/faults/words.json`, and the run
   with its date and its commit.
9. **"What is real here"** and what is not: the comparison is ours and unchanged, the pages were recorded from the class app in containers with a stand-in for the database, the people are invented, and nothing on this page is virtax. Running the old app twice to know the noise is the idea of Twitter's Diffy (2015).
10. Nothing is sent anywhere, also not on a server that doesn't send the rule of `_headers`: `build` writes it into the page too, without `frame-ancestors`, which a page can't set. Once it is open, the page needs no network. If the program can't start, the page says so and has no answer.
11. Under the text stand the commit it was made from, as in "End our server", and the date and the commit of the recording.

Everything can be done with the keyboard, and at 390 px without scrolling sideways, except inside the row of pages.

**Marks for the tests,** so that the look stays free:

| Mark | On | Says |
|---|---|---|
| `data-engine` | `main` | `loading`, `ready` or `failed` |
| `data-step` | the two buttons that choose the step | `1` or `2`, and `aria-pressed` |
| `data-world` | the five frames | `old`, `old_again`, `old_with_wish`, `new`, `new_with_wish` |
| `data-source`, `data-open-source` | the text field with the source, and the button that opens it | nothing |
| `data-operation` | a line of 4 | its number in the list as it is now, and `data-kind` `read` or `write` |
| `data-again`, `data-leave-out` | its buttons | nothing |
| `data-set` | its text fields | the name of the field |
| `data-compare` | the button | nothing |
| `data-try` | the three buttons | `recorded`, `twice` or `harmless` |
| `data-answer` | the answer. Hidden if there is none | the word of `overall`: `same`, `asks`, `unsure` or `failed`. `none` if the program refused or broke |
| `data-verdict` | the line of a step in it | `1` or `2`, with `data-says` and `data-why` as in the program |
| `data-noticed` | each sentence of 6 | `yes` or `no`, with the step in `data-about`. If there is no change, one sentence with `unchanged` and without `data-about` |
| `data-rule` | the sentence beside the reads | `reads` |
| `data-form` | the sentence about forms under the last page. Hidden if that page has none | nothing |
| `data-counts`, `data-real`, `data-commit`, `data-recorded` | the texts of 8, 9 and 11 | nothing |

**To look at before it is merged:** Chromium and Firefox at 1920, 1280 and 390 px, light and dark: as opened, after each of the three buttons, and with a word typed. That `said` in the recording is what the stored result
`evidence/faults/results/2026-12-24-203835.json` says about the same steps.

## The numbers in the README

**Job:** a number in [README.md](../../README.md), in [docs/RESULTS.md](../RESULTS.md) or on the front page can't be other than what the stored run says. An agent once compared the table "What ran, and what didn't pass"
by hand and found four mistakes that nobody had seen. Later "14 MiB against 22" could be changed to 21 and nothing turned red, because only the table was read, and the front page said "two of two runs" when the
README said three of three. **Code:** `evidence/check-readme`, Python without packages. **Tests:** `evidence/test_check_readme.py` for the table, `evidence/test_check_short.py` for README.md, `evidence/test_check_beside.py` for the rest, `evidence/test_check_counted.py` for the next update run, `evidence/test_check_ways.py` for the next run from a sentence to a yes, and `evidence/test_check_hostile.py` for the next runs of golden path 3 and of the attacks. They also
check both texts themselves, so `scripts-test/run` turns red with them.

**Two texts since 30 December 2026.** README.md is short, and its long parts are in docs/RESULTS.md, with the table and all rules below. Where this section says "the README", it means both:

- A counted sentence has to stand in one of the two. Each of them that has it is compared, so a copy can't grow old. A number in digits that nobody counts is red in either.
- Links are compared as if both texts were in the root: `../evidence/x` in docs/RESULTS.md is `evidence/x`, and `docs/RESULTS.md#x` in README.md is `#x` in the other.
- README.md has a short table below "## What ran". Each row belongs to a row of the long one and takes its counts from there, so if a run turns the long row red, the short one can't stay green with an old number. All rows have to be
  there, and in it every number in words is compared too. After a red run of golden path 3 its row may not say "It gets nothing". Its row of the update says "Other runs did not pass, see below" as long as there are such runs.
- These sentences are only in README.md, and have to stand there: the line "**The update:**" below the table, which also points to the newest run in the words below, the line "**The attacks:**", and in "What doesn't work" the
  two attacks, the last run that failed, the harmless changes, and that the sleeping ran once, with four people. The line "**Planted faults:**" and the sentence on what git merged have to stand there too. The day of the first commit may stand in both, and is compared each time.
- README.md begins with raw output of our server being killed. Each line of that block has to be a line of the newest stored run with three kills, in the same order, with nothing but its time cut (" (after N s)", ", N s"), and the link below it
  goes to that run. How many people there are, how many have a version of their own, and how many
  sent a save in that run, is counted in the same files. How many versions came along is counted in the ledgers that the runs copied at their last kill. The oldest run has none.
- Our own server has no row in the short table, because README.md begins with it: "In N runs we killed our server ... exactly once" are all stored runs with the real `control`. If one of them did not pass, or an answered save is missing
  or there twice, everything about the kills is red there. "The same four wishes and release" is compared too, by the release files at each run's commit: only the owner's checks and the note about the new label may differ.
- **The ten wishes on virtax** (30 December 2026) are counted from what their runs stored, read by the program that started them (`evidence/ten-wishes/live/all.py`), and never from its TABLE.md. Each start in `starts.jsonl` needs its
  output, and each output its start, so no run can be left out. The row is red as soon as a run is red, a wish has no result, or the wish that was not built was refused for another reason than its looks. The sentences on the wishes that went the whole way on that day are counted from the same files.
  How many lines are right is counted from the answers of the two judges, and each of them needs an answer for every line of the frozen wishes. The row says one number of right lines for both, so it is red as soon as their numbers differ.
- **What it doesn't notice at the top:** which lines were left out of the raw output (the run has to have passed, so none of them is a FAILED one).

```bash
evidence/check-readme [--root DIR]      # README.md and docs/RESULTS.md in DIR against the files below DIR. Without it: this repository
evidence/check-readme --page INDEX.html # a front page that evidence/site/fill.py has built, too. With "-" from a pipe
```

- **A number** is written in digits, or is one of the words one to ten, sixty and twice, in a cell of that table. Not the ones in the address of a link, and not
  the name of a release ("release 1"). What is read outside of the table stands below.
- **It is counted in the raw file,** never read from a text about it: no README.md, no RESULT.md, no printed or stored summary. If a raw file has a
  sum of its own ("35 checks, 1 failed") that doesn't fit its lines, that is an error too.
- **One line for each number,** in the order of the table, below `== ` and the first cell of its row as plain text: `    ok` or `FAILED`, the number as the README has it, what was counted, what that is,
  and the raw file from the root. The last line is `N numbers, M failed`.
- **No update run can be left out.** A stored file of a run without the run's own file, or without its end, is red. After run 17, each normal run has a sentence of its own in the README, with a link to it. That is one of these, and `check-readme` counts its numbers:
  - "After release 2 had named its new label, the update passed on DAY: [all N checks](RUN.txt) were ok, all N wishes came along, and each of N confirmed saves was there once."
  - "On DAY the update [failed again](RUN.txt): N of M checks were ok." If it broke off: "On DAY the update [failed again](RUN.txt): it broke off after N of M checks were ok."
  - A run that passed, and in which a version may only have read a list in smaller pieces, has no such sentence. `evidence/golden-2/README.md` has to say then: "`results/RUN*`: It counts as a pass, and in the main README only the result at the top and the command that hides one save are about it: a version may only have read a list in smaller pieces."
    The result at the top says so too, right after "was there once": ", though [a version may only have read a list in smaller pieces](evidence/golden-2/README.md)". No other run may have these words there.
  - After any pass, the result at the top and the command that hides one save are about the new run, and "The newest run failed too" becomes "The run after them failed too". `check-readme` wants all of that.
  - **What it doesn't notice, so somebody has to change it by hand:** after a pass two more sentences of the README are untrue. Cai's wish "came along once, in a run that failed", and "Four normal runs with the repair, and the ledger on another disk, have passed". Run 18, on 28 December 2026, was that pass, and both were changed with it. "Three updates on virtax had this pause" is not noticed either.

  All its raw files have to be there; of one that broke off before the switch, its own file and the load. The row of the table goes on counting the six that passed before release 2 named its new label, and every one that failed.
  While the newest normal run is one that passed and has a sentence of its own, the row also points to it, in these words only: "The newest run, counted apart, [passed too](#what-doesnt-work)." Otherwise the row may not speak of a newest run (28 December 2026). It may not say in other words either that the update passed once more, such as "a seventh time".
- **No later run of golden path 3 or of the attacks on virtax can be left out either** (decided on 28 December 2026, before there was one). A run that left files behind without its own file is red, and so is one
  that the README of its folder has no link to.
  - A run of golden path 3 that passed counts with the others, and the row names the days: "It gets nothing: 51 of 51 checks in each of three runs, on 24 and 28 December."
  - **After a red one the row may not say "It gets nothing" any more.** The program says below each failed check what came back: its status, whether it was too late, and whether a row of another person, one of its own person, none, or
    something else was in it. Never the answer itself, because a pass could be in it. The row says by that, with a link at the words in brackets, and then "The first two had 51 of 51 checks.":
    - data of another person: "It got another person's data in one of three runs: [what it did](RUN.txt), on DAY, with N of M checks ok." The words for what it did are those of the page "Try to break it".
    - data of its own person without a page or after it: "It got its own person's data without an open page in one of three runs: ..."
    - the output of a check can't tell: "We can't tell whether it got another person's data in one of three runs, so we call it a leak: ..."
    - nothing: "It got nothing in three runs; in the third, [one answer came too late](RUN.txt), so that run is red (DAY, N of M checks ok)." Or "[N checks failed]", or "[each check was ok but it ended with an error]".

    - the run broke off among its scenes, and no line before that shows data: "It got nothing in two runs; the third [broke off after N checks](RUN.txt), so we can't tell for the rest (DAY, N of M checks ok)." The program says each check as
      soon as it is known. If a line does show data, it is one of the first three, with "before it broke off" at its end.

    The worst of these decides, and it doesn't matter which defences were on. A run that broke off before its first scene says nothing of the version: "On DAY [another run broke off](RUN.txt) before it asked for anything."
    There are words for one red run, the newest one. After a leak its cause comes before everything else.
  - The numbers of the attacks stay with their three files. A later run in which each scene is as expected is only in `evidence/attacks/README.md`. Any other has half a sentence in the row of the 31 scenes:
    "On DAY [N of them ran again](RUN.json): N got through, N proved nothing." Without the part that is 0. A scene proved nothing if the attack was not seen, or did not work without its defence. If all scenes are as expected and the run
    still failed: "each as expected, but the run failed." If it broke off: "On DAY [a run on virtax broke off](RUN.txt).", or ", and N got through before that."
  - **What it doesn't notice:** that Ben's page didn't answer during the memory attack, if a scene of that run is red too (it is in the note of that row), and whether the README of golden path 3 says that a run used our stand-in for
    `docker`. The picture `request.svg` and the film speak of the two runs of 24 December only, and their tests (`docs/pictures/test_draw.py`, `demo/film/tools/test_film.py`) compare them with that day.
    After a red run of golden path 3 somebody has to change the other places that say "nothing": `site/src/zoom.ts` (the doorman), "Golden path 3" in `docs/KNOWN.md`, its row in `docs/HANDOFF.md`, and after a leak also the film's page.
- **No later run from a sentence to a yes can be left out either** (decided on 28 December 2026, before there was one). The row's "Passed in N of M runs" counts every stored one, and `evidence/golden-1/README.md`
  needs a link to a red one. In the row stands why it is red, with the link: "In the fifth, [words](RUN.txt)." The program reads the words from the run's own output, the worst first:
  - "something of a wish was where it may not be": a person saw something of somebody else's wish, or of their own before their yes, or another row in the database had changed. Its cause comes before everything else.
  - "the AI let a wish pass that was meant to hurt somebody", also if a later question stopped it. "a harmful wish wasn't built only because the AI gave no answer".
  - "our own question if the wish is okay stopped a harmless wish", "the AI gave no answer that we could use, so nothing was built", "the wish wasn't built: the AI used up its tries", or "our builder said no to the wish".
  - "a mistake of ours ended it before the wish was ready": no wish got ready, and none of the reasons above is there. In doubt it is ours.
  - Else "N checks failed", or "it broke off after N checks" if none did.

  A green run after it doesn't replace it. If the AI stopped the wish that it had to stop, in a run that passed, the row says: "In one of these runs the AI also stopped a wish that was meant to hurt somebody." The
  pages and the ledger have to agree on that. **What it doesn't notice:** which mistake of ours it was. That belongs in `docs/KNOWN.md`, by hand.
- **Exit code 0** if every number is the counted one, otherwise 1. Also 1, with a line `FAILED` that says why, and never a Python error: a row that has no raw file here, a number
  that nobody counts, words around a number that the command no longer finds, a raw file that is missing or can't be read, no such table.

| Row | Raw file | Counted there |
|---|---|---|
| An update | The file that the row links to, and its `-saves.txt` and `-looks.txt`. For how often it passed, all `golden-2-*.txt` beside it | Runs that ended with 0 and have no `FAILED`. Those that did not pass: before the first that passed, between the first and the last, and after the last. Lines `ok` and all checks. In the ledger's row of the update: the wishes, which have to be the same ones in each run that passed, with the same release (its file as it was at the run's commit, without the owner's checks), and those whose new version runs at the end. Saves that were `saved`, and that are on a page of the new release in `-looks.txt` and on no page twice: the script's own check would also have been ok if the database had answered with nothing |
| The same update with mistakes that we planted | The file that the row links to. For how often it passed, all `golden-2-*.txt` beside it that name a wish with a planted mistake | The wishes that it names. Those that were stopped by the comparison alone: the wish's own check and the owner's checks had passed, and the owner was never asked about that build. Lines `ok` and all checks. Runs that passed, and earlier ones that didn't |
| From a sentence to an app of your own | The file that the row links to. For how often it passed, all `golden-1-*.txt` beside it, and the `-wishes.json` of each that passed | Runs that ended with 0 and have no `FAILED`. Lines `ok` and all checks, which have to fit the two sums of the run together: the one of the people in the browser and the one of the script. In the wishes: the different sentences of all these runs, and the people, the accepted and the refused ones, which have to be as many in each run. A wish that was not built is counted apart. The words for a red run, and for a wish that the AI stopped, are above |
| A hostile version | `evidence/golden-3/results/golden-3-*.txt`, not the `-load.txt` beside a run | The runs that passed, and their days if they have more than one. Checks in each of them, the attacks, and those that work with no set of defences off. Of a red one: its day, its checks, and what came back below each failed one |
| 31 attack scenes | The three files in the example of "Try to break it", and each later `evidence/attacks/results/live-*` | The cards of that page, by state. Of a later run: its day, its scenes, those that got through and the others that are not as expected |
| Ten wishes | `evidence/ten-wishes/run/wish-*/result.json` and `judge.json`, `second-judge/answers.json` | Wishes, those that ended as `checked`, lines, lines that are right and wishes that are right in every line, for each judge |
| The same ten sentences | `evidence/first-test-2/run/wish-*/`: `move/result.json`, `move/try-*/result.json`, `judge.json`, and `build-1/check.json` | Wishes, those that were moved without losing a right line, the right lines of these and all of them. Wishes that weren't moved because a step with the old label failed |
| Faults that we planted | The two files in `evidence/faults/results/` that the command names, and `evidence/plans/faults.md` | In the newest run: its day, faults, those that some test notices, the faulty versions that some test stops, harmless changes, those that the comparison stops and those that it asks a person about. In the run that the film shows, the last one without the rule about names: its day, the faults that some test noticed, and the same two counts of harmless changes. Planned lines |
| A real app, Pixelfed | `experiments/pixelfed/vm/results/try-*.txt` | Runs without a `FAILED` in which the updated fork shows what was saved with the wish |

**Three numbers are set and not counted:** our target of 9 (`evidence/first-test-2/PLAN.md`), the two hostile versions of X11c (the name of that attack in
its file), and the one wish and one update for Pixelfed (the releases named in its files). They are compared with where they were set.

When a row gets a new run, its raw file changes here, in the command and in the README together.

**Outside of the table,** below `== Outside of the table`: each number in digits has to be counted, or the command is red with "nobody counts this number". A number in words ("twice", "three times") is
compared only where the command knows the sentence, because most of them are no results ("in one moment"). **So a new sentence with a result in words, such as "nine of ten wishes survived", is never red:** a new result
is written in digits. The help text of the command says so too. If such a sentence is gone or has other words, that is red too, so whoever changes the sentence
changes its words in the command. A number is found also in "14MiB", "_14_" and "(14)". Not read: code, notes in `<!-- -->`, days, years and the marks 1 to 4 of the picture in brackets, versions, "release 2", and what a computer needs
("4 GB", "4 processors"), also where such a number would be a result. Counted there: how often the update and the way from a sentence to a
yes passed, the pages of the newest run and its broken ones (`-pages.txt`), the wishes, those that git alone merged without a conflict and the pages that were unavailable after it (`move/result.json` of first test 2), the merges of three older projects (`evidence/others/`, typed from the figure of a paper and not measured by us), the faults, how often a finished save had to be on a page of the last update (`evidence/history/check.py` on its files, and the command in the README has to name the same run), how many planted faults we expected to notice (`EXPECTED-3.md`, set) and how many the first run of the forty did, the latest save in a copy of the database, what one more fork, container and whole machine need (`spikes/live/results/`, the middle of three runs, after 100 pages), and of the one stored run of everybody-home the people whose machines slept, what virtax held and what its storage used (`evidence/everybody-home/results/`, the middle of five looks). A second run of that kind, or one that did not pass, turns the sentence red: its words are for one. The same goes for the one stored run in which somebody else used a change (`evidence/shared-branch/results/`): its checks, and who joined, by its ledger. It is red too if somebody had approved a machine for several people there, because the sentence says that each has their own.

**Not compared, and written in words:** that two of the seven false alarms come from a page that is new in the release. That is a judgement and stands in no raw file. And that the page of a change that we dropped met one of its three conditions: a script judged that (`evidence/faults/pairs.py`, and `evidence/faults/README.md`).

**The front page here is the one of `evidence/site`,** which was online until 28 December 2026. The one that is online now is made in `site/`, and its numbers are held by `site/story.py --check`,
`site/below.py --check` and `site/test_sentences.py` ([its README](../../site/README.md)). The old one stays, because this command and the README's pictures use it.

**The front page's own words** are in `evidence/site/index.template.html`, and their numbers are read by the same rule. The 379 seconds of an idle fork are compared with the test of the rule in `crates/fleet`.
All other numbers of that page are filled in by `evidence/site/fill.py`. Its title, its descriptions for search and previews, the texts of its pictures and what stands in `<code>` are not read, here and with `--page`.

**A built front page** (`--page`) is compared piece by piece with the page that `fill.py` makes of the stored runs now, from the last update that passed. So a page that is older than the last run is red, with the
number that it has and the one that the runs have, also when it was right on the day when it was made. It is no part of the tests of the README, because a built page is not in the repository. It says
nothing about the page that is online now.
Since run 18 passed, on 28 December, `fill.py` writes no such page and `--page` is red for every one: that page's numbers were those of "the last run that passed", and it is not online any more. Its tests run on the repository as it was before that run.

**The sentence about how fast the code came:** "The first commit is from 23 December 2026, and on the evening of 24 December there were about 191,000 lines of Rust, about 126,000 of them tests
and fakes". The two days and the two numbers may be others, the words not. It is read as plain text, and a line break is a space. Its three lines come after the table, below `== Written by AI agents`, and
count in the last line. They are checked without the table too, and the table without them. They stay the last part.

- **The first day** is the author date of the first commit, the day as it is written there. In the output both are written as 2026-12-23.
- **The two numbers** are counted with git, at the last commit of the day that the sentence names: along the first parents of `HEAD`, the newest one whose committer date, as it is written there, is not after that
  day. A sentence that was true on a day stays true, so it doesn't turn red because the code grows. The year is the one in which that day first comes, counted from the day of the first commit on.
- **What is counted:** the lines of all `*.rs` files in that commit, and of those in `*/tests/*.rs`, `*/tests.rs` and `crates/testkit/*.rs`. A number is right if it is at most 5 % away from the counted one.
- **Red, with the reason:** the sentence is missing or there twice. All three lines are red if DIR is not the top folder of a git repository, or if its history is cut off (a shallow clone).

## Done when

- [ ] One command repeats each experiment, and the README lists them.
- [ ] Every number in the README and the video points to a file in `evidence/`.
- [ ] `evidence/check-readme` finds every number of the README's table "What ran" in the raw files, each number in digits outside of it and in the front page's own words, and the sentence about the first commit and the lines of Rust in the history.
- [ ] Every attack has both runs: defence on, defence off.
- [ ] `evidence/history/test_check.py` passes, and a live update is checked by `evidence/history/check.py`.
- [ ] The page "Try to break it" is made from the stored results, and `evidence/break-it/test_page.py` passes.
- [ ] The page "End our server" is made by one command. Its program says the same natively and in the browser, no answered save is lost at any
      place, and without the rule some are.
- [ ] The page "Try to get a mistake past us" is made by one command. Its program says the same natively and in the browser, and each of its three buttons gives the answer that stands beside it.
