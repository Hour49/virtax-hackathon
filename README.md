![Wishtree: apps that become yours. A tree with one amber branch, one person's own version](docs/pictures/banner.svg)

# Your own version of a live app, from one sentence. And it still gets the updates.

**In three runs we killed our server in the middle of an update. Each save that it had confirmed was still there, exactly once.**

**On virtax, an AI got ten wishes, one run each: [9 of 10 were built, tried and kept](evidence/ten-wishes/live/TABLE.md), by test programs.**

[Video](https://youtu.be/PFHHIlKzfb0) · [Website](https://wishtree.bogdantruta.com/) · [Results](docs/RESULTS.md) · [How it is built](docs/ARCHITECTURE.md) · [What doesn't work](#what-doesnt-work)

![Mira types a wish in the panel beside the app, reads We are on it, tries the change, presses Keep it, and opens the new page Missed two deadlines in a row](docs/pictures/wish.gif)

*Recorded on virtax on 28 December 2026 ([the run](evidence/golden-1/README.md#the-second-film-run-of-28-december)). A test program types and clicks. Waiting is left out, and the view moves closer.*

[![The three-minute film, AI voice](docs/pictures/film.jpg)](https://youtu.be/PFHHIlKzfb0)

*One frame of the film, which has an AI voice. The tree is a drawing, and the window shows Mira's app as it was recorded on virtax.*

One app has ten people, four of them with a version of their own that an AI wrote. While six of the ten (test programs) save, an update moves all ten at one moment, or nobody. Our script killed our server, `control`, in the middle of it:

```text
== kill -9 before the mark, with the database changed already
            THE SCRIPT STARTS control AGAIN
    ok  after going back: each of 132 answered saves is there once: wanted and got '0'
== kill -9 after the mark, before the saves are let in
            THE SCRIPT STARTS control AGAIN
    ok  after going forward: each of 204 answered saves is there once: wanted and got '0'
48 checks, 0 failed
```

*From [the raw output](evidence/kill-switch/results/kill-switch-2026-12-28-194438.txt) of the newest of [three runs](evidence/kill-switch/README.md), shortened, without the times. The mark is the entry in the database that says "the update has happened": killed before it, the server goes back, and after it, forward. Counted after each restart, when people had saved again: `'0'` answered saves were missing or doubled.*

**What a plain merge can do:** in containers, git merged 4 of our 10 wishes into a new release without a conflict, and [3 of these 4](evidence/first-test-2/RESULT.md) broke a page, all by one renamed field.

**The price:** the kill runs all had the same four wishes and release, our script chose the moments and helped the kills to hit. No AI wrote during them, so [only one of the four versions](evidence/kill-switch/README.md) came along and the other three people kept their old one. [Updates still fail sometimes](#what-doesnt-work).

For the hackathon of [virtax](https://github.com/boxd-sh/virtax), in Rust, with a small school app in PHP.

**In a browser,** with drawings, stored pages and stand-ins, not on virtax: [a wish and an update](https://wishtree.bogdantruta.com/), [end our server](https://wishtree.bogdantruta.com/end-it/), [get a mistake past us](https://wishtree.bogdantruta.com/past-us/).

## What is hard here, and where to look

- **Whose fault is a difference?** The same clicks run in [five worlds](crates/updates/src/compare/step.rs), on forks of [the running database](crates/updates/src/copy/mod.rs): the old app twice and once with the wish, the new app without and with it. So we can tell noise, update and wish apart, but [not always](#what-doesnt-work).
- **One moment.** Everybody gets a new version, the old one or the normal app at once, or nobody does. Our server can die midway, so [only the live database](crates/updates/src/switch/mod.rs) says whether it happened.
- **Nobody reads a version's code.** An AI wrote it, so each version is a fork with [its own kernel, network and disk](crates/adapters/virtax/src/machines.rs), without internet, key or database connection. A page's signed pass names one person and one machine, and virtax says which machine is calling: a stolen pass, used from another machine, [gets nothing](evidence/golden-3/results/golden-3-2026-12-28-162636.txt).

## What we learned about virtax, and built around

A *snapshot* holds a running machine with its memory, and a *fork* is a new machine that goes on from it. We use 0.1.19.

- **virtax answers before a snapshot's memory is taken:** in one test, saves sent up to 127 ms after the answer [were in the copies](spikes/live/README.md). So [saves wait](crates/updates/src/copy/mod.rs) until the snapshot is ready.
- **A new fork can get a removed one's address** ([measured](spikes/live/README.md)). So our doorman [asks virtax twice](apps/doorman/src/door.rs) who is calling, before and after a request is read, and refuses if the answers differ.
- **A snapshot's disk can be older than its memory** ([their issue](https://github.com/boxd-sh/virtax/issues/1987), repaired in 0.1.20). So, as the issue advises, the live database's machine [stands still](crates/updates/src/switch/steps.rs) for the snapshot that a switch can go back to, though we haven't shown that this was needed.
- **A flush inside a machine waits for no disk** ([their docs](https://docs.virtax.dev/internals/storage)). So a power cut of the server can take back answered saves, and we have neither measured nor solved that.

[More on virtax](docs/RESULTS.md#what-virtax-does-here), and [why not containers](docs/RESULTS.md#why-there-are-walls)

## What it does

1. **Ask.** Mira, a teacher, writes one sentence: "Show me who has missed two deadlines in a row."
2. **Build.** An AI writes a test first, and then the change. It is tried in a virtual machine of its own, on invented data: the test has to fail without the wish and pass with it.
3. **Try and keep.** Mira tries it on a copy, and says yes or no. A yes changes Mira's app only.
4. **Get the updates.** Each wish is moved to the new app and tested there. If it doesn't come along, its person keeps the old version if that passes our checks, or gets the normal app.

![One wish on the tree, and the machines below it](docs/pictures/wishtree.svg)

[Every step, and the same for an update](docs/RESULTS.md#what-it-does)

## What ran

Test programs played the people in all of these.

| | Where | Result |
|---|---|---|
| **A wish,** from the sentence to the yes, with a real AI | virtax, the school app | [Passed in five of five runs](evidence/golden-1/README.md), with two different wishes |
| **An update** with a real AI | virtax | [Passed six times](evidence/golden-2/README.md), always with the same four wishes and release. Other runs did not pass, see below |
| **A hostile version** asks for another person's data in six ways | virtax | [It gets nothing](evidence/golden-3/README.md), in each of three runs |
| **31 attack scenes** | virtax, and without it | [26 stopped, and we show by what](https://wishtree.bogdantruta.com/break-it). [Two still work](evidence/attacks/README.md) |
| **Ten wishes on virtax,** one run each, with a real AI | virtax, the school app | [9 of 10 were built, tried and kept](evidence/ten-wishes/live/TABLE.md). Wish 6 was not built: it changes only the looks, and our product refuses that. [What AI judges found in them, and an earlier round in containers](docs/RESULTS.md#what-ran-and-what-didnt-pass) |

- **The update:** in the six passes three of the four wishes came along, and we knew before how each would end. Other update runs [did not pass](evidence/golden-2/README.md). The newest run, counted apart, [passed too](docs/RESULTS.md#what-doesnt-work).
- **The attacks:** 15 on virtax, 15 without it, one not tried in these runs. 3 were stopped or not tried, and we can't show by what.
- **Planted faults:** of 20 in versions of the school app, in containers, [19 were noticed](evidence/faults/README.md), two only by a rule made afterwards, and 18 stopped.

[The whole table, with the raw files and what each run can't show](docs/RESULTS.md#what-ran-and-what-didnt-pass)

## What doesn't work

- Only test programs have made wishes or updates on virtax, no person yet. We don't know how other wishes go.
- Two attacks still work: two hostile versions together can hold every database connection, and a pupil's unescaped form can take a teacher's next click.
- A version may do what its person may, so a bad one can save something in their name.
- A passed test shows that the app does what the AI understood, not what the person meant.
- A wish that was kept isn't always right in every detail: [what AI judges found](docs/RESULTS.md#what-ran-and-what-didnt-pass).
- Our comparison still stops some harmless changes ([how many](docs/RESULTS.md#what-ran-and-what-didnt-pass)).
- Updates still fail sometimes. In the last run that failed, one page was an error page, and why is not proven.
- Idle machines sleep and wake when their person comes back. That ran once, with the machines of four people (test programs), and it saved little memory.
- A power cut of the server can take back saves we had answered.
- virtax runs in a VM on a busy desktop PC, so we publish no speed.

[More on each](docs/RESULTS.md#what-doesnt-work), and [all known limits](docs/KNOWN.md)

## How we build

Coding agents wrote most of the code, tests and texts. People set the goals and took the large decisions.

- **Size:** on the evening of 24 December, two thirds of our Rust lines were tests and fakes ([counted in the history](docs/RESULTS.md#what-is-new)).
- **Our rule: no change goes in alone.** An agent that didn't write it reads it, since 24 December one from the same AI provider. You can't check this on GitHub: our pull requests and issues are not public.
- **`main` moves only after our check of exactly that commit,** on our own computer: fmt, clippy, the Rust tests, [a whole wish](apps/control/tests/whole-wish.sh) and [a whole update](apps/control/tests/whole-update.sh) with stand-ins, [the other tests](scripts-test/run) and a search for keys.
- **A bug fix starts with a test that fails without it** ([our rules](CLAUDE.md)). [Guesses](evidence/faults/EXPECTED-3.md) are committed before a run, and the raw output is stored, [failed runs](evidence/golden-2/README.md) too: `evidence/check-readme` counts this page's numbers from it.
- [A test](crates/layers/src/lib.rs) fails if a crate uses one that it may not, and most real parts and their fakes pass [the same tests](crates/testkit/src/suite).

We know of no person who has read all of the code.

## How to run it

**Make a wish yourself,** without virtax or an AI key, on Linux with Docker, Rust and gcc:

```bash
git clone https://github.com/Hour49/virtax-hackathon.git
cd virtax-hackathon
demo/start
```

It plays an AI's answers to [three wishes](docs/specs/09-evidence.md#step-2-make-a-wish) stored on 24 December and 28 December, and really tests them. It builds no other wish. Containers stand in for virtax, and our program's memory for the database, so this shows [nothing about isolation, memory or speed](docs/KNOWN.md). Only our scripts have used it, on one Linux PC.

Folders: [`apps`](apps) has the programs, [`crates`](crates) the rules behind them, [`guests`](guests) the apps that people change, [`experiments/pixelfed`](experiments/pixelfed) a real app. More: [the tests, the attacks, and real virtax](docs/RESULTS.md#how-to-run-it), and [count our numbers again](docs/RESULTS.md#check-us-in-five-minutes)

## What is new

- **We built** the server that makes and tests wishes, the door to the data, the updates, and two small apps. The first commit is from 23 December 2026. No code was copied in; we use public libraries.
- **Not ours:** virtax, Postgres, the AI (Claude), Pixelfed, and [the ideas](docs/RESULTS.md#what-is-new) that we put together for many versions of one live app. The agents' rules ([CLAUDE.md](CLAUDE.md)) and the first files in `docs/` were adapted from older ones.

## Licences

Our code is under [Apache-2.0](LICENSE). The virtax server isn't open source:
[PolyForm Noncommercial](https://github.com/boxd-sh/virtax/blob/main/LICENSE).
Everything in `experiments/pixelfed`, our scripts too, is under [Pixelfed](https://github.com/pixelfed/pixelfed)'s
[AGPL-3.0-only](experiments/pixelfed/LICENSE). We have no connection to that project. All people and messages in the app are invented.
