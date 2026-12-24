# Wishtree: apps that become yours

Ask for a change in plain words, get your own version of the app, and keep it when the app is updated.

A pupil asks: "Split long tasks into short steps and let me tick them off." An AI writes that change, a check shows that it
works, and the pupil tries it before saying yes. From then on this pupil gets their own version at the same address. Everybody else
still sees the normal app. When the app gets a new release, every version is tested on a copy of the live system, and people are
moved only if their version passes.

That is the goal. Not all of it works yet: [What works today](#what-works-today) says which parts do.

Built on [virtax](https://github.com/boxd-sh/virtax) for its holiday hackathon, in Rust, with a small school app in PHP as the app that
changes.

## What works today

| | Where it ran | Look here |
|---|---|---|
| A hostile version asks for another person's data in six ways and gets nothing | On virtax, 51 of 51 checks in each of two runs. One of the six never works, also without our defences | [evidence/golden-3](evidence/golden-3/README.md) |
| Attacks run with their defence on, and again with it off where that is possible, to show what stops them | On this computer and on virtax. Two attacks still work | [evidence/attacks](evidence/attacks/README.md) |
| Ten wishes built, then moved to a new release | In containers, by scripts. **6 of 10 moved, our target was 9** | [evidence/first-test-2](evidence/first-test-2/RESULT.md) |
| A wish in Pixelfed survives a real update | In a fork on virtax, twice, by scripts. Nobody was moved | [experiments/pixelfed](experiments/pixelfed/vm/README.md) |
| A rule for idle forks, against always keeping and always deleting them | A calculation with invented clicks, not a measurement. It also says where the rule loses | [evidence/smart-forks](evidence/smart-forks/README.md) |
| A whole update: copy, test, switch, and one version that fails | Only on fakes so far. The switch alone also ran on virtax | [golden path 2](apps/control/tests/golden_2) |

**Not finished:** the pages for making a wish, the connection to a real AI in our server, sharing a version, and a whole update on virtax.
[docs/KNOWN.md](docs/KNOWN.md) has every limit that we know.

## What makes this hard

**Nobody has reviewed the code.** An AI wrote it, so we treat every version as hostile. It gets a machine of its own, no way to the
internet, and no key to anything. What it says about itself is only a claim.

**Every person may want something else.** Starting the whole app for each of them takes too long and needs too much memory. A fork of
a running machine starts warm and shares the memory that it doesn't change.

**The app goes on changing.** A new release can break a version, or quietly drop what somebody added. So we want to know before
anybody is moved. A copy of the live system gets the new release, each wish is brought along or built again, and its check runs there. If
it fails, that person keeps the old version where that is safe, and otherwise gets the normal app.

## What virtax does here

A *point* is a snapshot of a running machine, with its memory and disk. A *fork* is a new machine that goes on from that moment.

| We need | We use | Where |
|---|---|---|
| A version that starts warm, one for each person | Points and forks | [`points.rs`](crates/adapters/virtax/src/points.rs), [`lifecycle.rs`](crates/fleet/src/machines/lifecycle.rs) |
| Idle people who cost little | Hibernate and wake. An idle fork sleeps when its memory has cost as much as waking it: after 7 minutes, with the numbers that we have | [`policy`](crates/fleet/src/policy/mod.rs) |
| Versions that can't reach each other or the internet | A network for each fork, and `Egress::Nothing` | [`machines.rs`](crates/adapters/virtax/src/machines.rs) |
| To know which machine is asking for data | A host service that asks virtax `WhoIs` for every connection | [`apps/doorman`](apps/doorman/src/whois.rs) |
| To try an update on real data | A point of the database's machine, taken while people work | [`copy`](crates/updates/src/copy/mod.rs) |

A container needs less memory than a fork. We use forks because each one has a kernel and a network of its own, and because a running
system can be copied together with its memory.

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

When Ana opens a page:

1. The router finds out who is asking and which version they use. It starts or wakes Ana's fork if it has to.
2. It signs a pass for this one page. The pass names the person, the version and the machine, and runs out after 60 seconds at the latest.
3. It sends the request to the fork, together with the pass.
4. The app in the fork needs data. It can reach only the doorman, a small program of ours on the server.
5. The doorman doesn't believe what the caller says about itself. It asks virtax which machine is calling, and tells `control`.
6. `control` answers only if the machine, the person and the pass belong together, and only with data that Ana may see. The page goes
   back to the browser, into a closed frame with an address of its own.

So a hostile version has Ana's page and Ana's rights while Ana uses it, and nothing of Ben's.

virtax, the database, the AI and the clock each sit behind an interface with a real side and a fake one. That way the decisions and the
whole paths can be tested on any computer without keys. A fake can't show that forks are kept apart, so everything about isolation
has to run on virtax too.

More: [architecture](docs/ARCHITECTURE.md), [what we set out to build](SPEC.md), [one text for each part](docs/specs).

## Attacks

[evidence/attacks](evidence/attacks/README.md) lists every attack with its defence on and off, and the ones that still work.

## A real app: Pixelfed

The school app is ours, so it could be made to fit. [Pixelfed](https://github.com/pixelfed/pixelfed) is a photo app that others wrote.
We took one wish, "Turn my profile into a shop window for my bakery, with pickup times", and one real update, from v0.15.2 to
v0.16.0-beta1.

| The wish on the old release | After the plain update | After the update with the wish |
|---|---|---|
| ![The bakery's profile, with a panel "Pickup" and three days](experiments/pixelfed/wish/pictures/old-version.jpg) | ![The same profile in the new design, without pickup times](experiments/pixelfed/wish/pictures/plain-new-release.jpg) | ![The new design, with a panel "Pickup" and the same three days](experiments/pixelfed/wish/pictures/updated.jpg) |

The plain update drops the pickup times from the page. A plain `git merge` doesn't save them either: it stops at six conflicts, and then
loses the panel, the form and the saving [without any conflict](experiments/pixelfed/wish/merge/README.md). With the wish built again for the new release, the
times that the baker had saved before are still there. The pictures are from [containers](experiments/pixelfed/wish/README.md). On
virtax, the running Pixelfed was forked, updated in the fork and checked from outside, twice, with
[the same result](experiments/pixelfed/vm/README.md).

This is one wish and one update. Scripts and coding agents did it, not our product: nobody was moved to the new version, and the wish had been
built again before the fork was made. Pixelfed's data doesn't go through our data rules either, so the attacks above say nothing about it.

## Try it

Everything here runs on Linux. We used it on our own computer and have not tried it on a fresh one yet.

**The school app alone.** Needs Docker and Python 3. The first build downloads images.

```bash
guests/class-app/test --serve
```

Open the address that it prints and choose one of ten invented people. This is the app without any versions: a small stand-in answers in
place of our router and data rules. Enter ends it and removes its containers.

**Our server without virtax.** Needs Rust; `rust-toolchain.toml` names the version.

```bash
cargo run -p control --features offline -- apps/control/profiles/offline.json
```

Open `http://app.localhost:8080`. Plain `localhost:8080` answers 404, because each kind of page has an address of its own. You can sign in as one of
the invented people and see our page with the closed frame. Everything behind it is a fake, so the frame says only "The offline app".

The teacher Mira Lumen is the owner there. "My wishes" leads to "The map" and to "Updates". Type `offline-2` there and press "Begin": the real
update runs on fake machines, and afterwards the frame says "The offline app, release 2". No wish can be made offline, so the map has only the main app.

**The tests.** The first command needs nothing else, the second one needs Docker.

```bash
cargo test
evidence/attacks/run.sh
```

`cargo test` leaves a `target/debug/control` with the fakes in it, because the tests need them. Build it again with `cargo build -p control` before
you look at the program.

**On real virtax.** [infra](infra/README.md) puts virtax into a VM on a Linux computer with KVM and about 11 GiB of free memory. With that VM
running:

```bash
apps/control/tests/golden_3/live.sh         # a hostile version asks for somebody else's data
apps/control/tests/live-start.sh control    # the server itself, with a person in a real browser
```

Each took one to two minutes here. They write everything they say into [evidence/golden-3](evidence/golden-3/README.md), which also says what
the second one needs.

## Known limits

- A passed check shows that the app does what the AI understood, not what the person meant. In our test, two judges found something
  wrong in 6 of 9 wishes that had passed.
- A container needs less memory than a fork.
- Our virtax server runs in a VM on a desktop PC, so we publish no speed from it yet.

All of them are in [docs/KNOWN.md](docs/KNOWN.md).

## How we worked

Coding agents wrote most of this, led by people who set the goals and took the open decisions. An agent that is not the author reads each
part before it goes in. We know of no person who has read all of it. The rules
that the agents follow are in [CLAUDE.md](CLAUDE.md). That file and the ones in `docs/` were adapted from working rules that existed before the
event. No code was brought in.

## Licences

The licence of our own code is not decided yet.

Our changes to Pixelfed, in [`experiments/pixelfed/wish`](experiments/pixelfed/wish), are under its licence, the
[AGPL-3.0](experiments/pixelfed/wish/AGPL-3.0.txt). We have no connection to the Pixelfed project, and they have not looked at or approved
any of this. All people, messages and photos in the examples are invented.
