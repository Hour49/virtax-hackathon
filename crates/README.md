# The crates

The libraries of the product. The programs that use them are in [apps](../apps/README.md).

```text
 apps         control, doorman, demo, bench                   start things and connect them
   |
 adapters     virtax, postgres, sqlite, llm                   talk to the outside world
   |
 features     fleet, access, wishes, checks, updates, sharing one job each, and none knows another
   |
 core         types, rules, interfaces                        no input and no output at all
```

Each layer uses only what stands below it. [layers](layers/src/lib.rs) is a test that fails if a crate uses something that it may not. Why it is built like this: [the architecture](../docs/ARCHITECTURE.md#layers).

| Crate | Its job | Start reading | Text |
|---|---|---|---|
| [core](core) | Types, rules and the interfaces ("ports") to everything outside | [ports](core/src/ports) | [ports](../docs/ARCHITECTURE.md#ports) |
| [fleet](fleet) | Starts, copies, sleeps, wakes and removes machines, and tidies up after a crash | [lifecycle.rs](fleet/src/machines/lifecycle.rs) | [spec 01](../docs/specs/01-fleet.md) |
| [access](access) | Who may read or change what: the signed pass and the checks of each request | [service.rs](access/src/service.rs) | [spec 02](../docs/specs/02-data-service.md) |
| [wishes](wishes) | From a sentence to a version that somebody has tried and kept | [build](wishes/src/build) | [spec 04](../docs/specs/04-wish-builder.md) |
| [checks](checks) | Runs the test of a wish against a version, from outside of its machine | [README](checks/README.md) | [the format](../contracts/check/README.md) |
| [updates](updates) | Copies the live system, moves each wish to the new app, compares, and switches everybody | [compare/step.rs](updates/src/compare/step.rs), [switch](updates/src/switch/mod.rs) | [spec 05](../docs/specs/05-update-tester.md) |
| [sharing](sharing) | Others use a change, each in a machine of their own. Its rules for one machine for several people are not in use | [opening.rs](sharing/src/opening.rs) | [spec 13](../docs/specs/13-shared-branch.md) |
| [pages](pages) | Reads a web page that nobody trusts | [README](pages/README.md) | |
| [steps](steps) | Finds the link, field or form that a step of a test means | [README](steps/README.md) | |
| [adapters/virtax](adapters/virtax) | **The only code that talks to virtax** for machines, networks, disks and snapshots | [machines.rs](adapters/virtax/src/machines.rs), [points.rs](adapters/virtax/src/points.rs) | |
| [adapters/postgres](adapters/postgres) | The live database, and the one transaction that decides a switch | [lib.rs](adapters/postgres/src/lib.rs) | |
| [adapters/sqlite](adapters/sqlite) | The ledger: machines, versions, updates and what we were about to do | [lib.rs](adapters/sqlite/src/lib.rs) | |
| [adapters/llm](adapters/llm) | The AI: time limit, stored answers, costs and a cap | [lib.rs](adapters/llm/src/lib.rs) | |
| [testkit](testkit) | A fake for each interface, and tests that the real part and the fake both have to pass | [README](testkit/README.md) | |

In Cargo their names begin with `yours-`: `cargo test -p yours-updates`.

**Next:** [the specs](../docs/README.md#one-text-for-each-part), or [what really ran](../evidence/README.md).
