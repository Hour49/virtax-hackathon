# Wishtree: apps that become yours

**Say in one sentence what you miss in an app, and get your own version of it. Everybody else's app stays as it is, and yours still gets the updates.**

[What it does](#what-it-does), [How to run it](#how-to-run-it), [What is new](#what-is-new), [What ran](#what-ran-and-what-didnt-pass), [What doesn't work](#what-doesnt-work)

An entry for the hackathon of [virtax](https://github.com/boxd-sh/virtax), in Rust, with a small school app in PHP. virtax runs whole virtual machines, and [can copy one while it runs](#what-virtax-does-here).

<!-- MISSING: [![...](STILL)](LINK) -->
*Missing: the video.*

**In a browser:** [four people before and after an update](https://wishtree.bogdantruta.com/) (stored pictures),
[end our server at any moment](https://wishtree.bogdantruta.com/end-it/) (virtax and the database are stand-ins), and
[try to get a mistake past our comparison](https://wishtree.bogdantruta.com/past-us/) (recorded pages; no virtax, no real database).

## What it does

Mira, a teacher, asks: "Show me who has missed two deadlines in a row." An AI writes the change, and nobody reads its code. So there are [walls](#why-there-are-walls) around it.
[Other wishes](#what-ran-and-what-didnt-pass) have gone this whole way on virtax. Mira's hasn't: for our update runs it was built before, outside of our server.

### A wish

1. **Ask.** Mira writes one sentence.
2. **The test first.** An AI turns it into [a test](crates/wishes/src/build/frozen.rs): what to click, and what has to appear. It has to fail on the app without the wish, or it proves nothing. Some wishes get a no here, with the reason.
3. **Build.** A second question to the AI [writes the change](crates/wishes/src/build/code.rs), tried in a virtual machine of its own on invented data. It isn't told what the test expects, or it could just print that. Three tries at most.
4. **Try.** Mira gets a copy with real data. It can save only the wish's own small notes and ticks, so a no leaves nothing behind.
5. **Keep.** Mira's yes changes Mira's app only.

### An update

1. **Copy.** virtax takes [a snapshot](crates/updates/src/copy/mod.rs) of the running database with its memory. A *fork* is a new machine that goes on from there. Saves wait for that moment. The new app is tried without any wish first, and if that fails, everything stops.
2. **Move.** Each wish is put on the new app: merged, or [written again by the AI](crates/updates/src/rebuild/mod.rs), three tries at most.
3. **Compare.** The same clicks run in the old and the new app, with and without the wish. So we look for what the wish broke, apart from what the update changed.
4. **Decide.** If pages look different, the owner of the app sees up to four pairs of them and says yes or no. Each person gets the new version, or keeps the old one if it [passes our checks on a copy](crates/updates/src/old_version/mod.rs) with the new data, or gets the normal app.
5. **Switch.** Everybody moves at one moment, or nobody does, even if our server dies midway: [only the live database](crates/updates/src/switch/mod.rs) says whether it happened.

In the last run on virtax that passed, with test programs as the people and four wishes that had met this release before,
[4 of 4 came along](evidence/golden-2/results/golden-2-2026-12-28-150806.txt), and each of 31 confirmed saves was there once. One such run proves little:
in the six passes before, three of four did, and in our first test, with scripts and before our product existed, [6 of 10 wishes](evidence/first-test-2/RESULT.md) survived an update.

### Why there are walls

**An AI writes each version's code and nobody reads it, so every version counts as hostile.** A good wish can get bad code too, because an AI makes mistakes. So we lock the code in:

- **A locked room.** Each version has a virtual machine of its own: no key, no internet, no database connection, no way to another version.
- **One door.** Data comes only through our server. The doorman in front of it asks virtax which machine is calling, and a signed pass says for which person. [Every request is checked](crates/access/src/service.rs) against both.
- **A closed frame** in our page, from which it can't press our buttons.
- **The test, and Mira,** who tries it before saying yes.

[Two attacks still work](#what-ran-and-what-didnt-pass).

![How the doorman and our server check each request](docs/pictures/request.svg)

*A drawing of what [these runs](evidence/golden-3/README.md) test.*

**What the locked room costs.** Each version has its own kernel, the core of an operating system, and still starts warm, as a copy of a running app. The first copy costs about as much memory
as a whole machine, [each further one 22 MiB and not 175](spikes/live/README.md), measured with a stand-in app, in three runs with virtax 0.1.19 in a VM on a desktop PC. A container needs less (14 MiB), but shares the server's kernel.

### In one picture

![A tree, and the machines below it](docs/pictures/wishtree.svg)

*A drawing. Below the ground is what runs.*

## What was hard

**A merge without a conflict can still break the app.** In containers, git alone merged [4 of our 10 wishes](evidence/first-test-2/RESULT.md) into a new release without a conflict,
and in 3 of these 4 a page was unavailable (502): one release, written by us, and [one renamed field](evidence/site/no-conflict/said.txt) broke all three.
That is one case, no rate. In Git, Perl5 and Voldemort, [133 of 1,428 such merges](https://homes.cs.washington.edu/~mernst/pubs/vc-conflicts-tse2013.pdf) did not build or failed a test.

**After an update every page may differ.** The same clicks run in [five worlds](crates/updates/src/compare/step.rs): the old app twice and once with the wish, the new app without and with it. What differs between the first two
is noise. The update's own changes should not be blamed on the wish, but a new page is: two of the seven mistakes in the table below.

![An update, from the snapshot to the switch](docs/pictures/update.svg)

*A drawing of [an update on virtax, 25 December](evidence/golden-2/results/golden-2-2026-12-25-072530.txt). The kills at the mark are from [other runs](evidence/kill-switch/README.md).*

## What is new

**The first commit is from 23 December 2026, and on the evening of 24 December there were about 191,000 lines of Rust,** about 126,000 of them tests and fakes. No code was brought in.

- **We built** the server that makes and tests wishes, the door to the data, the updates, and two small apps.
- **Not ours:** virtax, Postgres, the AI (Claude) and Pixelfed. The agents' rules ([CLAUDE.md](CLAUDE.md)) and the first files in `docs/` were adapted from rules older than the event.
- **The ideas aren't ours either:** testing [four sides of a merge](https://arxiv.org/abs/2310.02395), [the old version run twice](https://github.com/twitter-archive/diffy),
  [database branches](https://mwhittaker.github.io/publications/diff_testing.pdf) to compare saves, updates tried on [a fork of the process](https://www.cs.umd.edu/~mwh/papers/mvedsua.pdf),
  [an AI that rewrites patches](https://github.com/with-fh/forkhub). We put them together for many versions of one live app.

## What ran, and what didn't pass

| | Where it ran | Result |
|---|---|---|
| **From a sentence to an app of your own,** with a real AI, and test programs as the people | virtax, the school app | **Passed in four of four runs with two sentences, last with [65 of 65 checks](evidence/golden-1/results/golden-1-2026-12-25-065015.txt)** ([pictures](evidence/golden-1/README.md)). Two people asked for the same page each time: one kept it, one said no |
| **An update from beginning to end,** with a real AI | virtax | **Passed six times, always with the same four wishes and release, last with [48 of 48 checks](evidence/golden-2/results/golden-2-2026-12-25-072530.txt): 3 of 4 wishes came along, and each of 32 confirmed saves was there once.** Two of the wishes needed the owner's yes, which a test program gave. The owner sees at most four pairs of pages, and for Mira's wish six more that differ were only named. Two runs between the passes, 7 before them and one after them [did not pass](evidence/golden-2/README.md). The newest run, counted apart, [passed too](#what-doesnt-work). Not counted: two runs with planted mistakes. Before the last of these passes, the wishes' tests ran on the copy of the live system, not on invented data |
| **The same update with two mistakes that we planted** in the AI's answers | virtax | **Two of two were stopped before anybody had them, by the comparison alone: [51 of 51 checks](evidence/golden-2/results/golden-2-2026-12-24-173307.txt), in one run.** One earlier run found both too, but did not get to its end |
| **Our own server, killed twice in its switch,** with test programs as the people and no AI | virtax | **It went back, then forward, in two runs: [34 of 34](evidence/kill-switch/results/kill-switch-2026-12-25-043751.txt) and [35 of 35 checks](evidence/kill-switch/results/kill-switch-2026-12-25-051828.txt), with each answered save there once (98 and 75).** Both at the same two chosen steps, in an earlier form of the switch: our script held the database there and started the server again |
| **A hostile version** asks for another person's data in six ways | virtax | **It gets nothing: [51 of 51 checks](evidence/golden-3/README.md) in each of three runs, on 24 and 28 December.** One of the six never worked, not even without our defences, so we can't say what stops it |
| **31 attack scenes,** with their defence and, where possible, without | 15 on virtax, 16 without it | **[26 stopped, and we show by what](https://wishtree.bogdantruta.com/break-it).** 3 were stopped or not tried, and we can't show by what. [Two still work](evidence/attacks/README.md): two hostile versions together can hold every database connection, and a pupil's unescaped form can take a teacher's next click |
| **Ten wishes** through our own builder | Containers, with fakes for virtax and the database | **9 of 10 came out, but only 2 or 3 of the ten wishes were right in every line.** Two judges, both AI agents, found [30](evidence/ten-wishes/second-judge/README.md) and [33](evidence/ten-wishes/README.md) of 40 lines right |
| **The same ten sentences,** built by agents before our builder existed, moved to a new release by scripts | Containers | **[6 of 10 survived](evidence/first-test-2/RESULT.md).** Our target was 9. What was right before was right after, but not all was right (19 of 27 lines). One renamed label stopped the other four |
| **Faults that we planted** | Containers | **[19 of 20 faults noticed](evidence/faults/README.md), two of them by a rule (before it: 17 of 20), but 7 of 20 harmless changes were stopped by mistake, and a person is asked about 12 more** (25 December). The price: only 18 of 20 faulty versions are stopped, and a forgotten piece of a list is only asked about. We made that rule, and the repairs for harmless changes, after seeing the mistakes. 40 of 60 planned ran |
| **A real app, Pixelfed:** one wish and one real update | A fork on virtax | **[The wish survived, twice](experiments/pixelfed/vm/README.md).** Scripts and coding agents did it, not our product |

**We knew before how each of the four wishes in our update runs would end.** Mira's, Iona's and Cai's wishes had met this release [in an earlier test](evidence/first-test-2/RESULT.md),
and Élia's [was chosen](evidence/fourth-wish/README.md) to come along by itself. Cai's first try had an unavailable page, the other two failed [by our own fault](evidence/golden-2/README.md):
our test typed into "Deadline", a field that the release had renamed. With the new name Cai's wish came along twice, once in a run that failed.

**Only these three wishes have gone the whole way on virtax:** one page "with everything for this week", one "with what my child still has to hand in" and,
in [our second app](evidence/team-app-wishes/README.md#on-virtax), to tick the tasks that I wait for. That app came as [a package](docs/specs/10-app-packages.md), and its first run of two failed, by a mistake of ours. [Its update](evidence/team-app-update/README.md) ran in containers only, after five runs that didn't pass.
The update's four wishes were built like Mira's, and the ten wishes by a test program with stand-ins. Once, the wish about the child [met an update](evidence/golden-1/results/wish-update-2026-12-25-005217.txt) in the same installation: its code broke, and the AI rebuilt it. We chose the sentence and knew the release, and test programs were the people and the owner.

## How to run it

**Make a wish yourself,** without virtax or an AI key, on Linux with Docker, Rust and gcc:

```bash
git clone https://github.com/Hour49/virtax-hackathon.git
cd virtax-hackathon
demo/start
```

It plays an AI's answers to [three wishes](docs/specs/09-evidence.md#step-2-make-a-wish) on 24 December and 28 December, and really tests them. Any other wish comes back. Containers stand in for virtax, and our program's memory for the database, so this shows [nothing about isolation, memory or speed](docs/KNOWN.md). Only our scripts have used it, on one Linux PC.

**Our server on fakes, and the tests,** with Rust (rustup) and gcc:

```bash
cargo run -p control --features offline -- apps/control/profiles/offline.json
cargo test # needs Python 3
```

The first runs our real update code on fakes, with a tiny app. On `http://app.localhost:8080`, sign in as Mira Lumen,
open "My wishes", then "Updates", type `offline-2` and press "Begin". Both commands (no clicks), the attacks and the first two checks below ran
on 28 December in an empty `ubuntu:24.04` with git, curl and what is named ([output](evidence/empty-container/README.md)). On 4 processors of a `Ryzen 7 9800X3D`, after the downloads, the first build of all tests took 3 minutes and 14 GiB of disk.

**The attacks,** which also need Docker, Python 3, jq, Node and the browsers of `evidence/browser`:

```bash
evidence/attacks/run.sh
```

With Tailscale, its Docker networks can stop name lookups for a moment.

**On real virtax:** [in a VM](infra/README.md) (KVM, about 11 GiB of free memory).
[`evidence/golden-1/live.sh`](evidence/golden-1/README.md#how-it-is-run) builds a wish (with `claude -p`, on your own plan), [`apps/control/tests/golden-2-live.sh`](evidence/golden-2/README.md) runs the update
(`AI=claude` lets the AI build wishes again), and [`apps/control/tests/golden_3/live.sh`](evidence/golden-3/README.md) the hostile version. All need Docker, Rust, gcc and jq.

## Check us in five minutes

1. **Recount it.** `evidence/check-readme` needs only Python `3.10+`, git and the whole history (no `--depth`). It counts
   each result in digits in the raw files. Only the lines of Rust may be five percent off.
2. **Plant a fault.** `evidence/faults/run.sh F01 H03` puts [one fault and one harmless change](evidence/plans/faults.md) in front of our tests (Linux, with Rust, gcc, Docker, uv and jq).
   `python3 evidence/faults/show.py` with its file shows which test noticed what. [`lines.json`](evidence/faults/lines.json) has all forty.
3. **Take one save out.** In the last run that passed, pages had to show one of the 31 saves 1,493 times, 276 of them across the switch, and always did.
   This hides one:

   ```bash
   run=evidence/golden-2/results/golden-2-2026-12-28-150806
   python3 evidence/history/check.py $run-saves.txt <(sed '$s/"save-teacher-1-1",//' $run-looks.txt)
   ```

   It prints `WRONG missing parent-1 save-teacher-1-1`. With `$run-looks.txt` alone, nothing is wrong.

Of what ran on virtax you have only the raw files.

**Our guesses,** each committed before its run:

- [19 of 20 planted faults will be noticed](evidence/faults/EXPECTED-3.md) (five had run before): **wrong, it was 17.**
- [A rule about names stops the two others and changes no other answer](evidence/faults/EXPECTED-6.md): **right,** but made for them.
- [A better page for the owner has to meet three conditions](evidence/faults/EXPECTED-PAIRS.md): **it met one,** so [we dropped it](evidence/faults/README.md).

## What virtax does here

A *point* is a snapshot. In 0.1.19, which we use, a point's disk can be older than its memory ([a known fault](https://github.com/boxd-sh/virtax/issues/1987), repaired in 0.1.20). A switch that goes back uses a point of the live database, so that machine stands still while it is taken. Three updates on virtax had this pause. The way back has run there, but without it, and never with a hard stop of that machine afterwards, which would show lost writes.

- **To test an update on real data:** [a point of the running database, and forks of it](crates/updates/src/copy/mod.rs). virtax answers before the memory is taken: in one test, saves sent up to 127 ms after the answer [were in the copies](spikes/live/README.md). So we hold saves until it is ready.
- **To know who is asking:** [our doorman](apps/doorman/src/door.rs) asks virtax `WhoIs` for the calling machine, before and after it reads a request, and refuses if the answers differ: a new fork [can get a removed one's address](spikes/live/README.md).
- **A version that starts warm:** [a fork from a point](crates/fleet/src/machines/lifecycle.rs) that has never served anybody.
- **Versions that reach nobody:** [a network and a disk for each fork](crates/adapters/virtax/src/machines.rs), `Egress::Nothing`, and virtax's tunnel as the only way in.
- **Idle people who cost little:** [hibernate and wake](crates/fleet/src/policy/mod.rs). [A calculation](evidence/smart-forks/README.md) with invented clicks says when a fork sleeps. [In one run](evidence/everybody-home/README.md) the machines of four people (test programs) did, and each came back to their wish and the last save. It saved little memory (365 MiB held awake, 322 asleep, 402 when all were back) and took storage: 3,264 MiB, then 4,032 until the end.

## How it is built

[The parts](docs/ARCHITECTURE.md#the-idea-in-one-picture), [specs](docs/specs), [plan](SPEC.md). virtax, the database, the AI and the clock each sit behind a trait, real and fake.
For most traits [the same tests](crates/testkit/src/suite) run against both, for [eight](docs/ARCHITECTURE.md#ports) not yet.

## What doesn't work

- Only test programs have made wishes or updates on virtax, no person yet. We don't know how other wishes go.
- The update failed [twice between the six passes](evidence/golden-2/README.md): first by our own mistake, now repaired, then because 1 of 685 pages was an error page: our ledger waited for a busy disk. The next four normal runs with the repair, and the ledger on another disk, have passed, which does not prove that the cause is gone. The run after them failed too: all four wishes came along, but 1 of 755 pages was an error page, and why is not proven. After release 2 had named its new label, the update passed on 28 December: [all 48 checks](evidence/golden-2/results/golden-2-2026-12-28-150806.txt) were ok, all 4 wishes came along, and each of 31 confirmed saves was there once.
- A passed test shows that the app does what the AI understood, not what the person meant.
- A wish that changes only the looks is refused: no test could check it.
- Up to five others with the same role can use a change that one person kept, each in a machine of their own, once an owner has read its code. That has run offline only. A machine for several people isn't open: in it a hostile version could show one person's page to the next.
- A power cut of the server can take back saves we had answered: on virtax [a flush inside a machine waits for no disk](https://docs.virtax.dev/internals/storage). We haven't measured how many.
- virtax runs in a VM on a busy desktop PC, so we publish no speed.
- `claude -p` is for the owner's own wishes. A public demo needs a key.

More: [docs/KNOWN.md](docs/KNOWN.md).

## Written by AI agents

Coding agents wrote most of the code, tests and texts. People set goals and took the large decisions.
Our rule: an agent other than the author reads each change, since 24 December one from the same AI provider. You can't check most of this on GitHub: many pull requests have no comment. We know of no person who has read all of it.

## Licences

Our code is under [Apache-2.0](LICENSE). The virtax server isn't open source:
[PolyForm Noncommercial](https://github.com/boxd-sh/virtax/blob/main/LICENSE).
Everything in `experiments/pixelfed`, our scripts too, is under [Pixelfed](https://github.com/pixelfed/pixelfed)'s
[AGPL-3.0-only](experiments/pixelfed/LICENSE). We have no connection to that project. All people and messages in the app are invented.
