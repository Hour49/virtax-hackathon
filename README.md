# Wishtree: apps that become yours

An entry for the holiday hackathon of [virtax](https://github.com/boxd-sh/virtax), in Rust, with a small school app in PHP.

![Wishtree: a tree above the ground line, and below it the machines that run each person's version](docs/pictures/wishtree.svg)

*A drawing. Above the line is what a person sees: the app, with a wish on each coloured branch. Below it is what runs for them: our server,
a virtual machine for each version, the doorman and the database. The people and their wishes are those of our update runs on virtax, where test programs played them.*

Ask for a change in plain words, and an AI writes your own version of the app. When the app is updated, virtax takes a snapshot of the running database machine,
with its memory. Each version's pages and saves are compared on forks of it, and nobody lands on one that failed. In the last run on virtax that passed, with test programs as the people and four wishes that had met this release before,
[3 of 4 came along](evidence/golden-2/results/golden-2-2026-12-25-072530.txt), and each of 32 confirmed saves was there once. That every version comes along is our goal
and not yet what we measured: in our first test, with scripts and before our product existed, [6 of 10 wishes](evidence/first-test-2/RESULT.md) survived an update.

[![A frame of the film: four windows of the school app above the ground line, and below it the machines that run them](docs/pictures/film.jpg)](https://wishtree.bogdantruta.com/film)

*[The film](https://wishtree.bogdantruta.com/film). Each shot says whether it is recorded, a replay of a stored run or a drawing. The voice is an AI voice.*

**See it in a browser:** [four people before and after the update](https://wishtree.bogdantruta.com/) (stored pictures),
[end our server at any moment](https://wishtree.bogdantruta.com/end-it/) (virtax and the database are stand-ins), and
[try to get a mistake past our comparison](https://wishtree.bogdantruta.com/past-us/) (recorded pages; no virtax, no real database).

**Make a wish yourself,** without virtax or an AI key, on Linux with Docker, Rust and a C compiler:

```bash
demo/start
```

It says what to open, and plays what an AI answered to [three wishes](docs/specs/09-evidence.md#step-2-make-a-wish) on 24 December. The test after that is real: the check has to fail without the wish and pass with it.
Any other wish comes back at once, with the reason. Containers stand in for virtax, and our program's memory for the database, so this shows the product and [nothing about isolation, memory or speed](docs/KNOWN.md). Our scripts have used it on one Linux PC, no person yet.

Mira, a teacher, asks: "Show me who has missed two deadlines in a row." An AI writes the change and a check for what it understood,
Mira tries it in a virtual machine of her own, and her yes changes her app only. After a release, every version is built again,
and its check runs on invented data.

**Each person's AI-written version runs behind a kernel of its own and still starts warm,** as a copy of a running machine. The first copy of a version costs about as much memory
as a whole machine, [each further one 22 MiB and not 175](spikes/live/README.md), measured with a stand-in app, in three runs with virtax 0.1.19 in a VM on a desktop PC. A container needs less (14 MiB), but shares the server's kernel.

![A tree with four branches, explained below](evidence/golden-2/tree/tree.svg)

*A real update, drawn by our page from [what the server had stored](evidence/golden-2/tree/README.md). The app is the trunk, each wish a branch, each
half circle a release. Mira's wish (1) and Iona's (3) were written again by the AI, Élia's (4) came along by itself, and Cai (2) keeps the old version.
A red cross is a failed try, the number in a box the try that passed, a blue leaf a machine that people can use.*

**We knew these four results before.** Mira's, Iona's and Cai's wishes had met this release [in an earlier test](evidence/first-test-2/RESULT.md),
and Élia's [was chosen](evidence/fourth-wish/README.md) to come along by itself. Cai's first try had an unavailable page, and the other two failed [by our own fault](evidence/golden-2/README.md):
our check typed into "Deadline", a field that the release had renamed. With the new name his wish came along once, in a run that failed.

## What ran, and what didn't pass

| | Where it ran | Result |
|---|---|---|
| **From a sentence to an app of your own,** with a real AI, and test programs as the people | virtax, the school app | **Passed in four of four runs with two sentences, last with [65 of 65 checks](evidence/golden-1/results/golden-1-2026-12-25-065015.txt)** ([with pictures](evidence/golden-1/README.md)). Two people asked for the same page each time: one kept it, one said no and stayed on the main app |
| **An update from beginning to end,** with a real AI | virtax | **Passed six times, always with the same four wishes and release, last with [48 of 48 checks](evidence/golden-2/results/golden-2-2026-12-25-072530.txt): 3 of 4 wishes came along, and each of 32 confirmed saves was there once.** Two of the wishes needed the owner's yes, which a test program gave. The owner sees at most four pairs of pages, and for Mira's wish six more that differ were only named. Two runs between the passes, 7 before them and one after them [did not pass](evidence/golden-2/README.md). Not counted: two runs with planted mistakes. Before the last run that passed, the wishes' checks ran on the copy of the live system, not on invented data |
| **The same update with two mistakes that we planted** in the AI's answers | virtax | **Two of two were stopped before anybody had them, by the comparison alone: [51 of 51 checks](evidence/golden-2/results/golden-2-2026-12-24-173307.txt), in one run.** One earlier run found both too, but did not get to its end |
| **Our own server, killed twice in its switch,** with test programs as the people and no AI | virtax | **It went back, then forward, in two runs: [34 of 34](evidence/kill-switch/results/kill-switch-2026-12-25-043751.txt) and [35 of 35 checks](evidence/kill-switch/results/kill-switch-2026-12-25-051828.txt), with each answered save there once (98 and 75).** Both at the same two chosen steps, in an earlier form of the switch: our script held the database there and started the server again |
| **A hostile version** asks for another person's data in six ways | virtax | **It gets nothing: [51 of 51 checks](evidence/golden-3/README.md) in each of two runs.** One of the six never worked, not even without our defences, so we can't say what stops it |
| **31 attack scenes,** each with its defence and, where possible, without it | 15 on virtax, 16 without it | **[26 stopped, and we show by what](https://wishtree.bogdantruta.com/break-it).** 3 were stopped or not tried, and we can't show by what. [Two still work](evidence/attacks/README.md): two hostile versions together can hold every database connection, and a pupil's unescaped form can take a teacher's next click |
| **Ten wishes** through our own builder | Containers, with fakes for virtax and the database | **9 of 10 came out, but only 2 or 3 of the ten wishes were right in every line.** Two judges, both AI agents, found [30](evidence/ten-wishes/second-judge/README.md) and [33](evidence/ten-wishes/README.md) of 40 lines right |
| **The same ten sentences,** built by agents before our builder existed, then moved to a new release by scripts | Containers | **[6 of 10 survived](evidence/first-test-2/RESULT.md).** Our target was 9. What was right before was right after, but not all of it was right (19 of 27 lines). One renamed label stopped the other four |
| **Faults that we planted** | Containers | **[19 of 20 faults noticed](evidence/faults/README.md), two of them by a rule (before it: 17 of 20), but 7 of 20 harmless changes were stopped by mistake, and a person is asked about 12 more** (25 December; the film has 24 December: 11 and 8). The price: only 18 of 20 faulty versions are stopped, and a forgotten piece of a list is only asked about. We made that rule, and the repairs for harmless changes, after seeing the mistakes. 40 of 60 planned ran |
| **A real app, Pixelfed:** one wish and one real update | A fork on virtax | **[The wish survived, twice](experiments/pixelfed/vm/README.md).** Scripts and coding agents did it, not our product |

**Only these three wishes have gone the whole way on virtax:** "Show me one page with everything for this week.", "Show me one page with what my child still has to hand in." and,
in [our second app](evidence/team-app-wishes/README.md#on-virtax), to tick the tasks that I wait for and see them on a page. That app had two runs. The first one failed, by a mistake of ours.
The update's four wishes were built before it, outside of our server, and the ten wishes by a test program with stand-ins.

Once, the wish about the child also [met an update](evidence/golden-1/results/wish-update-2026-12-25-005217.txt) in the same installation: its code broke on release 2, and the AI rebuilt it. We chose the sentence and knew the release. The people and the owner were test programs.

## Check us in five minutes

1. **Recount it.** `evidence/check-readme` needs only Python `3.10+`, git and the whole history. It counts each number of the table,
   and each result in digits outside of it, in the raw files.
   Only the lines of Rust may be five percent off.
2. **Plant a fault.** `evidence/faults/run.sh F01 H03` puts [one fault and one harmless change](evidence/plans/faults.md) in front of our tests (on Linux, with Rust, gcc, Docker, uv and jq).
   `python3 evidence/faults/show.py` with the file that it names shows which test noticed what. [`lines.json`](evidence/faults/lines.json) has all forty.
3. **Take one save out, and see if we notice.** In the last run that passed, pages had to show one of the 32 saves 1,614 times, 283 of them across the switch, and always did.
   In bash, this hides one save from one page:

   ```bash
   run=evidence/golden-2/results/golden-2-2026-12-25-072530
   python3 evidence/history/check.py $run-saves.txt <(sed '$s/"save-teacher-1-1",//' $run-looks.txt)
   ```

   It prints `WRONG missing parent-1 save-teacher-1-1`. With `$run-looks.txt` alone, nothing is wrong.

None needs virtax. Of what ran there you have only the raw files.

**What we expected, and where we were wrong.** Each guess was committed before its run:

- [19 of 20 planted faults will be noticed](evidence/faults/EXPECTED-3.md) (five had run before): **wrong, it was 17.** Two that named other pupils slipped through.
- [A rule about names stops these two, and no other answer changes](evidence/faults/EXPECTED-6.md): **right,** but it was made for these two.
- [A better page for the owner has to meet three conditions, or we drop it](https://github.com/Hour49/virtax-hackathon/blob/12897f606fdf584c5feb4f3ae7284a776585bc3d/evidence/faults/EXPECTED-PAIRS.md): **it met one,** so [we dropped it](evidence/faults/README.md), though built.

## What was hard

**A merge without a conflict can still break the app.** In containers, git alone merged [4 of our 10 wishes](evidence/first-test-2/RESULT.md) into a new release without a conflict,
and in 3 of these 4 a page was unavailable (502): one release, written by us, and [one renamed field](evidence/site/no-conflict/said.txt) broke all three.
That is one case and no rate. In Git, Perl5 and Voldemort, [133 of 1,428 such merges](https://homes.cs.washington.edu/~mernst/pubs/vc-conflicts-tse2013.pdf) did not build or failed a test.

**After an update every page may differ. Whose fault is that?** The same clicks run
in [five worlds](crates/updates/src/compare/step.rs): the old app twice and once with the wish, the new app without and with it. Differences between the first two
are noise. The release's own changes should not be blamed on the wish, but a new page is: two of the seven mistakes above.

![An update behind the app: the snapshot, five worlds, how each wish ended, the switch, and every machine of the run](docs/pictures/update.svg)

*A drawing of [the last update on virtax that passed](evidence/golden-2/results/golden-2-2026-12-25-072530.txt). The machines are read from its ledger by
[the script that draws it](docs/pictures/README.md), and a test compares how the wishes ended with the run's own file. Test programs were the people and the owner. The kills at the mark are those of [other runs](evidence/kill-switch/README.md).*

**None of these ideas is ours.** Others test [all four sides of a merge](https://arxiv.org/abs/2310.02395), run [the old version twice](https://github.com/twitter-archive/diffy),
compare saves on [branches of a database](https://mwhittaker.github.io/publications/diff_testing.pdf), try updates on [a fork of the running process](https://www.cs.umd.edu/~mwh/papers/mvedsua.pdf),
or let [an AI rewrite a patch](https://github.com/with-fh/forkhub) for each release. We put them together for many people's versions of one live app,
and found no other system that does.

**Everybody moves to the new release at one moment, or nobody does, even if our server dies midway.** Then its own notes prove nothing, so
[only the live database says whether the switch happened](crates/updates/src/switch/mod.rs), under a lock. Tests on fakes [end our program at every
place](crates/updates/tests/run/crash.rs).

**When virtax answers the call for a snapshot, the memory isn't taken yet.** In one test, saves sent up to 127 ms after the answer [were in the copies](spikes/live/README.md).
So [saves are held](crates/updates/src/copy/mod.rs) until the snapshot is ready.

**An address alone doesn't say who is calling: a new fork [can get a removed one's](spikes/live/README.md).** So we
[ask virtax twice](apps/doorman/src/door.rs), before and after we read a request, and refuse if the answers differ.

**If a wish can't be built again, its person keeps the old version if that is safe, else gets the normal app.** An old version may damage the new data. So on a copy, we [play the owner's checks and look around as that person](crates/updates/src/old_version/mod.rs).

**An AI writes each version's code and nobody reviews it, so every version counts as hostile.** It has no key, no internet and no database connection. For each page it gets a signed pass that names person, version and machine, and ends with the
page. [Every data request is checked](crates/access/src/service.rs) against the pass and what virtax says about the caller.

![Who is calling: the doorman asks virtax which machine it is, and our server lets a request for one's own rows through and refuses one for another person's rows](docs/pictures/request.svg)

*A drawing of what [the runs with a hostile version](evidence/golden-3/README.md) test. Whose machine asks for whose rows is our choice for the picture.*

**If virtax doesn't answer in time, a machine may exist or not:** a [result of its own](crates/core/src/ports/platform.rs), `Unknown`, and we look for our labels before creating another.

## What virtax does here

A *point* is a snapshot of a running machine, with its memory and disk. A *fork* is a new machine that goes on from it.
In 0.1.19, which we use, a point's disk can be older than its memory ([a known fault](https://github.com/boxd-sh/virtax/issues/1987), repaired in 0.1.20). When a switch goes back, the live database goes on from a point, so its machine stands still while that point is taken. Two updates on virtax had this pause. The way back has run there, but without it, and never with a hard stop of that machine afterwards, which would show lost writes.

| We need | We use | Code |
|---|---|---|
| To test an update on real data | A point of the running database machine, and forks of it | [`copy`](crates/updates/src/copy/mod.rs) |
| To know who is asking | A host service that asks virtax `WhoIs` for the calling machine | [`doorman`](apps/doorman/src/whois.rs) |
| A version that starts warm | A fork from a point that has never served anybody | [`points.rs`](crates/adapters/virtax/src/points.rs), [`lifecycle.rs`](crates/fleet/src/machines/lifecycle.rs) |
| Versions that can't reach each other or the internet | A network and a disk of its own for each fork, `Egress::Nothing`, and virtax's tunnel as the only way in | [`machines.rs`](crates/adapters/virtax/src/machines.rs) |
| Idle people who cost little | Hibernate and wake. [A calculation](evidence/smart-forks/README.md) with invented clicks says when a fork sleeps. [In one run](evidence/everybody-home/README.md) the machines of four people (test programs) did, and each came back to their wish and the last save. It saved little memory (365 MiB held awake, 322 asleep, 402 when all were back) and took storage: 3,264 MiB, then 4,032 until the end | [`policy`](crates/fleet/src/policy/mod.rs) |

## How it is built

```text
 browser                                 the server
 -------            +------------------------------------------------------+
                    |  control: router, data rules, machines, updates      |
 our page  ------>  |     |                                  ^       |     |
   and in it,       |     | page + pass                      |       v     |
   in a closed      |     v                                  |   [database]|
   frame, the app   |  [main app] [Ana's fork] [Ben's fork]  |             |
                    |     |            |            |        |             |
                    |     +---- data request + pass -+--> doorman          |
                    +------------------------------------------------------+
        [ ] = a virtual machine of its own
```

- Decisions are plain code without input or output. virtax, the database, the AI and the clock each sit behind a trait, real and fake.
  [A test](crates/layers/src/lib.rs) fails if a crate depends on something the [architecture](docs/ARCHITECTURE.md) doesn't allow.
- For most traits [the same tests](crates/testkit/src/suite) run
  against both, and for [eight](docs/ARCHITECTURE.md#ports) they don't yet. Until 24 December a kinder fake hid that our server could not build any wish.
- An attack has to work without its defence, or stopping it proves nothing.
- The check for a wish is written before the change, as data and not a program ([D6](docs/ARCHITECTURE.md#decisions)).

More: [each part](docs/specs), [the plan](SPEC.md).

## Try it on Linux

**With Rust (rustup) and a C compiler (gcc):**

```bash
# our server on fakes. Then open http://app.localhost:8080
cargo run -p control --features offline -- apps/control/profiles/offline.json
# the tests without Docker. They need Python 3 too
cargo test
```

The first command runs our real update code with a fake app and fake machines: sign in as Mira Lumen,
open "My wishes", then "Updates", type `offline-2` and press "Begin". On 25 December, both commands and `demo/start` ran
in `ubuntu:24.04` containers with only git, curl and what is named here.

**With Docker and Python 3:**

```bash
# the attacks that need no virtax. Needs Rust, gcc, jq, Node and the browsers of evidence/browser too
evidence/attacks/run.sh
```

It makes Docker networks: with Tailscale, name lookups can stop for a moment.

**On real virtax:** [infra](infra/README.md) puts it into a VM on Linux with KVM and about 11 GiB of free memory. Then
`evidence/golden-1/live.sh` goes from a sentence to a yes (with `claude -p`, on your own plan), `apps/control/tests/golden-2-live.sh` runs the whole update
(`AI=claude` lets the AI build wishes again), and `apps/control/tests/golden_3/live.sh` the hostile version.

## What doesn't work

- No person has made a wish or an update on virtax yet, only test programs. We don't know how other wishes go.
- The update failed [twice between the six passes](evidence/golden-2/README.md): first by our own mistake, now repaired, then because 1 of 685 pages was an error page: our ledger waited for a busy disk. Four normal runs with the repair, and the ledger on another disk, have passed, which does not prove that the cause is gone. The newest run failed too: all four wishes came along, but 1 of 755 pages was an error page, and why is not proven.
- A passed check shows that the app does what the AI understood, not what the person meant.
- A wish that changes only the looks is refused, because no check could tell whether it works.
- Sharing a version is not open yet. It needs a review first, because in a shared machine a hostile version can show one person's page to the next.
- A power cut of the server can take back saves we had already answered, because on virtax [a flush inside a machine waits for no disk](https://docs.virtax.dev/internals/storage). We haven't measured how many.
- virtax runs in a VM on a busy desktop PC, so we publish no speed.
- The way to the AI through `claude -p` is for the owner's own wishes. A public demo needs a key.

More: [docs/KNOWN.md](docs/KNOWN.md).

## Written by AI agents

Coding agents wrote most of the code, tests and texts. People set the goals and took the large decisions.
**The first commit is from 23 December 2026, and on the evening of 24 December there were about 191,000 lines of Rust,** about 126,000 of them tests and fakes
([counted from git](evidence/check-readme)).

Our rule: an agent other than the author reads each change. Since 24 December that reader comes from the same AI
provider as the author. You can't check most of this on GitHub, because many pull requests have no comment.
<!-- MISSING: read by whom -->
We know of no person who has read all of it. The agents' rules are in [CLAUDE.md](CLAUDE.md). That file and the first
ones in `docs/` were adapted from rules older than the event. No code was brought in.

## Licences

Our own code is under [Apache-2.0](LICENSE). The virtax server is not open source:
[PolyForm Noncommercial](https://github.com/boxd-sh/virtax/blob/main/LICENSE), with an exception for small companies.

Everything in `experiments/pixelfed`, our own scripts too, is under [Pixelfed](https://github.com/pixelfed/pixelfed)'s
[AGPL-3.0-only](experiments/pixelfed/LICENSE). We have no connection to that project. All people and messages in the app are invented.
