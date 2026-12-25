# Wishtree: apps that become yours

An entry for the holiday hackathon of [virtax](https://github.com/boxd-sh/virtax), in Rust, with a small school app in PHP.

Ask for a change in plain words and get your own version of the app. When the app is updated, your version is tested on a copy first, and nobody lands on
one that failed. That every version comes along is our goal and not yet what we measured: in our first test, with scripts and before our product existed,
[6 of 10 wishes](evidence/first-test-2/RESULT.md) survived an update.

<!-- MISSING: the video, at most 3 minutes, as a still with its link: [![...](STILL)](LINK) -->
*Missing: the video.*

**See it in a browser:** [four people before and after the update](https://wishtree.bogdantruta.com/) (stored pictures), and
[end our server at any moment](https://wishtree.bogdantruta.com/end-it/) (virtax and the database are stand-ins).

Mira, a teacher, asks: "Show me who has missed two deadlines in a row." An AI writes the change and a check for what it understood,
Mira tries it in a virtual machine of her own, and her yes changes her app only. When the app gets a new release, every version is built and tested
again on a copy of the live system. The copy is a fork: virtax takes a snapshot of the running database machine, with its memory, and each test world goes on from it.

**Each person's AI-written version runs behind a kernel of its own and still starts warm,** as a copy of a running machine. The first copy of a version costs about as much memory
as a whole machine, [each further one 22 MiB and not 175](spikes/live/README.md), measured with a stand-in app. A container needs less (14 MiB), but shares the server's kernel.

**Both halves have passed on virtax, with test programs as the people:** from a sentence to a yes three times, and the update four times. And once more, both ran one after the other in one installation.

![A tree: the app is the trunk, four wishes are its branches, and two half circles are release 1 and release 2](evidence/golden-2/tree/tree.svg)

*A real update, drawn by our own page from [what the server had stored](evidence/golden-2/tree/README.md). The app is the trunk, each wish a branch, each
half circle a release. Mira's wish (1) and Iona's (3) were written again by the AI, Élia's (4) came along by itself, and Cai (2) keeps the old version.
Toma asked for nothing and has the normal app. A red cross is a try that did not pass, the number in a box is the try that passed, a blue leaf a machine that people can use.*

**We knew these four results before.** Mira's, Iona's and Cai's wishes had met this release [in an earlier test](evidence/first-test-2/RESULT.md) and ended the same way.
Élia's [was chosen](evidence/fourth-wish/README.md) so that one comes along by itself. Cai's last two tries failed [by our own fault](evidence/golden-2/README.md):
our check types into the field "Deadline", and the release renamed it.

## What ran, and what didn't pass

| | Where it ran | Result |
|---|---|---|
| **From a sentence to an app of your own,** with a real AI, and test programs as the people | virtax | **Passed in three of three runs with two sentences, last with [58 of 58 checks](evidence/golden-1/results/golden-1-2026-12-24-185024.txt)** (script and browser added up; [with pictures](evidence/golden-1/README.md)). Two people asked for the same page each time: one kept it, one said no and stayed on the main app |
| **An update from beginning to end,** with four wishes and a real AI | virtax | **Passed four times, last with [47 of 47 checks](evidence/golden-2/results/golden-2-2026-12-24-232151.txt): 3 of 4 wishes came along, and each of 32 confirmed saves was there once.** Two of the wishes needed the owner's yes, which a test program gave. The owner sees at most four pairs of pages, and for Mira's wish six more that differ were only named. Two runs between the passes and 7 before them [did not pass](evidence/golden-2/README.md). Not counted: two runs with planted mistakes |
| **The same update with two mistakes that we planted** in the AI's answers | virtax | **Two of two were stopped before anybody had them, by the comparison alone: [51 of 51 checks](evidence/golden-2/results/golden-2-2026-12-24-173307.txt), in one run.** One earlier run found both too, but did not get to its end |
| **A hostile version** asks for another person's data in six ways | virtax | **It gets nothing: [51 of 51 checks](evidence/golden-3/README.md) in each of two runs.** One of the six never worked, not even without our defences, so we can't say what stops it |
| **31 attack scenes,** each with its defence and, where possible, without it | 15 on virtax, 16 without it | **[26 stopped, and we show by what](https://wishtree.bogdantruta.com/break-it).** 3 were stopped or not tried, and we can't show by what. [Two still work](evidence/attacks/README.md): two hostile versions together can hold every database connection, and a pupil's unescaped form can take a teacher's next click |
| **Ten wishes** through our own builder | Containers, with fakes for virtax and the database | **9 of 10 came out, but only 2 or 3 of the ten wishes were right in every line.** Two judges, both AI agents, found [30](evidence/ten-wishes/second-judge/README.md) and [33](evidence/ten-wishes/README.md) of 40 lines right |
| **The same ten sentences,** built by agents before our builder existed, then moved to a new release by scripts | Containers | **[6 of 10 survived](evidence/first-test-2/RESULT.md).** Our target was 9. What was right before was right after, but not all of it was right (19 of 27 lines). One renamed label stopped the other four |
| **Faults that we planted,** beside changes that do no harm | Containers | **[19 of 20 faults noticed](evidence/faults/README.md), two of them by a rule that we wrote after we had seen them slip through (before it: 17 of 20), but 11 of 20 harmless changes were stopped by mistake, and a person is asked about 8 more.** These are 40 of 60 planned |
| **A real app, Pixelfed:** one wish and one real update | A fork on virtax | **[The wish survived, twice](experiments/pixelfed/vm/README.md).** Scripts and coding agents did it, not our product |

**Only these two sentences have gone the whole way on virtax:** "Show me one page with everything for this week." and "Show me one page with what my child still has to hand in."
The four wishes of the update in the table were built before it, outside of our server, and the ten wishes by a test program with stand-ins.

Once, a wish and an update went through one installation on virtax ([output](evidence/golden-1/results/wish-update-2026-12-25-005217.txt)): "Show me one page with what my child still has to hand in." was written, tried and kept, and then release 2 came. Its code no longer worked there, and the AI rebuilt it. We chose the sentence and knew the release. The people and the owner were test programs.

## Check us in five minutes

1. **Recount it.** `evidence/check-readme` needs only Python and git, and a clone with the whole history. It counts each number of the table,
   and each result in digits outside of it, in the raw files. Change one and run it again: it names the file that says otherwise.
   Only the lines of Rust may be five percent off.
2. **Plant a fault.** `evidence/faults/run.sh F01 H03` puts one fault and one harmless change in front of our tests. It needs Rust, Docker, uv and jq,
   and its last line names a file. `python3 evidence/faults/show.py` with that file shows which test noticed what. [`lines.json`](evidence/faults/lines.json) has all forty, with the fault that nobody notices.

Neither needs virtax. Of what ran there you have only the raw files.

## What was hard

**A merge without a conflict can still break the app.** In containers, git alone merged [4 of our 10 wishes](evidence/first-test-2/RESULT.md) into a new release without a conflict,
and in 3 of these 4 a page was unavailable (502): one release, written by us, and [one renamed field](evidence/site/no-conflict/said.txt) broke all three.
That is one case and no rate. In Git, Perl5 and Voldemort, [133 of 1,428 such merges](https://homes.cs.washington.edu/~mernst/pubs/vc-conflicts-tse2013.pdf) did not build or failed a test.

**After an update every page may look different, so we must find out whose fault each difference is.** The same clicks run
in five worlds: the old app twice, the old app with the wish, the new app, and the new app with the wish. What differs between the first
two is noise. What the release changed for everybody should not be blamed on the wish. It still is when the
release renames a label or adds a page: that alone caused five of the eleven mistakes with harmless changes above. The rest is judged
[step by step](crates/updates/src/compare/step.rs), on pages and saves.

**None of these ideas is ours.** Others test [all four sides of a merge](https://arxiv.org/abs/2310.02395), run [the old version twice](https://github.com/twitter-archive/diffy),
compare saves on [branches of a database](https://mwhittaker.github.io/publications/diff_testing.pdf), try updates on [a fork of the running process](https://www.cs.umd.edu/~mwh/papers/mvedsua.pdf),
or let [an AI rewrite a patch](https://github.com/with-fh/forkhub) for each release. We put them together for many people's versions of one live app,
and found no other system that does.

**Everybody moves to the new release at one moment, or nobody does, even if our server dies midway.** Then its own notes prove nothing, so
[only the live database says whether the switch happened](crates/updates/src/switch/mod.rs), under a lock. Before the switch
everything can be taken back, after it nothing. Tests on fakes [end our program at every
place](crates/updates/tests/run/crash.rs). On virtax we killed a test program made of the same parts three times (`kill -9`), and our server once, while it
repaired. Killed before the switch, the update went back, and killed right after it, it went forward, with each of 61 answered saves there once.
[That run](evidence/copy-switch/README.md) passed. It is one run, and the two before it failed.

**When virtax answers the call for a snapshot, the memory isn't taken yet.** In one test, saves sent up to 127 ms after the answer [were in the copies](spikes/live/README.md).
So [saves are held](crates/updates/src/copy/mod.rs) until the snapshot is ready.

**An address alone doesn't say who is calling, because it is used again.** When a fork is removed, the next one [can get its address](spikes/live/README.md). So we
[ask virtax twice](apps/doorman/src/door.rs), before and after we read a request, and refuse if the answers differ.

**If a wish can't be built again, its person keeps the old version, but only if that is safe.** It may damage the new data. So on a copy, we [play the owner's checks and look around as that person](crates/updates/src/old_version/mod.rs). If
the old version isn't safe, the person gets the normal app.

**An AI writes each version's code and nobody reviews it, so every version counts as hostile.** It has no key, no internet and no database connection. For each page it gets a signed pass that names person, version and machine, and ends with the
page. [Every data request is checked](crates/access/src/service.rs) against the pass and what virtax says about the caller.

**If virtax doesn't answer in time, a machine may exist or not:** a [result of its own](crates/core/src/ports/platform.rs), `Unknown`, and we look for our labels before creating another.

## What virtax does here

A *point* is a snapshot of a running machine, with its memory and disk. A *fork* is a new machine that goes on from it.
In 0.1.19, which we use, a point's disk can be older than its memory ([a known fault](https://github.com/boxd-sh/virtax/issues/1987), repaired in 0.1.20). When a switch goes back, the live database goes on from a point. That has run on virtax, but not with a hard stop of that machine afterwards, which could then lose writes.

| We need | We use | Code |
|---|---|---|
| To test an update on real data while people work | A point of the running database machine. Saves wait for a moment, and each test world is a fork of it | [`copy`](crates/updates/src/copy/mod.rs) |
| To know who is asking, whatever the caller claims | A host service that asks virtax `WhoIs` for the calling machine | [`doorman`](apps/doorman/src/whois.rs) |
| A version that starts warm, one for each person | A fork from a point that has never served anybody | [`points.rs`](crates/adapters/virtax/src/points.rs), [`lifecycle.rs`](crates/fleet/src/machines/lifecycle.rs) |
| Versions that can't reach each other or the internet | A network and a disk of its own for each fork, `Egress::Nothing`, and virtax's tunnel as the only way in | [`machines.rs`](crates/adapters/virtax/src/machines.rs) |
| Idle people who cost little | Hibernate and wake. [A calculation](evidence/smart-forks/README.md) with invented clicks says when a fork sleeps. It doesn't count yet that each sleep takes more room on the disk | [`policy`](crates/fleet/src/policy/mod.rs) |

**A container needs less memory than a fork:** one more person added [14 MiB against 22](spikes/live/README.md), with a stand-in app,
in three runs with virtax 0.1.19 in a VM on a desktop PC.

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
  against both, and for [eight](docs/ARCHITECTURE.md#ports) they don't yet. A kinder fake hid from us until 24 December that our server could not build any wish.
- An attack has to work once its defence is switched off, or the test that stops it proves nothing.
- The AI proposes and the code decides. The check for a wish is written before the change, as data and not a program ([D6](docs/ARCHITECTURE.md#decisions)).

There is [one text for each part](docs/specs), and [the plan as we wrote it](SPEC.md).

**Ten minutes? Five files:**

- [`crates/adapters/virtax/src/machines.rs`](crates/adapters/virtax/src/machines.rs): machines and forks, and what we do without a clear answer
- [`apps/doorman/src/whois.rs`](apps/doorman/src/whois.rs): which machine is asking
- [`crates/updates/src/copy/mod.rs`](crates/updates/src/copy/mod.rs): a copy of the live database wakes up with open connections and locks
- [`crates/updates/src/switch/mod.rs`](crates/updates/src/switch/mod.rs): everybody moves at one moment, and our server can die at any point
- [`crates/updates/src/compare/step.rs`](crates/updates/src/compare/step.rs): whose fault a changed page is, still wrong sometimes

## Try it

**With only a browser:** [End our server at any moment](https://wishtree.bogdantruta.com/end-it/) runs our update code in the page. It dies where you press, and you see what it repairs.
[Try to break it](https://wishtree.bogdantruta.com/break-it) shows our attacks, from stored runs.

**With Rust (rustup) and a C compiler (gcc),** on Linux, with git:

```bash
# our server on fakes. Then open http://app.localhost:8080
cargo run -p control --features offline -- apps/control/profiles/offline.json
# the tests without Docker. They need at least Python 3 too
cargo test
```

The first command shows our page with the closed frame, but its app is a fake. Sign in as Mira Lumen, the owner there,
open "Updates", type `offline-2` and press "Begin": the real update runs on fake machines. On an empty computer we have tried only this command, before it needed
`--features offline`: in a Debian 13 container with only git, curl, gcc and Rust, our page answered.

`cargo test` leaves a `control` with fakes in it: `cargo build -p control` makes the real one again.

**With Docker and Python 3,** on Linux:

```bash
# the school app alone. It prints an address, where you choose one of ten people
guests/class-app/test --serve
# the attacks that need no virtax. Needs Rust, a C compiler, jq and the browsers of evidence/browser too
evidence/attacks/run.sh
```

Both make Docker networks: with Tailscale, name lookups can stop for a moment.

**On real virtax:** [infra](infra/README.md) puts it into a VM on a Linux computer with KVM and about 11 GiB of free memory. Then
`evidence/golden-1/live.sh` goes from a sentence to a yes (with `claude -p`, on your own plan), `apps/control/tests/golden-2-live.sh` runs the whole update
(`AI=claude` lets the AI build wishes again), and `apps/control/tests/golden_3/live.sh` the hostile version.

## What doesn't work

- No person has made a wish or an update on virtax yet, only test programs. We don't know how other wishes go.
- The update failed [twice between the four passes](evidence/golden-2/README.md): first by our own mistake, now repaired, then because 1 of 685 pages was an error page: our ledger waited for a busy disk. Two normal runs with the repair, and the ledger on another disk, have passed, which does not prove that the cause is gone.
- A passed check shows that the app does what the AI understood, not what the person meant.
- A wish that changes only the looks is refused, because no check could tell whether it works.
- Sharing a version is not open yet. It needs a review first, because in a shared machine a hostile version can show one person's page to the next.
- A power cut of the server can take back saves we had already answered, because on virtax [a flush inside a machine waits for no disk](https://docs.virtax.dev/internals/storage). We haven't measured how many.
- virtax runs in a VM on a busy desktop PC, so we publish no speed.
- The way to the AI through `claude -p` is for the owner's own wishes. A public demo needs a key.

More is in [docs/KNOWN.md](docs/KNOWN.md).

## Written by AI agents

Coding agents wrote most of the code, the tests and the texts. People set the goals and took the large decisions.
**The first commit is from 23 December 2026, and on the evening of 24 December there were about 191,000 lines of Rust,** about 126,000 of them tests and fakes
(`git ls-files -z '*.rs' | xargs -0 cat | wc -l`, and for the tests the same with `'*/tests/*.rs' '*/tests.rs' 'crates/testkit/*.rs'`). That is more than anybody can read.

Our rule: an agent that is not the author reads each change. Since 24 December that reader comes from the same AI
provider as the author. You can't check most of this on GitHub, because many pull requests have no comment.
<!-- MISSING: what a person has read. Ask the owner, don't guess. -->
We know of no person who has read all of it. The agents' rules are in [CLAUDE.md](CLAUDE.md). That file and the first
ones in `docs/` were adapted from working rules that existed before the event. No code was brought in.

## Licences

Our own code is under [Apache-2.0](LICENSE), like virtax's SDK, which it uses. The virtax server is not open source: it has
[its own licence](https://github.com/boxd-sh/virtax/blob/main/LICENSE), PolyForm Noncommercial with an exception for small companies.

Everything in `experiments/pixelfed`, our own scripts there too, is under the licence of [Pixelfed](https://github.com/pixelfed/pixelfed),
[AGPL-3.0-only](experiments/pixelfed/LICENSE). We have no connection to that project. All people and messages in the examples are invented.
