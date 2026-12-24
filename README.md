# Wishtree: apps that become yours

Ask for a change in plain words, get your own version of the app, and keep it when the app is updated.

![A tree: the app is the trunk, four wishes are its branches, and two half circles are release 1 and release 2](evidence/golden-2/tree/tree.svg)

*A real update, drawn by our own page from [what the server had stored](evidence/golden-2/tree/README.md). The app is the trunk, each wish is a branch, and each
half circle is a release. The AI built wishes 1 and 3 again, wish 4 came along by itself, and wish 2 stayed on its old version.*

A teacher asks: "I give the same homework every year. Let me start from an old task, so I don't have to type it all again." An AI writes the
change and a check for what it understood, and the teacher tries it in a virtual machine of their own before saying yes. That yes changes the
app of this teacher only. When the app gets a new release, every version is built and tested again on a copy of the live system, and nobody
is moved to a version that failed.

<!-- MISSING: the video, at most 3 minutes. -->
*Missing: the video.*

An entry for the holiday hackathon of [virtax](https://github.com/boxd-sh/virtax), in Rust, with a small school app in PHP as the app that changes.

## What ran, and what didn't pass

| | Where it ran | Result |
|---|---|---|
| **An update from beginning to end,** with people saving, four wishes and a real AI | virtax | **Passed once: [42 of 42 checks](evidence/golden-2/results/golden-2-2026-12-24-150835.txt).** 3 of 4 wishes came along: 1 by git alone, and 2 built again by the AI. The person with the other wish kept the old version. Each of 33 confirmed saves was there once, 0 of 500 pages were errors, and 1 person was told that the app is newer now. **What it doesn't show:** a test program called "Begin" and the owner's yes to 2 wishes, and the versions of release 1 were put in beforehand. The complete run before it [did not pass](evidence/golden-2/README.md). The run after it, the first through the owner's own pages, stopped at the owner's yes: the first yes worked, and then the page of the second question was missing, by a mistake of ours |
| **A hostile version** asks for another person's data in six ways | virtax | Gets nothing: [51 of 51 checks](evidence/golden-3/README.md) in each of two runs. One of the six never worked, not even without our defences, so we can't say what stops it |
| **29 attack scenes,** each with its defence and, where possible, without it | virtax and this computer | [25 stopped, and we show by what](https://wishtree.bogdantruta.com/break-it). 3 were stopped or not tried, and we can't show by what. **[One still works](evidence/attacks/README.md):** two hostile versions together can hold every database connection |
| **Ten wishes** through our own builder | Containers | 9 of 10 came out. Two judges, both AI agents, found [30](evidence/ten-wishes/second-judge/README.md) and [33](evidence/ten-wishes/README.md) of 40 lines right, and only 2 or 3 of the ten wishes right in every line |
| **The same ten sentences,** built by agents before our builder existed, then moved to a new release by scripts | Containers | [6 of 10 survived](evidence/first-test-2/RESULT.md): what was right before was right after, which doesn't mean that all of it was right (19 of 27 lines). Our target was 9. One renamed label stopped the other four |
| **Faults that we planted,** beside changes that do no harm | Containers | The first ten of sixty planned: [5 of 5 faults noticed, after a repair, and 2 of 5 harmless changes stopped by mistake](evidence/faults/README.md). Before the repair, nobody noticed a wish that works only for the people in its check |
| **A real app, Pixelfed:** one wish and one real update | A fork on virtax | [The wish survived, twice](experiments/pixelfed/vm/README.md). Scripts and coding agents did it, not our product |

**Not on virtax yet:** the whole way from a sentence to an accepted wish. The page with the attacks is made from the
stored runs by [`evidence/break-it/page`](evidence/break-it/page).

## What was hard

**Finding out whose fault a changed page is.** After an update every page may look different, and that is no fault. So the same clicks run
in five worlds: the old app twice, the old app with the wish, the new app, and the new app with the wish. What differs between the first
two is noise. What the release changed for everybody should not be blamed on the wish. It still is when the
release renames a label: that caused both mistakes with harmless changes above. The rest is judged
[step by step](crates/updates/src/compare/step.rs), for pages and for saves.

**Moving everybody at one moment, or nobody.** Our server can die in the middle. Then its own notes prove nothing, so
[only the live database says whether the switch happened](crates/updates/src/switch/mod.rs), under a lock. Before the switch
everything can be taken back. After it nothing goes back, because people have saved since.

**Letting somebody stay behind.** If a wish can't be built again, the old version may still work beside the new release, or it may damage
the new data. On a copy, we [play the owner's checks and then look around as that person](crates/updates/src/old_version/mod.rs) before we decide. If
the old version isn't safe, the person gets the normal app.

**Code that nobody has reviewed.** An AI wrote it, so every version counts as hostile. It has no key, no way to the internet and no
connection to the database. For each page it gets a signed pass that names the person, the version and the machine, and that ends with the
page. [Every data request is checked](crates/access/src/service.rs) against the pass and against what virtax says about the caller.

**Calls without an answer.** If virtax doesn't answer in time, the machine may exist or not. That is a
[result of its own](crates/core/src/ports/platform.rs), `Unknown`. We look for the machine by its label and don't create a second one.

## What virtax does here

A *point* is a snapshot of a running machine, with its memory and disk. A *fork* is a new machine that goes on from that moment.

| We need | We use | Code |
|---|---|---|
| To test an update on real data while people work | A point of the running database machine. Saves wait for a moment, and each test world is a fork of it | [`copy`](crates/updates/src/copy/mod.rs) |
| To know who is asking, whatever the caller claims | A host service that asks virtax `WhoIs` for the calling machine | [`doorman`](apps/doorman/src/whois.rs) |
| A version that starts warm, one for each person | A fork from a point that has never served anybody | [`points.rs`](crates/adapters/virtax/src/points.rs), [`lifecycle.rs`](crates/fleet/src/machines/lifecycle.rs) |
| Versions that can't reach each other or the internet | A network for each fork, and `Egress::Nothing` | [`machines.rs`](crates/adapters/virtax/src/machines.rs) |
| Idle people who cost little | Hibernate and wake | [`decisions.rs`](crates/fleet/src/machines/decisions.rs) |

**A container needs less memory than a fork:** one more person added [14 MiB against 22](spikes/live/README.md). We use forks because each one has a kernel
and a network of its own, and because a running database can be copied together with its memory.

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

- Decisions are plain code without input or output. virtax, the database, the AI and the clock each sit behind a trait.
  [A test](crates/layers/src/lib.rs) fails if a crate depends on something that the [architecture](docs/ARCHITECTURE.md) doesn't allow.
- The traits for virtax, the stores, the AI and the checks have a real side and a fake one, and [the same tests](crates/testkit/src/suite) run
  against both. A fake can't prove that forks are kept apart, so the attacks from one fork on another run on virtax.
- An attack has to work once its defence is switched off, or the test that stops it proves nothing. Only test programs have such switches.
- The AI proposes and the code decides. The check for a wish is written before the change, and it is data and not a program ([D6](docs/ARCHITECTURE.md#decisions)).

There is [one text for each part](docs/specs), and [the plan as we wrote it](SPEC.md).

There are about 172,000 lines of Rust, and about 113,000 of them are tests and fakes (`git ls-files -z '*.rs' | xargs -0 cat | wc -l`, and
for the tests the same with `'*/tests/*.rs' '*/tests.rs' 'crates/testkit/*.rs'`). **If you have ten minutes, read these five files:**

- [`crates/adapters/virtax/src/machines.rs`](crates/adapters/virtax/src/machines.rs): machines and forks, because it shows what we do when virtax gives no clear answer
- [`apps/doorman/src/whois.rs`](apps/doorman/src/whois.rs): which machine is asking, because every data request rests on that answer
- [`crates/updates/src/copy/mod.rs`](crates/updates/src/copy/mod.rs): the copy of the live database, because it wakes up with the open connections and locks of the people who use it
- [`crates/updates/src/switch/mod.rs`](crates/updates/src/switch/mod.rs): everybody moves at one moment, because our server can die at any point of it
- [`crates/updates/src/compare/step.rs`](crates/updates/src/compare/step.rs): whose fault a changed page is, because this is the part that is still wrong sometimes

## Try it

On Linux. We have not tried it on a fresh computer yet.

```bash
# the school app alone. Needs Docker and Python 3
guests/class-app/test --serve
# our server on fakes. Needs Rust. Then open http://app.localhost:8080
cargo run -p control -- apps/control/profiles/offline.json
# the tests that need nothing else
cargo test
# the attacks that need no virtax. Needs Docker
evidence/attacks/run.sh
```

The first command prints an address, where you choose one of ten invented people. In the second you see our page with the closed frame, but
the app in it is a fake that says only "The offline app". The school app and the attacks make Docker networks and remove them again, and on a
computer with Tailscale that can stop name lookups for a moment.

**On real virtax:** [infra](infra/README.md) puts it into a VM on a Linux computer with KVM and about 11 GiB of free memory. Then:

```bash
apps/control/tests/golden_3/live.sh      # a hostile version asks for somebody else's data
apps/control/tests/golden-2-live.sh      # the whole update. AI=claude lets the AI build wishes again, on your own plan
```

## What doesn't work

- The update has passed on virtax only once, and a test program said yes for the owner. Through the owner's own pages it has not passed. Nobody has made a wish there from the first sentence to the yes.
- A passed check shows that the app does what the AI understood, and not what the person meant.
- A wish that changes only the looks is refused, because no check could tell whether it works.
- In a machine that several people share, a hostile version can show one person's page to the next. So a version may only be shared after a review.
- virtax runs in a VM on a busy desktop PC, so we publish no speed.
- The way to the AI through `claude -p` is for the owner's own wishes. A public demo needs a key.

The longer list is in [docs/KNOWN.md](docs/KNOWN.md).

## Written by AI agents

Coding agents wrote most of the code, the tests and the texts. People set the goals and took the large decisions. The judges above are
agents too. Our rule is that an agent that is not the author reads each change. Since 24 December that reader comes from the same AI
provider as the author. Most of this can't be checked on GitHub: on 24 December, 49 of the 87 pull requests merged into `next` had no comment or review.
<!-- MISSING: what a person has read. Ask the owner, don't guess. -->
We know of no person who has read all of it. The agents' rules are in [CLAUDE.md](CLAUDE.md). That file and the first
ones in `docs/` were adapted from working rules that existed before the event. No code was brought in.

## Licences

The licence of our own code is not decided yet. Our changes to [Pixelfed](https://github.com/pixelfed/pixelfed) are under its licence, the
[AGPL-3.0](experiments/pixelfed/wish/AGPL-3.0.txt). We have no connection to that project. All people and messages in the examples are invented.
