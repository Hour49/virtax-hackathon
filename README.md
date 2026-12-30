![Wishtree: apps that become yours. A tree with one amber branch, one person's own version](docs/pictures/banner.svg)

# Say in one sentence what you miss in an app, and get your own version of it

**Everybody else's app stays as it is, and yours still gets the updates.**

[Website](https://wishtree.bogdantruta.com/) · [Results](docs/RESULTS.md) · [How it is built](docs/ARCHITECTURE.md) · [What doesn't work](#what-doesnt-work)

![Mira types a wish in the panel beside the app, reads We are on it, tries the change, presses Keep it, and opens the new page Missed two deadlines in a row](docs/pictures/wish.gif)

*Recorded on virtax on 28 December 2026 ([the run](evidence/golden-1/README.md#the-second-film-run-of-28-december)). A test program types and clicks. Waiting is left out, and the view moves closer.*

<!-- MISSING: [![...](STILL)](LINK) -->
*Missing: the video.*

For the hackathon of [virtax](https://github.com/boxd-sh/virtax), in Rust, with a small school app in PHP.

**In a browser:** [one wish and one update, step by step](https://wishtree.bogdantruta.com/) (a drawing, with pages from stored runs),
[end our server at any moment](https://wishtree.bogdantruta.com/end-it/) (virtax and the database are stand-ins), and
[try to get a mistake past our comparison](https://wishtree.bogdantruta.com/past-us/) (recorded pages; no virtax, no real database).

## What is hard here, and where to look

**What we do with virtax**

- Each person's version is a *fork*, a copy of a running machine, with [its own kernel, network and disk](crates/adapters/virtax/src/machines.rs). Idle ones [sleep and wake](crates/fleet/src/policy/mod.rs).
- An update is rehearsed on [forks of the running database](crates/updates/src/copy/mod.rs), taken with its memory.
- A page's signed pass names one person and one machine. virtax says [which machine is calling](apps/doorman/src/door.rs), so a stolen pass alone [gets nothing](evidence/golden-3/results/golden-3-2026-12-28-162636.txt).

**How hard it is**

- Git merged 4 of our 10 wishes without a conflict, and [3 of these 4](evidence/first-test-2/RESULT.md) still broke a page.
- So the same clicks run in [five worlds](crates/updates/src/compare/step.rs) (the old app twice and once with the wish, the new one without and with it), to tell noise, update and wish apart.
- Everybody switches at [one moment](crates/updates/src/switch/mod.rs), to a new version, the old one or the normal app, or nobody does.
- We killed our server during that switch in three runs, at moments that we chose: each answered save [was there once](evidence/kill-switch/README.md).

**How it is built**

- virtax, the database, the AI and the clock each sit behind a trait, and most real parts and their fakes pass [the same tests](crates/testkit/src/suite). [Another test](crates/layers/src/lib.rs) fails if a crate uses one that it may not.
- We planted 20 faults and 20 harmless changes. Of the faults [19 were noticed](evidence/faults/README.md), two only by a rule made afterwards, and 18 stopped. Of the harmless changes 7 were stopped too, by mistake.
- `evidence/check-readme` counts this page's numbers again from the raw files. [Guesses](evidence/faults/EXPECTED-3.md) were committed before the runs, and [failed runs](evidence/golden-2/README.md) are stored.

## What it does

1. **Ask.** Mira, a teacher, writes one sentence: "Show me who has missed two deadlines in a row."
2. **Build.** An AI writes a test first, and then the change. The change is tried in a virtual machine of its own, on invented data: the test has to fail without the wish and pass with it.
3. **Try and keep.** Mira tries it on a copy, and says yes or no. A yes changes Mira's app only.
4. **Get the updates.** When the app is updated, each wish is moved to the new app and tried on a copy of the running database. If one doesn't come along, its person keeps the old version if that passes our checks, or gets the normal app.

![One wish on the tree, and the machines below it](docs/pictures/wishtree.svg)

[Every step, and the same for an update](docs/RESULTS.md#what-it-does), [more on virtax](docs/RESULTS.md#what-virtax-does-here), and [why not containers](docs/RESULTS.md#why-there-are-walls)

## What ran

Test programs played the people in all of these.

| | Where | Result |
|---|---|---|
| **A wish,** from the sentence to the yes, with a real AI | virtax, the school app | [Passed in five of five runs](evidence/golden-1/README.md), with two different wishes |
| **An update** with a real AI | virtax | [Passed six times](evidence/golden-2/README.md), always with the same four wishes and release. Other runs did not pass, see below |
| **Our own server, killed** while everybody moves | virtax | [Three runs](evidence/kill-switch/README.md), at moments that we chose: each answered save is there once |
| **A hostile version** asks for another person's data in six ways | virtax | [It gets nothing](evidence/golden-3/README.md), in each of three runs |
| **31 attack scenes** | virtax, and without it | [26 stopped, and we show by what](https://wishtree.bogdantruta.com/break-it). [Two still work](evidence/attacks/README.md) |
| **Ten wishes** through our own builder | Containers | 9 of 10 came out, but [only 2 or 3 of the ten](evidence/ten-wishes/README.md) were right in every line |
| **Our first update test,** by scripts | Containers | [6 of 10 wishes survived](evidence/first-test-2/RESULT.md). Our target was 9 |

- **The update:** in the six passes three of the four wishes came along, and we knew before how each would end. Two runs between the passes, 7 before them and one after them did not pass. The newest run, counted apart, [passed too](docs/RESULTS.md#what-doesnt-work).
- **The attacks:** 15 on virtax, 15 without it, one not tried in these runs. 3 were stopped or not tried, and we can't show by what.

[The whole table, with the raw files and what each run can't show](docs/RESULTS.md#what-ran-and-what-didnt-pass)

## What doesn't work

- Only test programs have made wishes or updates on virtax, no person yet. We don't know how other wishes go.
- Two attacks still work: two hostile versions together can hold every database connection, and a pupil's unescaped form can take a teacher's next click.
- Nobody reads the AI's code. Its machine has no key, no internet and no database connection, but a version may do what its person may, so a bad one can save something in their name.
- A passed test shows that the app does what the AI understood, not what the person meant.
- 7 of 20 harmless changes were stopped by mistake when we tested our comparison, and a person is asked about 12 more.
- Updates still fail sometimes. In the last run that failed, one page was an error page, and why is not proven.
- Idle machines sleep and wake when their person comes back. That ran once, with the machines of four people (test programs), and it saved little memory.
- A power cut of the server can take back saves we had answered.
- virtax runs in a VM on a busy desktop PC, so we publish no speed.

[More on each](docs/RESULTS.md#what-doesnt-work), and [all known limits](docs/KNOWN.md)

## How to run it

**Make a wish yourself,** without virtax or an AI key, on Linux with Docker, Rust and gcc:

```bash
git clone https://github.com/Hour49/virtax-hackathon.git
cd virtax-hackathon
demo/start
```

It plays an AI's answers to [three wishes](docs/specs/09-evidence.md#step-2-make-a-wish) stored on 24 December and 28 December, and really tests them. It builds no other wish. Containers stand in for virtax, and our program's memory for the database, so this shows [nothing about isolation, memory or speed](docs/KNOWN.md). Only our scripts have used it, on one Linux PC.

[The tests, the attacks, and real virtax](docs/RESULTS.md#how-to-run-it)

[Count our numbers again, and two more checks](docs/RESULTS.md#check-us-in-five-minutes)

## What is new

- **We built** the server that makes and tests wishes, the door to the data, the updates, and two small apps. The first commit is from 23 December 2026. No code was copied in; we use public libraries.
- **Not ours:** virtax, Postgres, the AI (Claude) and Pixelfed. The agents' rules ([CLAUDE.md](CLAUDE.md)) and the first files in `docs/` were adapted from older ones.
- **The ideas aren't ours either,** and [we name them](docs/RESULTS.md#what-is-new). We put them together for many versions of one live app.

## Where things are

| Folder | What is in it |
|---|---|
| [`apps`](apps) | The programs: `control` is our server, `doorman` the door to the data |
| [`crates`](crates) | The rules behind them: wishes, updates, who may see what |
| [`guests`](guests) | The two apps that people change, and a hostile version |
| [`demo`](demo) | The demo above, and the film |
| [`evidence`](evidence) | Our runs with their raw output, also those that failed |
| [`docs`](docs) | [How it is built](docs/ARCHITECTURE.md), [results](docs/RESULTS.md), [limits](docs/KNOWN.md), [specs](docs/specs) |
| [`experiments/pixelfed`](experiments/pixelfed) | One wish and one update on a real app, by scripts and coding agents |

## Written by AI agents

Coding agents wrote most of the code, tests and texts. People set goals and took the large decisions.
Our rule: an agent other than the author reads each change, since 24 December one from the same AI provider. You can't check most of this on GitHub: many pull requests have no comment. We know of no person who has read all of it.

## Licences

Our code is under [Apache-2.0](LICENSE). The virtax server isn't open source:
[PolyForm Noncommercial](https://github.com/boxd-sh/virtax/blob/main/LICENSE).
Everything in `experiments/pixelfed`, our scripts too, is under [Pixelfed](https://github.com/pixelfed/pixelfed)'s
[AGPL-3.0-only](experiments/pixelfed/LICENSE). We have no connection to that project. All people and messages in the app are invented.
