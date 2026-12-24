# Wishtree: apps that become yours

Ask for a change in plain words and get your own version of the app. When the app is updated, your version is tested on a copy first, and nobody lands on
one that failed. That every version comes along is our goal and not yet what we measured: [6 of 10 wishes](evidence/first-test-2/RESULT.md) survived an update.

![A tree: the app is the trunk, four wishes are its branches, and two half circles are release 1 and release 2](evidence/golden-2/tree/tree.svg)

*A real update, drawn by our own page from [what the server had stored](evidence/golden-2/tree/README.md). The app is the trunk, each wish is a branch, and each
half circle is a release. Mira's wish (1) and Iona's (3) were written again by the AI, Élia's (4) came along by itself, and Cai (2) keeps the old version.
Toma asked for nothing and has the normal app. A red cross is a try that did not pass.*

**We knew these four results before.** Mira's, Iona's and Cai's wishes had met this release [in an earlier test](evidence/first-test-2/RESULT.md) and ended the same way.
Élia's [was chosen](evidence/fourth-wish/README.md) so that one comes along by itself. And Cai's last two tries failed [by our own fault](evidence/golden-2/README.md) and not the
version's: our check types into the field "Deadline", and the release renamed it.

Mira, a teacher, asks: "Show me who has missed two deadlines in a row." An AI writes the change and a check for what it understood,
Mira tries it in a virtual machine of her own, and her yes changes her app only. When the app gets a new release, every version is built and tested
again on a copy of the live system. **Both halves have passed on virtax, with test programs as the people:** from a sentence to a yes three times, and the update three times.

<!-- MISSING: the video, at most 3 minutes. -->
*Missing: the video.*

An entry for the holiday hackathon of [virtax](https://github.com/boxd-sh/virtax), in Rust, with a small school app in PHP that changes.

## What ran, and what didn't pass

| | Where it ran | Result |
|---|---|---|
| **From a sentence to an app of your own,** with a real AI, and test programs as the people | virtax | **Passed in three of three runs with two sentences, last with [58 of 58 checks](evidence/golden-1/results/golden-1-2026-12-24-185024.txt).** Two people asked for the same page each time: one kept it, one said no and stayed on the main app |
| **An update from beginning to end,** with four wishes, a real AI, and test programs as the people | virtax | **Passed three times, last with [47 of 47 checks](evidence/golden-2/results/golden-2-2026-12-24-210426.txt): 3 of 4 wishes came along, and each of 31 confirmed saves was there once.** Two of the wishes needed the owner's yes, which a test program gave. The owner sees at most four pairs of pages, and for Mira's wish six more that differ were only named. Two runs between the passes and 7 before them [did not pass](evidence/golden-2/README.md). Not counted: two runs with planted mistakes |
| **The same update with two mistakes that we planted** in the AI's answers | virtax | **Two of two were stopped before anybody had them, by the comparison alone: [51 of 51 checks](evidence/golden-2/results/golden-2-2026-12-24-173307.txt), in one run.** One earlier run found both too, but did not get to its end |
| **A hostile version** asks for another person's data in six ways | virtax | **It gets nothing: [51 of 51 checks](evidence/golden-3/README.md) in each of two runs.** One of the six never worked, not even without our defences, so we can't say what stops it |
| **29 attack scenes,** each with its defence and, where possible, without it | 15 on virtax, 14 without it | **[25 stopped, and we show by what](https://wishtree.bogdantruta.com/break-it).** 3 were stopped or not tried, and we can't show by what. [One still works](evidence/attacks/README.md): two hostile versions together can hold every database connection |
| **Ten wishes** through our own builder | Containers, with fakes for virtax and the database | **9 of 10 came out, but only 2 or 3 of the ten wishes were right in every line.** Two judges, both AI agents, found [30](evidence/ten-wishes/second-judge/README.md) and [33](evidence/ten-wishes/README.md) of 40 lines right |
| **The same ten sentences,** built by agents before our builder existed, then moved to a new release by scripts | Containers | **[6 of 10 survived](evidence/first-test-2/RESULT.md).** Our target was 9. What was right before was right after, but not all of it was right (19 of 27 lines). One renamed label stopped the other four |
| **Faults that we planted,** beside changes that do no harm | Containers | **[19 of 20 faults noticed](evidence/faults/README.md), two of them by a rule that we wrote after we had seen them slip through (before it: 17 of 20), but 11 of 20 harmless changes were stopped by mistake, and a person is asked about 8 more.** These are 40 of 60 planned |
| **A real app, Pixelfed:** one wish and one real update | A fork on virtax | **[The wish survived, twice](experiments/pixelfed/vm/README.md).** Scripts and coding agents did it, not our product |

**Only these two sentences have gone the whole way on virtax:** "Show me one page with everything for this week." and "Show me one page with what my child still has to hand in."
The wishes of the update were built before it, outside of our server, and the ten wishes by a test program with stand-ins.

## Check us in five minutes

Don't believe our table:

1. **Recount it.** `evidence/check-readme` needs only Python and git, and a clone with the whole history. It counts each number of the table,
   and each result in digits outside of it, in the raw files. Change one and run it again: it names the file that says otherwise.
   Only the lines of Rust may be five percent off.
2. **Plant a fault.** `evidence/faults/run.sh F01 H03` puts one fault and one harmless change in front of our tests. It needs Rust, Docker, uv and jq,
   and its last line names a file. `python3 evidence/faults/show.py` with that file shows which test noticed what. [`lines.json`](evidence/faults/lines.json) has all forty, with the fault that nobody notices.

Neither needs virtax. What ran on virtax ran on our desktop, and there you have only the raw files.

## What was hard

**A merge without a conflict can still break the app.** In containers, git alone merged [4 of our 10 wishes](evidence/first-test-2/RESULT.md) into a new release without a conflict,
and in 3 of these 4 a page was unavailable (502): one release, written by us, and [one renamed field](evidence/site/no-conflict/said.txt) broke all three.
That is one case and no rate. In Git, Perl5 and Voldemort, [133 of 1,428 such merges](https://homes.cs.washington.edu/~mernst/pubs/vc-conflicts-tse2013.pdf) did not build or failed a test.

**After an update every page may look different, so we must find out whose fault each difference is.** The same clicks run
in five worlds: the old app twice, the old app with the wish, the new app, and the new app with the wish. What differs between the first
two is noise. What the release changed for everybody should not be blamed on the wish. It still is when the
release renames a label or adds a page: that alone caused five of the eleven mistakes with harmless changes above. The rest is judged
[step by step](crates/updates/src/compare/step.rs), for pages and for saves.

**None of these ideas is ours.** Others test [all four sides of a merge](https://arxiv.org/abs/2310.02395), run [the old version twice](https://github.com/twitter-archive/diffy),
compare saves on [branches of a database](https://mwhittaker.github.io/publications/diff_testing.pdf), try updates on [a fork of the running process](https://www.cs.umd.edu/~mwh/papers/mvedsua.pdf),
or let [an AI rewrite a patch](https://github.com/with-fh/forkhub) for each release. We put them together for many people's versions of one live app,
and found no other system that does.

**Everybody moves to the new release at one moment, or nobody does, even if our server dies in the middle.** Then its own notes prove nothing, so
[only the live database says whether the switch happened](crates/updates/src/switch/mod.rs), under a lock. Before the switch
everything can be taken back, after it nothing, because people have saved since. Tests on fakes [end our program at every
place](crates/updates/tests/run/crash.rs). On virtax we killed a test program made of the same parts (`kill -9`), and our server did the repair.
Killed before the switch, it went back, and killed right after it, it went forward, with each of 90 answered saves there once. But
[that run](evidence/copy-switch/README.md) did not pass: after two kills, an app that nobody needs was left over until the next start.

**When virtax answers the call for a snapshot, the memory isn't taken yet.** In one test, saves sent up to 127 ms after the answer [were in the copies](spikes/live/README.md).
So [saves are held](crates/updates/src/copy/mod.rs) until the snapshot is ready.

**An address alone doesn't say who is calling, because it is used again.** When a fork is removed, the next one [can get its address](spikes/live/README.md). So we
[ask virtax twice](apps/doorman/src/door.rs), before and after we read a request, and refuse if the answers differ.

**If a wish can't be built again, its person keeps the old version, but only if that is safe.** It may damage the new data. So on a copy, we [play the owner's checks and then look around as that person](crates/updates/src/old_version/mod.rs). If
the old version isn't safe, the person gets the normal app.

**An AI writes the code of a version and nobody reviews it, so every version counts as hostile.** It has no key, no way to the internet and no
connection to the database. For each page it gets a signed pass that names the person, the version and the machine, and ends with
it. [Every data request is checked](crates/access/src/service.rs) against the pass and what virtax says about the caller.

**If virtax doesn't answer in time, a machine may exist or not:** a [result of its own](crates/core/src/ports/platform.rs), `Unknown`, and we look before creating another.

## What virtax does here

A *point* is a snapshot of a running machine, with its memory and disk. A *fork* is a new machine that goes on from that moment.

| We need | We use | Code |
|---|---|---|
| To test an update on real data while people work | A point of the running database machine. Saves wait for a moment, and each test world is a fork of it | [`copy`](crates/updates/src/copy/mod.rs) |
| To know who is asking, whatever the caller claims | A host service that asks virtax `WhoIs` for the calling machine | [`doorman`](apps/doorman/src/whois.rs) |
| A version that starts warm, one for each person | A fork from a point that has never served anybody | [`points.rs`](crates/adapters/virtax/src/points.rs), [`lifecycle.rs`](crates/fleet/src/machines/lifecycle.rs) |
| Versions that can't reach each other or the internet | A network for each fork, and `Egress::Nothing` | [`machines.rs`](crates/adapters/virtax/src/machines.rs) |
| Idle people who cost little | Hibernate and wake. [A calculation](evidence/smart-forks/README.md) with invented clicks says when a fork sleeps. It doesn't count yet that each sleep takes more room on the disk | [`policy`](crates/fleet/src/policy/mod.rs) |

**A container needs less memory than a fork:** one more person added [14 MiB against 22](spikes/live/README.md). That was a stand-in app and not the school
app, in three runs with virtax 0.1.19 in a VM on a desktop PC. We use forks because each has its own kernel and network, and
takes an eighth of the memory of one more whole machine (22 MiB against 175).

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

- Decisions are plain code without input or output. virtax, the database, the AI and the clock each sit behind a trait, with a real side and a fake one.
  [A test](crates/layers/src/lib.rs) fails if a crate depends on something the [architecture](docs/ARCHITECTURE.md) doesn't allow.
- For most traits [the same tests](crates/testkit/src/suite) run
  against both, and for [eight](docs/ARCHITECTURE.md#ports) they don't yet. A kinder fake hid from us until 24 December that our server could not build any wish. A fake can't prove that forks are kept apart, so the attacks from one fork on another run on virtax.
- An attack has to work once its defence is switched off, or the test that stops it proves nothing. Only test programs have such switches.
- The AI proposes and the code decides. The check for a wish is written before the change, and it is data and not a program ([D6](docs/ARCHITECTURE.md#decisions)).

There is [one text for each part](docs/specs), and [the plan as we wrote it](SPEC.md).

**Ten minutes? Read these five files:**

- [`crates/adapters/virtax/src/machines.rs`](crates/adapters/virtax/src/machines.rs): machines and forks, and what we do without a clear answer
- [`apps/doorman/src/whois.rs`](apps/doorman/src/whois.rs): which machine is asking: every data request rests on it
- [`crates/updates/src/copy/mod.rs`](crates/updates/src/copy/mod.rs): the copy of the live database wakes up with its users' open connections and locks
- [`crates/updates/src/switch/mod.rs`](crates/updates/src/switch/mod.rs): everybody moves at one moment, and our server can die at any point
- [`crates/updates/src/compare/step.rs`](crates/updates/src/compare/step.rs): whose fault a changed page is, the part that is still wrong sometimes

## Try it

**With only a browser:** [End our server at any moment](https://wishtree.bogdantruta.com/end-it/). Our update code runs in that page. It dies where you press,
and you see what it repairs after its restart. virtax and the database are stand-ins there. [Try to break it](https://wishtree.bogdantruta.com/break-it) shows our attacks, from stored runs.

**With Rust (rustup) and a C compiler (gcc),** on Linux, with git:

```bash
# our server on fakes. Then open http://app.localhost:8080
cargo run -p control --features offline -- apps/control/profiles/offline.json
# the tests without Docker. They need at least Python 3 too
cargo test
```

The first command shows our page with the closed frame, but its app is a fake that says only "The offline app". Sign in as the teacher Mira Lumen, who is the owner there,
open "Updates", type `offline-2` and press "Begin": the real update runs on fake machines. On an empty computer we have tried only this command, before it needed
`--features offline`: in Debian 13 (a container with 4 processors and 4 GB), with nothing but git, curl, gcc and Rust, our page answered.

`cargo test` leaves a `control` with fakes in it: `cargo build -p control` makes the real one again.

**With Docker and Python 3,** on Linux:

```bash
# the school app alone. It prints an address, where you choose one of ten people
guests/class-app/test --serve
# the attacks that need no virtax. Needs Rust, a C compiler and jq too
evidence/attacks/run.sh
```

Both make and remove Docker networks, which can stop name lookups for a moment on a computer with Tailscale.

**On real virtax:** [infra](infra/README.md) puts it into a VM on a Linux computer with KVM and about 11 GiB of free memory. Then
`evidence/golden-1/live.sh` goes from a sentence to a yes (with `claude -p`, on your own plan), `apps/control/tests/golden-2-live.sh` runs the whole update
(`AI=claude` lets the AI build wishes again), and `apps/control/tests/golden_3/live.sh` the hostile version.

## What doesn't work

- No person has made a wish or an update on virtax yet, only test programs. We don't know how other wishes go.
- The update failed [twice between the three passes](evidence/golden-2/README.md): first by our own mistake, now repaired, then because 1 of 685 pages was an error page: our ledger waited for a busy disk. One normal run with the repair, and the ledger on another disk, has passed, which does not prove that the cause is gone.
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
(`git ls-files -z '*.rs' | xargs -0 cat | wc -l`, and for the tests the same with `'*/tests/*.rs' '*/tests.rs' 'crates/testkit/*.rs'`). That is more
than anybody can read, so we don't ask you to trust the code.

Our rule is that an agent that is not the author reads each change. Since 24 December that reader comes from the same AI
provider as the author. You can't check most of this on GitHub, because many pull requests have no comment.
<!-- MISSING: what a person has read. Ask the owner, don't guess. -->
We know of no person who has read all of it. The agents' rules are in [CLAUDE.md](CLAUDE.md). That file and the first
ones in `docs/` were adapted from working rules that existed before the event. No code was brought in.

## Licences

Our own code is under [Apache-2.0](LICENSE), like virtax's SDK, which it uses. The virtax server is not open source: it has
[a licence of its own](https://github.com/boxd-sh/virtax/blob/main/LICENSE), PolyForm Noncommercial with an exception for small companies.

Everything in `experiments/pixelfed`, our own scripts there too, is under the licence of [Pixelfed](https://github.com/pixelfed/pixelfed),
[AGPL-3.0-only](experiments/pixelfed/LICENSE). We have no connection to that project. All people and messages in the examples are invented.
