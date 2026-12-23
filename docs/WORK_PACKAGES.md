# Work packages

How about 10 agents work at the same time without waiting for each other or breaking each other's work. [ROADMAP.md](ROADMAP.md) has the dates and gates.

## Rules that make it work

1. **One package, one agent, one branch, one worktree.** The agent changes only the paths its package owns.
2. **Contracts first.** Wave 0 merges the types, ports, fakes and formats. After that, nobody needs another package's code, only its contract.
3. **A contract change is its own small PR,** made by the integrator and announced to every package that uses it.
4. **Shared files belong to the integrator:** root `Cargo.toml`, `Cargo.lock`, `crates/core`, `apps/control/src/wiring.rs`, CI, `docs/HANDOFF.md`. Others write what they need in their PR.
5. **Features add files.** Workspace members use `crates/*`, every feature brings its own routes file, and wiring is one line that the integrator adds.
6. **Everything is built on fakes first.** Only packages marked **live** need virtax.

## Roles

| Role | How many | Does |
|---|---|---|
| **Integrator** | 1 | Contracts, wiring, merging one PR at a time, keeps main green |
| **Live operator** | 1 | Owns the virtax server, runs the live tests, hands out live time |
| **Builders** | up to 8 | One package each, then the next free one |

## Research first: one agent for each spec (24 December)

Before a part is built, one agent looks for the best known way to do it, in open-source projects and research papers. We learn from the ideas and write the code ourselves. We don't copy code.

| ID | Spec | Questions to answer |
|---|---|---|
| **R-1** | 01 Fleet | How do others start, sleep and clean up many small VMs? Keep-alive rules, warm pools, recovery after a crash |
| **R-2** | 02 Data service | Signed short-lived passes, workload identity, permission libraries, checking a version number with every save |
| **R-3** | 03 Router | Rust proxy libraries, session handling, browser protection for untrusted pages |
| **R-4** | 04 Wish builder | How coding agents make, apply and repair patches, how to test AI-written checks, browser test formats |
| **R-5** | 05 Update tester | Comparing two versions of a web app, removing noise, semantic merge conflicts, database changes with old and new code |
| **R-6** | 06 Sharing | Finding equivalent changes, safe sharing between users, review and approval flows |
| **R-7** | 07 Class app | A small PHP base, accessible page parts, realistic test data |
| **R-8** | 08 Pixelfed | Existing one-VM setups, known update problems, how others keep changes on top of it |
| **R-9** | 09 Evidence | How comparable papers measure memory, start time, faults and attacks |

- **Owns:** `docs/research/<number>-<name>.md`, at most two pages. The text of the spec changes only through the integrator.
- **Each result says:** the three best approaches with links, what the best known one is, **which ideas we take and how our own version works**, any normal library worth adding as a dependency, and what should change in our spec.
- **Order:** R-1, R-2, R-4 and R-5 finish before the contracts in W0-2 and W0-3 are merged, because they can change them. The others finish before their first wave 1 package starts.
- Research may not grow. When the questions are answered, it stops.

## Wave 0: contracts and risky questions (24 December)

| ID | Package | Owns | Needs | Done when |
|---|---|---|---|---|
| **W0-1** | Workspace, lints, CI, layer test | root files, `.github/` | | CI is green on an empty workspace, and the layer test fails on a forbidden dependency |
| **W0-2** | Core types, ports, errors, operation runner | `crates/core` | W0-1 | Everything in ARCHITECTURE "Ports" compiles, and the runner can stop after any step |
| **W0-3** | Formats: class app API, check document, pass, journey | `contracts/` | | Schemas with valid and invalid examples |
| **W0-4** | Fakes for every port, port test suites | `crates/testkit` | W0-2 | Each suite passes on its fake |
| **W0-5** | virtax in a nested VM **(live)** | `infra/` | | A machine is forked, put to sleep and woken by hand. The steps are written down |
| **W0-6** | Ten wishes and at least 20 planted faults, written in words | `evidence/plans/` | | Merged before anyone builds against them |
| **W0-7** | Class app, release 1 | `guests/class-app` | W0-3 | All pages work with a small stub server |
| **W0-8** | Pixelfed v0.15.2 runs with invented data, and the plain update is tried | `guests/pixelfed` | | We know how it starts, how much memory it needs and how long the update takes |

W0-1, W0-5, W0-6 and W0-8 start at once, next to the research. W0-3 is written at the same time and merged once R-1, R-2, R-4 and R-5 are in. W0-7 follows W0-3. W0-2 and W0-4 follow W0-1.

## Wave 1: the parts, on fakes (24 to 26 December)

All of these can run **at the same time** once wave 0 is merged. Each one also needs the research result for its spec.

| ID | Package | Owns | Needs | Spec |
|---|---|---|---|---|
| **W1-1** | virtax adapter **(live)** | `crates/adapters/virtax` | W0-4, W0-5 | 01 |
| **W1-2** | Making, sleeping, waking and removing forks | `crates/fleet` | W0-4 | 01 |
| **W1-3** | Ledger on SQLite | `crates/adapters/sqlite` | W0-4 | Architecture |
| **W1-4** | Doorman **(live)** | `apps/doorman` | W0-2, W0-5 | 02 |
| **W1-5** | Pass and access decision | `crates/access` | W0-4 | 02 |
| **W1-6** | Live database, class app contract `v1`, extras | `crates/adapters/postgres` | W0-3, W0-4 | 02 |
| **W1-7** | Router, sessions, browser protection | `apps/control/src/router/` | W0-4 | 03 |
| **W1-8** | Check runner | `crates/checks` | W0-3 | 04 |
| **W1-9** | AI client: cache, cost ledger, cap | `crates/adapters/llm` | W0-4 | 04 |
| **W1-10** | Page comparison: cleaning, noise, four-way rule | `crates/updates/src/compare/` | W0-3, W0-6 | 05 |
| **W1-11** | Update decisions and state machine | `crates/updates/src/plan/` | W0-4 | 05 |
| **W1-12** | Class app, release 2, by someone who did not write the wishes | `guests/class-app-v2` | W0-7 | 07 |
| **W1-13** | Measurement tool, E1 and E2 **(live)** | `apps/bench` | W0-5 | 09 |
| **W1-14** | One Pixelfed wish, before and after the update | `guests/pixelfed` | W0-8 | 08 |

**First tests:** W1-4 answers "can two forks be told apart", W1-13 the memory question, W1-14 the Pixelfed question. The question about surviving wishes needs W1-8, W1-9 and W1-12, and is run as **W1-15** in `evidence/first-test-2/`.

If there are fewer agents than packages, start with those that others need: W1-1, W1-2, W1-4, W1-5, W1-6, W1-7, W1-8, W1-9, W1-10, W1-14.

## Wave 2: whole paths (26 to 30 December)

| ID | Package | Owns | Needs |
|---|---|---|---|
| **W2-1** | One request from browser to data, on virtax: **M1** **(live)** | `apps/control/tests/golden_3` | W1-1 to W1-7 |
| **W2-2** | The hostile version and all attacks **(live)** | `guests/hostile`, `evidence/attacks` | W2-1 |
| **W2-3** | Wish flow: sort, build, check, try, accept: **golden path 1** | `crates/wishes` | W1-2, W1-8, W1-9 |
| **W2-4** | Pages: my version, try a wish | `apps/control/src/manage/wishes/` | W0-4 |
| **W2-5** | Copy of the live system: pause, point, test worlds **(live)** | `crates/updates/src/copy/` | W1-1, W1-6 |
| **W2-6** | Rebuild a version: merge, then AI, three tries | `crates/updates/src/rebuild/` | W1-8, W1-9 |
| **W2-7** | Switch, epochs, way back | `crates/updates/src/switch/` | W1-3, W1-6, W1-11 |
| **W2-8** | Database changes and contract `v2` of the class app | `crates/adapters/postgres/src/v2/` | W1-6, W1-12 |
| **W2-9** | The live map | `apps/control/src/manage/map/` | W0-4 |
| **W2-10** | Recovery at start, crash tests for forks | `crates/fleet/src/recover/` | W1-2, W1-3 |

Then **W2-11**: the whole update on the class app, **golden path 2** (live). It needs W2-5 to W2-8.

## Wave 3: sharing and proof (29 December to 1 January)

| ID | Package | Owns | Needs |
|---|---|---|---|
| **W3-1** | Sharing: matching by hand, factory, approval | `crates/sharing` | W2-3 |
| **W3-2** | Pages: approvals, update results | `apps/control/src/manage/owner/` | W0-4 |
| **W3-3** | Smart forks, simple rule and limits | `crates/fleet/src/policy/` | W1-2 |
| **W3-4** | Planted faults, measured | `evidence/faults` | W2-11 |
| **W3-5** | Crash tests for the switch **(live)** | `evidence/crashes` | W2-11 |
| **W3-6** | E1 to E6, final numbers **(live, alone on the server)** | `evidence/results` | W2-11 |
| **W3-7** | README and known limits | `README.md`, `docs/KNOWN.md` | W2-2 |
| **W3-8** | Video | outside the repo | W2-11, W3-1 |
| **W3-9** | Check before publishing: history, secrets, private names, licences | | |

W3-2 and W3-3 only need fakes, so they can start as soon as an agent is free.

## Three things that limit ten agents

| Bottleneck | What we do |
|---|---|
| **Merging.** One PR at a time, each with green CI | CI stays under 5 minutes. PRs are small. The integrator only merges and does no feature work |
| **The virtax server.** Measurements need it alone | Tests use their own label and clean up only what carries it, so several can run at once. Measurements get booked times |
| **Memory and processors.** Ten Rust builds freeze one computer | Spread agents over the team's computers, at most 3 builds at a time on each, with a memory limit |

More agents than free packages does not help. Extra agents review risky PRs (`access`, `updates`, `doorman`, anything that deletes).

## Brief for an agent

```text
Package: <ID and name>. Spec: docs/specs/<file>, section <x>.
Read first: CLAUDE.md, docs/ENGINEERING.md, docs/ARCHITECTURE.md, the spec, and its result in docs/research/.
You own: <paths>. Change nothing else. If you need a contract change, stop and ask the integrator.
Works against: <ports or formats>. Use the fakes.
Done when: <the checkboxes of the spec that belong to this package>, CI is green.
Report: the PR, what you ran with its result, what you did not run, new limits for docs/KNOWN.md.
```
