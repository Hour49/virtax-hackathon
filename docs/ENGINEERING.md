# Engineering standards

[CLAUDE.md](../CLAUDE.md) holds the rules everyone loads. This file adds the details and says **which machine check enforces each one**. A rule without a check is only a wish.

## Code

| Standard | Enforced by |
|---|---|
| Layers point down only, features never import each other | Test on `cargo metadata` |
| No `unsafe` in our crates | `unsafe_code = "forbid"` |
| No `unwrap`, `expect`, `panic!`, `todo!` or unchecked indexing outside tests | Clippy, denied |
| Functions stay small: at most 60 lines and 6 arguments | Clippy limits in `clippy.toml` |
| Every error is a typed enum with a reason. `anyhow` only in `apps/` | Layer test |
| IDs are their own types: a `PersonId` cannot be used as a `MachineId` | The compiler |
| A `match` on our own enums lists every case, with no `_` | Clippy `wildcard_enum_match_arm` |
| Secrets sit in a type that prints `[hidden]` | Unit test on that type |

**Make wrong states impossible to write.** A private machine without a person must not compile:

```rust
pub enum Serves {
    Everyone,
    Shared { version: VersionId },
    Private { version: VersionId, person: PersonId },
}
```

**Separate deciding from doing.** A decision is a plain function: facts in, answer out. The code around it gathers the facts and carries out the answer.

```rust
pub fn after_update(result: &CheckResult, old: OldVersionSafety, tries: Tries) -> NextStep
```

**Comments say why, not what.** Every public type in `core` has one line that explains it.

## Learn first, then write our own

- Before a new part, read its file in `docs/research/`. It holds the best ideas from open-source projects and papers.
- **We don't copy code.** We take the idea and write the code ourselves. No pasted files or functions, and no line-by-line translation into Rust.
- Normal libraries, such as tokio or the virtax crate, are added as dependencies. A library must be alive, have a licence we can use, and pass `cargo deny`. The PR says why we chose it.

## Tests

| Kind | What it covers | Where | When |
|---|---|---|---|
| Rule tests | Every decision in `core` and the features, with a table of cases | Next to the code | Every PR |
| Property tests | Rules that must hold for any input, such as "a stale epoch never writes" | `core` | Every PR |
| Port tests | One suite run on the fake **and** on the real adapter | `testkit` | Fake: every PR. Real: live run |
| Golden paths | The three paths in CLAUDE.md, through HTTP, on fakes | `apps/control/tests` | Every PR |
| Crash tests | Stop after every step of an operation, restart, check the result | `apps/control/tests` | Every PR |
| Script tests | The tools around the product: evidence, contracts, the VM's scripts, the stand-in of the class app | `scripts-test/run`. `scripts-test/run --list` says for each file how it is run, or why not and by whom. It finds them by their file names, and by a script `test` in a `package.json`: a test with another name, such as `live.sh`, is not noticed | Every PR |
| Live tests | Isolation, forks, sleep, memory, time | `apps/bench`, marked `#[ignore]` | By hand, result written down |

- **Switch-off tests:** each safety rule has a test that turns the rule off and shows the attack then works. Otherwise we don't know that the test tests anything.
- **Crash tests use no timing.** The operation runner has a hook after each step, and the test stops there.
- **A flaky test is a bug.** No automatic repeats.

## CI

Every PR runs twelve jobs side by side, with a target of under 5 minutes:

| Job | Runs |
|---|---|
| `check` | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo deny check` (licences and known security problems) |
| `test` | `cargo test` |
| `secrets` | A scan of the whole history for secrets |
| `postgres` | The database tests on real Postgres |
| `live-profile` | Loading the school, golden path 3 as a rehearsal, and the live database, with containers in place of virtax |
| `contracts` | The formats and their examples |
| `infra` | The virtax scripts, with a fake `vx` |
| `scripts` | `scripts-test/run`: every test that is not Rust and needs no Docker, also those of `contracts` and `infra` |
| `release-checks` | The owner's checks of both releases, on the real app in containers |
| `class-app` | Both releases of the class app, in a browser |
| `team-app` | Both releases of the second app, and people who use it over HTTP |
| `hostile-guest` | The hostile pages, and the attacks on virtax as a rehearsal in containers |

The Rust version is pinned in `rust-toolchain.toml`, and `Cargo.lock` is committed. The first Rust PR brings all of this.

## Changes

- **Contracts first.** Before two people work on both sides of a port or an API, its types and its fake are merged. After that they work without waiting for each other.
- **Small PRs:** one behaviour each, about 400 changed lines at most, without generated files.
- **A PR says** why, what changed, what ran and with which result, and what was not run.
- **Risky code gets a second reader:** `access`, `updates`, `doorman`, and anything that deletes.
- **A decision that is hard to undo** gets a row in the decisions table of [ARCHITECTURE.md](ARCHITECTURE.md).

## Definition of done

1. The behaviour in the spec works, and a test shows it.
2. Failure cases are handled and tested, not only the good case.
3. Everything it creates is cleaned up, also after a crash.
4. CI is green on the updated branch.
5. If it depends on virtax, a live run is recorded, or the PR says "done offline".
6. `docs/KNOWN.md` lists any new limit.
