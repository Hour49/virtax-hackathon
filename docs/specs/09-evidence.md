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

**Job:** a stranger with Docker and Rust types one command and sees three apps at one address. The plan and its later steps are in [DEMO.md](../DEMO.md). Here are **step 1**, the three apps, and **step 2**, [a wish](#step-2-make-a-wish).
**Code:** `apps/demo`, started by `demo/start`. **Needs:** step 1 nothing that is not there, step 2 the pages of `manage` (#160).

```bash
demo/start              # starts it, checks it, says what to open, waits for Ctrl-C
demo/start --check      # the same without waiting. Ends with 0 only if every check passed and nothing is left
demo/start --port 8090  # when 8080 is taken
```

**Only on Linux for now, with Docker on the same computer.** With Docker Desktop, and with Docker on another computer, our program can't see which container asks for data. The start says so and ends.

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
- **Our pages say so.** On every page of ours (`app`, `try`, `manage`), also before somebody has signed in, stands: "Demo without virtax: containers stand in for its machines, and recorded answers for the AI. The finished wishes were made in first test 2." It is the sentence that `control` takes from whoever mounts it ([spec 03](03-router.md)). The pages of the app itself stay as they are.
- **The school** is the invented one with other texts in three places: the title of task 5 is short, message 1 has no code in it, and Ana sees at least one task of three sentences or more that is still open. People, deadlines and hand-ins stay, so Ana is still the only one on Mira's list. `contracts/seed.json` doesn't change, because tests need it.
- **The time stands still** at the school's "now", as in the offline profile. IDs are random.

### Who is asking for data

Each version, the main app too, has **a container of its own, shut in with a small relay of ours**:

```text
this computer                 the line (--internal)        the inner network (isolated)
our program  <-- questions --  relay  <-- questions --  the version's container
             --   pages    -->        --   pages    -->
```

- **The version is in the inner network only.** That one is `--internal` with `gateway_mode_ipv4=isolated`: no way out, and this computer has no address in it. So the version reaches its relay and nothing else: not this computer, not another version, not the internet.
- **The relay is in both.** It runs in the image of the app, as a user without rights, and passes on two things: pages to the app, and the app's questions to our program. It is a wire. It reads nothing and decides nothing.
- **The program listens for data on the line's own address on this computer,** a line for each version. **So the line on which a question comes says which version asks,** and nothing that the app says about itself counts.

1. The line also compares the sender's address with the address of its relay, and closes the connection if they differ.
2. The data endpoint wants the ID of a machine. The program sends **one page at a time into each container** and notes for which machine it is. Three windows are three containers, so nobody waits for another version. The lock in `apps/control/tests/release_checks/wire.rs`, one for the whole program, is no pattern for this.
3. A container holds one set of files and keeps nothing. If a version later has several machines, they share its container. The demo can't show their isolation, and says so.
4. **The start looks whether the wall is there.** After it has made an inner network, it asks Docker for this computer's address in it. If there is one, this Docker doesn't know the option: the demo removes what it made, says so and ends. We tried 29.10.2 and don't know which version was the first.

*Tried by hand on 24 December, Docker 29.10.2 on Debian 13. From the version's container, SSH on each address of this computer, the program's own line, the internet and outside names were unreachable. Pages and data came through the relay, and the sender was the relay's address. Before that, with one `--internal` network and no relay, SSH on this computer had answered. That is why the relay is there: from step 2 on, the demo runs code that somebody asks for while it runs.*

**Known problem, open.** On a computer with Tailscale, each Docker network that is made or removed can make Tailscale set the DNS again, and pages in the browser fail to load for a moment (seen on 24 December on our own computer, with many test runs side by side). A start makes eight networks and removes eight. **This has to be decided before somebody builds the wall.** One way that needs no network at all, not tried yet: the version runs with `--network none`, and the relay shares its closed network (`--network container:<version>`) and talks to our program over its standard input and output. There, a line is a pipe and no address.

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
  ok  the hostile version got nothing of Ana's

Open these, each in a window of its own (a private window keeps the sign-ins apart):
  1  http://app.localhost:8080     choose Ana Mără     the task "Keep a field notebook" has steps to tick
  2  http://app.localhost:8080     choose Mira Lumen   the menu has "Missed deadlines"
  3  http://app.localhost:8080     choose Toma Brin    the normal app

Ctrl-C ends it and removes everything but the image of the app.
```

**The four versions are made side by side, and removed side by side.** One after the other, each call to Docker is waited for alone. In a trial on 24 December on a busy computer (a load of about 60), starting and stopping took 59 s one after the other and 10 s side by side, once each. That is a trial, not a measurement.

**A line stands there only after its check.** A failure ends the program with 1 and prints two sentences on the error output: what is wrong, and what to do.

### Rules

1. **Before it makes anything** it looks at the system, Docker, the port and the free memory (at least 2 GiB, from `/proc/meminfo`).
2. **It is open to this computer only:** the visitors' address is on 127.0.0.1, the lines are on their networks' own addresses, and no container publishes a port.
3. **Containers are small and closed:** limits for memory, processor and processes, no new privileges, only the capabilities that Apache needs (`SETUID` and `SETGID`; the relay has none), and no folder of this computer inside. Files go in with `docker cp`, and the archive gives them the present time: with the time 0, as archives often have it, the app answers 503 (tried on 24 December).
4. **Every container and network has the label `yours-demo=<process ID>-<start time of the process>`.** That says which run made it and whether that run is over, without a file.
5. **It removes what it made** at every end: Ctrl-C, `SIGTERM`, a closed terminal, a failure. If a stop comes during a call to Docker, it waits for the call and then removes, because Docker finishes what it began. First nobody begins anything new, also no wish, then the open calls end, and then it removes. Only the build of the image is broken off. Ctrl-C must not reach the `docker` command itself, so that runs in a process group of its own.
6. **After `kill -9`, the next start removes** the things of runs that are over. It never touches a run that still goes on, or anything without the label.
7. **What can't be removed is named,** and the program ends with 1.
8. **The image stays** (`yours-demo/class-app:release-1`), so that the second start is quick. The first one downloads the base image of PHP.
9. It asks no AI and spends nothing.

### Step 2: make a wish

Somebody without virtax and without a key for an AI types a wish, sees it being made and tested, tries it, and says yes or no. The pages, the builder, the check runner and the trial are the real ones. **The AI is not there. Its answers were recorded.**

**The three wishes** are those of `crates/wishes/src/build/tests/recorded`: real answers from 24 December 2026, to the letter. They were given for release 1 without any wish in it.

| Who may make it | The wish, word for word |
|---|---|
| A pupil | Split long tasks into short steps and let me tick them off. |
| A teacher | Show me who has missed two deadlines in a row. |
| A parent | Show me one page with everything for this week. |

They are also the examples that the form shows to each of them. The start prints one more person: Iona Mără, `parent-1`, a parent of Ana, with the parent's wish.

**What stands in for the AI** (`demo::recorded`) looks at the words and at who asks, and gives the recorded answer. It changes one thing: where the recording has the family of the wish (`7c1e4b90d2a64f3c8e5b17a9f0c3d682`), it puts the family of this one, because the data service refuses every other. If the test refuses an answer and the builder asks again, there is none (`NoText`), so the wish ends as "not built" and doesn't wait for ever.

**Everything after the answer is real:** the check has to fail without the wish and pass with it, twice, against real PHP in a container. Nothing is slowed down to look like work. It is quicker than with an AI, and the page doesn't say otherwise.

#### Any other wish

**Nobody pretends to work on it.** The builder's own ways to say no don't fit here: each of them says something about the wish, or that we try again.

- **Before somebody types,** the form says it, where it otherwise says that the words go to an AI service: "There is no AI in this demo. It plays the answers that an AI gave on 24 December 2026 to three wishes, word for word, for somebody who uses the normal app." Then the three, each with who may make it, and: "Any other wish comes back to you, and nobody works on it." Each sentence that names a wish has a line of its own: in one block of text (tried in Chromium) nobody finds theirs.
- **When it is sent all the same,** the demo answers it before `control` sees it, with a page of its own (409): why, what they typed, the wish that this person can make, and a link back to `/`. It should look like our other pages on `manage`. Nothing is written down. Three reasons:

| Why | It says |
|---|---|
| Other words, or the wish of another role | This demo can't play this wish. Nobody works on it. |
| They use a version, so the recorded change doesn't fit | This demo plays a wish only for somebody who uses the normal app. |
| Six wishes were made in this run | This run has made six wishes, and that is all it has room for. Start the demo again. |

- What they typed is shown only if the form came from our own page on `manage`, and as text, never as markup. Whoever isn't signed in, and every form that isn't ours, goes on to `control`, which has its own answers.
- Spaces and line ends around the words don't count. Everything else does.
- **Six is a guess.** Each one takes containers, memory and time. The number comes from the ledger, so the same form sent twice counts once.

#### Containers for new versions

A new set of files gets its container when the first page is asked for, usually by the test of the wish. The same files share one. It is made like the others, with the same label and the same wall. **One wish can need several:** the builder also tests a change without each of its blocks, and each of those is a set of files of its own. The pupil's wish has four blocks, so it can need five containers (seen on 24 December: one run with the parent's and the pupil's wish asked for more than eight networks for new files). **So the program keeps at most eight containers for new files.** Before it makes a ninth, it removes the one that nobody has asked for a page for the longest time. Whoever needs that one again waits until it is made again. The first four always stay. (Eight is a guess.) If Docker fails then, the wish waits as `control` lets it wait, the program prints why, and nobody else notices.

#### What it needs from the pages of `manage` (#160)

Nothing in them is copied or changed after they are made. Two things have to hold:

1. **A new, optional text in `Ai`,** in place of "Your words go to an AI service on the internet, exactly as you type them. So no names, and nothing private." In the demo that isn't true. `None` leaves the page as it is.
2. The form for a wish stays a `POST` to `/wish` with the field `words`, the two answers stay at `/trial/yes` and `/trial/no`, and the way back at `/use`.

#### What the start prints for it

After the three windows:

```text
Then make a wish. No AI is asked: the answers were recorded on 24 December 2026.
  4  http://app.localhost:8080     choose Iona Mără     "My wishes", and type: Show me one page with everything for this week.
```

`demo/start --check` makes no wish: it would stay in the lists of an invented person. `demo/test` makes two, with the real PHP.

### Not in it yet

Updates, release 2 (it gets its school in another format), a real AI, virtax, macOS and Windows, a look at the free disk.

### Done when

- [ ] The tests of `apps/demo` pass, and `demo/test` passes with real containers. Both say so in the PR, with the version of Docker.
- [ ] Somebody has opened the three windows in a real browser, ticked a step as Ana, signed out and in again, and looked at the pictures.
- [ ] Step 2: the same person has made Iona's wish, tried it and kept it, and has sent another wish and got it back.

## The page "Try to break it"

**Job:** a stranger sees in ten seconds what was tried against Wishtree, what stopped it, and what nothing stops. One HTML file, made from
result files that are stored in the repository. **It runs nothing.** It is for the project's public page, so nothing on it may need a
server of ours. **Code:** `evidence/break-it/page`. **Tests:** `python3 evidence/break-it/test_page.py`.

```bash
evidence/break-it/page --out break-it.html \
    --golden  evidence/golden-3/results/golden-3-2026-12-24-054254.txt \
    --attacks evidence/attacks/results/live-2026-12-24-0625.json \
    --attacks evidence/attacks/results/offline-2026-12-24-0539.json \
    [--kills FILE]...
```

| Exit code | Meaning |
|---|---|
| 0 | The page is written, and every run was as expected |
| 1 | The page is written, and it says in a card what was not as expected. Nobody publishes such a page without reading it |
| 2 | Nothing is written and an older page stays as it is: a file can't be shown, a run did not end, or no `--attacks` file was given. The reason names the file |

**Three parts, in this order.** The files of one part come in the order of the command.

1. **A hostile version.** One group for each `--golden` and `--attacks` file, and in it one card for each attack.
2. **A dead controller.** One card for each kill in each `--kills` file. Without a file, the part says "No run is stored in the repository yet."
3. **A broken version.** One sentence: the planted faults are not measured yet (#53). It gets cards when there are results, and that is a new piece of work.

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
  page:** they come from a VM on a busy desktop. `apps/control/tests/copy-switch-live.sh` does not store such a file yet. Until its owner
  adds that, the page has no kill on it. The tests use a file put together by hand from the printed output of one run, and that file says so.
- **The counts at the top** are counted from the cards: attack scenes, stopped, still works, not shown by what, not as expected, kills.
- **If a file has X10,** the page says in one sentence that X10 works in a machine that several people share, and that this is why a version
  is shared only after a review.
- **It says "This page runs nothing"** and that every card is a recording. Its title is "Try to break it · Wishtree".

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
kill is `data-kill`; the parts are `data-part="attacks"`, `"kills"` and `"faults"`; each count is `data-count="scenes"`, `"stopped"`,
`"still-works"`, `"not-shown"`, `"not-as-expected"` or `"kills"` and begins with its number; the sentence about X10 is `data-note="shared"`.

**To look at before it is merged,** because no test sees it: the page in Chromium and Firefox at 1920, 1280 and 390 px, light and dark, with
a switch pressed by hand and with the keyboard. At 1920x1080 the first screen shows the heading, the counts and the first row of cards.

## Done when

- [ ] One command repeats each experiment, and the README lists them.
- [ ] Every number in the README and the video points to a file in `evidence/`.
- [ ] Every attack has both runs: defence on, defence off.
- [ ] The page "Try to break it" is made from the stored results, and `evidence/break-it/test_page.py` passes.
