# Work packages

How many agents, from several people, work at the same time without waiting for each other or breaking each other's work. [ROADMAP.md](ROADMAP.md) has the dates and gates. Every package is one GitHub issue.

**This was our plan.** We keep it because the numbers of its packages (W0-1 to W3-10) also stand in our code and our tests. What works today is in the
[README](../README.md), and what doesn't is in [KNOWN.md](KNOWN.md).

## Rules that make it work

1. **One package, one agent, one branch, one worktree.** The agent changes only the paths its package owns.
2. **Claim before you start.** Assign the issue to yourself, or comment on it. An issue that has an owner is taken.
3. **A package starts when everything under "Needs" is merged,** not when a whole wave is finished.
4. **Contracts first.** W0-1 to W0-4 merge the crates, types, ports, formats and fakes. After that, most packages need only those.
5. **A contract change is its own small PR,** made by the integrator and announced in the issues that use it.
6. **Shared files belong to the integrator:** every `Cargo.toml` and `Cargo.lock`, every `lib.rs` and `mod.rs`, `crates/core`, `apps/control/src/wiring.rs`, CI. W0-1 creates all crates and modules as empty files, so that builders rarely need to touch these. Others write what they need in their PR.
7. **Everything is built on fakes first.** Only packages marked **live** need virtax.

## Roles

| Role | How many | Does |
|---|---|---|
| **Integrator** | 1 | Contracts, wiring, merging one PR at a time, keeps main green |
| **Live operator** | 1 | Owns the virtax server, books the time on it, runs the live tests |
| **Builders** | up to 8 | One package each, then the next free one |
| **Reviewers** | as needed | A second reader, from another AI provider, for `access`, `updates`, `doorman` and anything that deletes |

**Size** is a guess for planning, with review and fixes: **S** a quarter of a day, **M** half a day, **L** a day.

## Research first (done 23 and 24 December)

For each spec, one agent looked for the best known way to do it, in open-source projects and papers. The results are in [research/](research/). We take the ideas and write the code ourselves. We don't copy code. Read the result for your spec before you start.

## Wave 0: contracts and risky questions

| ID | Package | Owns | Needs | Size | Done when |
|---|---|---|---|---|---|
| **W0-1** | Workspace with every crate and module, lints, CI, layer test | root files, `.github/`, all `Cargo.toml`, `lib.rs`, `mod.rs` | none | S | CI is green, and the layer test fails on a forbidden dependency |
| **W0-2** | Core types, ports, errors, operation runner | `crates/core` | W0-1, W0-3 | M | Everything in ARCHITECTURE "Ports" compiles, and the runner can stop after any step |
| **W0-3** | Formats: class app API, save, check document, code change, pass, journey, release | `contracts/` | none | M | Schemas with valid and invalid examples |
| **W0-4** | Fakes for every port, port test suites | `crates/testkit` | W0-2 | M | Each suite passes on its fake |
| **W0-5** | virtax in a nested VM **(live)** | `infra/` | none | M | A machine is forked, put to sleep and woken by hand. Machine sizes and the overcommit ratio are chosen. The steps are written down, also the registry for the doorman's image and "sleep all, change, wake all" |
| **W0-6** | Ten wishes, at least 20 planted faults and 20 harmless changes, written in words | `evidence/plans/` | none | S | Merged before anyone builds against them |
| **W0-7** | Class app, release 1 | `guests/class-app` | W0-3 | M | All pages work with a small stub server |
| **W0-8** | Pixelfed v0.15.2 runs with invented data, and the plain update is tried | `experiments/pixelfed/base` | none | M | We know how it starts, how much memory it needs and how long the update takes |
| **W0-9** | Quick live answers, throwaway code **(live)** | `spikes/live/` | W0-5, W0-7 | M | Answered: does a host service tell two forks apart? Can it reach `control`, and `control` a VM? Can a Postgres VM be captured and forked while it is saving, and how long is the pause? How many forks start, and what memory does each use after real requests? |
| **W0-10** | Class app, release 2, by someone who did not write the wishes | `guests/class-app-v2` | W0-6, W0-7 | M | All pages work, and the four changes in spec 07 are in |
| **W0-11** | Do wishes survive? Throwaway script, without virtax | `evidence/first-test-2/` | W0-6, W0-10 | M | Ten wishes built on release 1 and moved to release 2. All ten results are published. Also: how many code changes fail to apply, and how often two builds of one wish pass each other's check |

**First tests:** W0-9 is first test 1 (gates G1 and G2), W0-11 is first test 2 (G3), W1-14 is first test 3 (G4).

## Wave 1: the parts, on fakes

| ID | Package | Owns | Needs | Size | Spec |
|---|---|---|---|---|---|
| **W1-1** | virtax adapter **(live)** | `crates/adapters/virtax` | W0-4, W0-5 | L | 01 |
| **W1-2** | Making, leasing, sleeping, waking and removing forks. Room | `crates/fleet/src/machines/` | W0-4 | L | 01 |
| **W1-3** | Ledger on SQLite | `crates/adapters/sqlite` | W0-4 | M | Architecture |
| **W1-4** | Doorman **(live)** | `apps/doorman` | W0-2, W0-9 | M | 02 |
| **W1-5** | Pass and access decision | `crates/access` | W0-4 | M | 02 |
| **W1-6** | Live database: save transaction, gate, access row, extras, contract `v1` | `crates/adapters/postgres/src/v1/` | W0-4 | L | 02 |
| **W1-7** | Router: sessions, random addresses, choice of version, the gate, headers | `apps/control/src/router/` | W0-4 | L | 03 |
| **W1-8** | Check runner | `crates/checks`, `crates/pages`, `crates/steps` | W0-4 | M | 04 |
| **W1-9** | AI client: cache, cost ledger, cap | `crates/adapters/llm` | W0-4 | M | 04 |
| **W1-10** | Page and operation comparison, noise, four-way rule | `crates/updates/src/compare/` | W0-4, W0-6 | L | 05 |
| **W1-11** | Update decisions and state machine | `crates/updates/src/plan/` | W0-4 | M | 05 |
| **W1-12** | The `control` program: start, settings, both web addresses, data endpoint for the doorman, background work | `apps/control/src/main.rs`, `apps/control/src/shell/` | W0-4 | M | Architecture |
| **W1-13** | Measurement tool, E1 and E2 **(live)** | `apps/bench/src/machines/` | W0-4, W0-9 | M | 09 |
| **W1-14** | One Pixelfed wish, before and after the update | `experiments/pixelfed/wish` | W0-8 | L | 08 |
| **W1-15** | Apply code changes: one matching place, all or nothing | `crates/wishes/src/change/` | W0-4 | S | 04 |
| **W1-16** | Our page around the app: sign-in, frame, trial bar. Every way out of the browser, tested in Chromium and Firefox | `apps/control/src/frame/`, `evidence/browser` | W0-4 | M | 03 |

**If there are fewer agents than packages,** take them in this order: W1-6, W1-2, W1-12, W1-7, W1-5, W1-1, W1-4, W1-16, W1-10, W1-8, W1-15, W1-9, W1-3, W1-11, W1-14, W1-13.

## Wave 2: whole paths

| ID | Package | Owns | Needs | Size |
|---|---|---|---|---|
| **W2-1** | One request from browser to data, on virtax: **M1, golden path 3 (live)**. Brings a very small hostile guest | `apps/control/tests/golden_3/`, `guests/hostile/minimal` | W0-7, W1-1, W1-2, W1-3, W1-4, W1-5, W1-6, W1-7, W1-12, W1-16 | L |
| **W2-2** | All attacks, each with its defence on and off **(live)** | `guests/hostile/full`, `evidence/attacks` | W2-1 | L |
| **W2-3** | Wish, first half: sort, ask the AI, test the check, apply, repair | `crates/wishes/src/build/` | W1-8, W1-9, W1-15 | L |
| **W2-4** | Pages: my version, try a wish | `apps/control/src/manage/wishes/` | W1-12 | M |
| **W2-5** | Copy of the live system: gate, point, test worlds, and the point with the test school that every release needs. Crash tests for the copy. E3 **(live)** | `crates/updates/src/copy/` | W1-1, W1-6 | L |
| **W2-6** | Rebuild a version: merge, then AI, three tries | `crates/updates/src/rebuild/` | W2-3 | M |
| **W2-7** | Switch and way back, with crash tests after every step | `crates/updates/src/switch/` | W1-3, W1-6, W1-7, W1-11 | L |
| **W2-8** | Database changes and contract `v2`, list of renamed operations | `crates/adapters/postgres/src/v2/` | W0-10, W1-6 | M |
| **W2-9** | The live map | `apps/control/src/manage/map/` | W1-12 | S |
| **W2-10** | Recovery at start, crash tests for making and removing forks | `crates/fleet/src/recover/` | W1-2, W1-3 | M |
| **W2-12** | Wish, second half: clean point, trial, yes or no. **Golden path 1,** offline and live, with crash tests | `crates/wishes/src/accept/`, `apps/control/tests/golden_1/` | W1-2, W1-5, W1-6, W1-7, W2-3, W2-4 | L |
| **W2-13** | Comparing real pages: A against A2, then all four **(live)** | `evidence/compare/` | W0-10, W1-8, W1-10, W2-1 | M |
| **W2-14** | The whole update, offline: **golden path 2** | `crates/updates/src/run/`, `apps/control/tests/golden_2/` | W1-10, W1-11, W2-5, W2-6, W2-7, W2-8 | M |
| **W2-11** | The whole update on virtax, one version failing on purpose: **golden path 2 (live)** | `evidence/golden-2/` | W2-1, W2-12, W2-13, W2-14 | M |
| **W2-15** | Real sides for the tests of an update: old version mixed with the new app, records of real people, releases (#108) | `crates/updates/src/old_version/`, `crates/updates/src/records/`, `apps/control/src/wiring/releases.rs` | W2-12, W2-14 | M |
| **W2-16** | One person's saves must not make somebody else's list unreadable (#111, found by W2-2) | `crates/adapters/postgres/src/v1/`, the same rules in `crates/testkit/` | W2-8 | S |
| **W2-17** | The owner starts an update, and it goes on by itself (#117) | `apps/control/src/updates/`, the owner's page in `apps/control/src/manage/` | W2-14, W2-15, W1-12 | M |
| **W2-18** | Owner's checks and `release.json` for both releases of the class app (#124) | `releases/` | W2-15 | S |

## Wave 3: sharing and proof

Packages for the three golden paths always go first. W3-1 and W3-3 start when no golden path package is free.

| ID | Package | Owns | Needs | Size |
|---|---|---|---|---|
| **W3-1** | Sharing: matching, factory, marker test, approval, joining | `crates/sharing` | W2-12 | L |
| **W3-2** | Pages: approvals, update results side by side | `apps/control/src/manage/owner/` | W1-12 | M |
| **W3-3** | Smart forks: simple rule. E5 on recorded clicks | `crates/fleet/src/policy/`, `apps/bench/src/policy/` | W1-2 | M |
| **W3-4** | Planted faults, measured | `evidence/faults` | W2-11 | M |
| **W3-5** | Crash tests for the switch **(live)** | `evidence/crashes` | W2-11 | M |
| **W3-6** | Wishes through the update: E4 and E6 | `apps/bench/src/wishes/` | W2-14 | M |
| **W3-7** | Final numbers **(live, alone on the server)** | `evidence/results` | W1-13, W2-5, W2-11, W3-3, W3-6 | M |
| **W3-8** | README and known limits. Drafted early, finished on the final numbers | `README.md`, `docs/KNOWN.md` | W2-2, W3-4, W3-5, W3-7 | M |
| **W3-9** | Video. Script early, recorded on the final version | outside the repo | W2-11, W3-1, W3-2, W3-7 | M |
| **W3-10** | Check before publishing: history, secrets, private names, licences, every number has its file. Then make the repo public and hand in. **A named person does this** | nothing | W3-8, W3-9 | S |

## Things that limit us

| Bottleneck | What we do |
|---|---|
| **Merging.** One PR at a time, each with green CI | CI stays under 5 minutes. PRs are small. The integrator only merges and does no feature work |
| **The virtax server.** There is one, and it decides whether we finish. With our guessed sizes, one live package at a time takes about 10 days, two at a time about 7 | Live packages do all they can on fakes and use the server only to run. **At least two must be able to work on it at once.** Time on it is booked in the board issue. Three kinds of booking: *shared* (tests with their own label that clean up only what carries it), *alone* (measurements, tests that break things), *stop all* (a new doorman or setting) |
| **The doorman.** A new one stops every machine | It is finished with W1-4 and then frozen |
| **Memory and processors.** Ten Rust builds freeze one computer | At most 3 builds at a time on each computer, with a memory limit |

More agents than free packages does not help. Extra agents review.

## Brief for an agent

```text
Package: <ID and name>. Spec: docs/specs/<file>.
Read first: CLAUDE.md, docs/ENGINEERING.md, docs/ARCHITECTURE.md, the spec, and its result in docs/research/.
You own: <paths>. Change nothing else. If you need a contract change, stop and ask the integrator in the issue.
Works against: <ports or formats>. Use the fakes.
Done when: <the checkboxes of the spec that belong to this package>, CI is green.
Report: the PR, what you ran with its result, what you did not run, new limits for docs/KNOWN.md.
```
