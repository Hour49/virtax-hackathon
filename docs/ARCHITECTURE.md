# Architecture

How the code is organised and why. [SPEC.md](../SPEC.md) says what we build. The files in [specs/](specs/) describe each part in detail. Facts about virtax link to its docs. What our own runs confirmed is in [spikes/live](../spikes/live/README.md), [infra](../infra/README.md) and [the attacks](../evidence/attacks/README.md).

## The idea in one picture

```text
 browser                                      the server (one virtax worker)
 -------                 +----------------------------------------------------------------+
 app, try, <random> -->  |  control (one Rust process)                                    |
 manage.<host>   ----->  |   router | wishes | updates | sharing | fleet | access (data)  |
                         |      |                                             ^     |     |
                         |      | page request + pass                         |     |     |
                         |      v                                             |     v     |
                         |  [VM: main app]  [VM: shared]  [VM: fork] ...      |  [VM: database]
                         |      |                |             |              |           |
                         |      +------- data request + pass --+--> doorman --+           |
                         |                                      (host service)            |
                         +----------------------------------------------------------------+
```

- **control** is one process with strict modules inside. It serves pages, runs the wish builder and the update tester, manages machines, and decides who may read what.
- **The picture shows one server, and our runs on virtax were not like that.** There, virtax ran in a VM on a desktop PC, and `control` on the PC itself, outside of that VM. The doorman reached it through a tunnel. So `control` on the same server as virtax is the plan, and has not run ([KNOWN.md](KNOWN.md)).
- **doorman** is a very small program that runs as a virtax host service. Its only job is to say which VM is calling.
- **Each version of the app** runs in its own VM. It has no route to the database, to the internet or to other VMs.
- **The addresses:** `app`, `try` and `manage` show our own pages. `<random>` is a closed frame with something in it that a version may have written: the app itself inside `app` and `try`, and two kept pages side by side for the owner inside `manage` ([03](specs/03-router.md)).
- **`[VM: shared]` is not open yet.** Its rules are written, and no program uses them. What `sharing` does today is the smaller way of [spec 13](specs/13-shared-branch.md): others use the same version, each in a machine of their own.

## Decisions

| # | Decision | Why | Cost |
|---|---|---|---|
| D1 | Clean architecture: decisions in the middle, virtax, database and AI at the edges | The hard logic can be tested without virtax, keys or a network | More types and traits |
| D2 | One `control` process, not a service per part | A switch touches routing, access and machines. One process avoids distributed failures we would have to solve ourselves | One crash stops everything, so recovery must be good. We test that anyway |
| D3 | A tiny `doorman` as the host service, with all other logic in `control` | Changing a host service changes the worker, and on one server [every machine must be stopped or hibernated first](https://docs.virtax.dev/setup/install/one-server). A small program rarely changes | One extra hop |
| D4 | Two stores: the **live database** (app data, sessions, jobs, who uses which version, which release is live) and the **ledger** (machines, versions, updates) | If an update fails, we return the live database to an earlier point. Our record of machines must not go back with it | The two can disagree after a crash. Then **the live database decides** which release and version people have, and the ledger decides which machines exist |
| D5 | Hostile pages run on a random address of their own, in a closed frame. Our own pages have other addresses | On the same address, a hostile page could press "approve" as the owner, or leave something behind for the next version | A wildcard name and certificate, and a small page of ours around the app |
| D6 | AI-written checks are data, not programs | A check runs outside the VM. If it were code, hostile code would run on our server | Checks can only use the steps we support |
| D7 | The data service offers typed operations, never SQL | Rules live in one place, and old versions obey new rules | We write the operations for each app |
| D8 | virtax runs inside a nested VM on development machines | [There is no uninstall command](https://docs.virtax.dev/setup/install/one-server): starting over means reinstalling the system. virtax allows servers with nested virtualization | Slower. Published timings must say so. Tried on 24 December 2026 with virtax 0.1.19: forks, sleep, wake and host services work there |
| D9 | The class app is written in PHP on `php:8.5-apache`, without a build step | A changed file works without restarting the server, which should keep more memory shared. Pixelfed is PHP too | Tried on virtax 0.1.19 in a nested VM on a desktop, with a stand-in app: in ten runs a changed file was served on the first request each time, and that added about 2 MiB to the fork ([spikes/live](../spikes/live/README.md)) |
| D10 | The overcommit ratio is chosen when virtax is installed. We choose the size of each machine, and a fork has the size of its point | virtax starts a machine only if its declared size fits beside the memory in use, and if all declared sizes together stay under the server's memory times the ratio ([01](specs/01-fleet.md), "Room") | Changing the ratio means stopping every machine |

## Layers

```text
 apps/        control, doorman, bench, demo    start things and wire them together
   |
 adapters/    virtax, postgres, sqlite, llm    talk to the outside world
   |
 features     fleet, access, wishes, checks, updates, sharing   one job each
   |
 core         types, rules, state machines, ports          no input or output at all
```

**Arrows point down only.** `core` knows nothing about the rest. Tests may also use `crates/testkit`.

| Crate | Holds | May depend on |
|---|---|---|
| `crates/core` | IDs, types, pure rules, state machines, the **ports** (traits), and the runner that carries out an operation step by step | `sha2`. Never tokio, virtax, SQL or HTTP |
| `crates/fleet` | Machine lifecycle, smart forks, cleanup after a crash | `core`, tokio |
| `crates/access` | Passes, permissions, data operations | `core`, `hmac`, `sha2`, `base64` |
| `crates/wishes` | From a sentence to a tried and accepted version | `core`, `similar` |
| `crates/checks` | Runs a check document against a version | `core`, `pages`, `steps` |
| `crates/updates` | Copy, rebuild, compare, switch | `core`, `pages`, `steps`, `scraper`, `diffy`, `futures-util` (only to join futures; it does no input or output) |
| `crates/pages` | Reads a page that nobody trusts, for `checks` and `updates` | `scraper`, `html5ever`, and none of our crates |
| `crates/steps` | What a step of a check or a journey means on a page: links, fields, forms and addresses. For `checks` and `updates` | `core`, `pages` |
| `crates/sharing` | Matching, factory, approval | `core` |
| `crates/adapters/*` | The real side of each port | `core`, tokio, `tokio-stream`, `sha2`, `postgres-protocol`, `rustix` (only to end a program that we have started, with its children), and **one** library that talks to the outside |
| `crates/testkit` | A fake for every port, builders for test data | `core` |
| `apps/control` | HTTP routes, settings, wiring | Everything, `axum`, `hyper`. `testkit` only in its tests and behind the feature `offline` |
| `apps/doorman` | The host service | `core`, tokio, `hyper` and `tonic` with their helpers, virtax's `hosted.proto`. No database library |
| `apps/bench` | The measurements in [specs/09-evidence.md](specs/09-evidence.md) | Everything |
| `apps/demo` | The demo without virtax, in [specs/09-evidence.md](specs/09-evidence.md#the-demo-without-virtax). It uses `control` as a library | Everything |

**Every crate may also use** `serde`, `serde_json`, `thiserror` and `tracing`. They do no input or output of their own.

**`control` has no fakes in it.** `cargo build -p control` makes a program that knows only the `live` profile. This is a rule for `control` only: a program that is made of fakes on purpose, such as a demo, depends on `testkit` itself and puts them into `wiring::Ports`. So `Ports`, `mount_with` and `SystemIds` are there without the feature. The `offline` profile runs on the fakes and needs `--features offline`. Without the feature, `control` refuses that profile, ends with an error code and prints the whole command to copy, with the feature in it. The tests turn the feature on by themselves, so a plain `cargo test` still runs every test of the offline profile. The people on the sign-in page and the time in a test world come from `contracts/seed.json`, which also fills the live database.

**Features never import each other.** `updates` does not call `wishes`. Both use ports from `core`, and `apps/control` connects them. For example, `updates` asks for a machine through the `Fleet` port, which `crates/fleet` implements. `pages` is no feature: `checks` and `updates` need the same reader for hostile pages, so it has a crate of its own. `steps` is there for the same reason: both do the same steps on a page. A test reads `cargo metadata` and fails if a crate depends on something this table does not allow.

## Ports

Each port has a real implementation and a fake one. **For most ports the same test suite runs against both** (`crates/testkit/src/suite`), so a fake cannot drift away from the real thing. The suites for virtax itself (`Machines`, `Points`, `Networks`, `Disks`, `Capacity`, `Workspace`, `Dialer`) need a virtax server, so they run by hand and not on every change.

No shared suite yet: `Releases`, `OpenYeses`, `FourWay`, `RecordsOfPeople`, `OldWithNew`, `LiveDatabase`, `Clock` and `Ids`. `Identity` has one, and only the fake runs it. The doorman has tests of its own.

| Port | What it does | Real | Fake |
|---|---|---|---|
| `Machines` | Create, start from a point, sleep, wake, remove, list by label | virtax SDK | In memory, with failures on request |
| `Networks`, `Disks` | Create, list by label, remove. Cleanup needs them | virtax SDK | In memory |
| `Capacity` | Free memory, declared memory in use, the ratio | virtax SDK | A number we set |
| `Fleet` | Lease a machine, trial, publish a version, make and remove a test world | `crates/fleet` | In memory |
| `Points` | Capture, wait until ready, copy the boot disk, remove | virtax SDK | In memory |
| `Workspace` | Read and write files in a VM, run a command | virtax SDK (`fs`, `exec`) | In memory |
| `Dialer` | Open a connection to a port in a VM | TCP from the server, or the SDK's `tunnel` | In-process server |
| `Identity` | Which VM has this address? | doorman | A table |
| `LiveStore` | Reads, and **one** `save` call that does the whole save transaction of [02](specs/02-data-service.md). Also sessions, jobs, and who uses which version | Postgres | In memory. It cannot prove locking, so that is tested on real Postgres |
| `ReleaseState` | Close and open the gate, run database changes, the switch, read which release is live | Postgres | In memory |
| `Names` | Who is in the school of a world, for the comparison of an update | Postgres | The same people as `LiveStore`'s |
| `Rebuild` | Make a version again on a new parent | `crates/wishes` | Fixed answers |
| `Observations` | The data operations a machine made, and the pages it returned | `apps/control`, with `crates/access` and `Dialer` | A list |
| `Releases` | Read a release and what the owner says about it | A folder, read by `apps/control` | A list |
| `BuildAgain` | One try to build a version on the new release: merge, or ask the AI | `crates/updates` | Fixed answers |
| `FourWay` | Compare the old and the new app, each with and without the wish | `crates/updates` | Fixed answers |
| `RecordsOfPeople` | Does the new version still find what a real person has saved? | `crates/updates` | Fixed answers |
| `OldWithNew` | Does the old version still work with the new data? | `crates/updates` | Fixed answers |
| `KeptPages` | Keep both pages when one looks different, until the owner has answered | A folder, `apps/control` | In memory |
| `OpenYeses` | Write each "yes" that only the live database knows into the ledger | `crates/wishes` | In memory |
| `PageGate` | Hold page requests during a copy or a switch | The router in `apps/control` | In memory |
| `LiveDatabase` | Which machine is the live database, and go back to a point of it | `crates/updates` | In memory |
| `Connections` | Tell the data service which machine has the database of a world | Postgres | In memory |
| `Ledger` | Machines, versions, updates, planned actions | SQLite | In memory |
| `Model` | Ask the AI for a change or a check | LLM client | Recorded replies |
| `Checks` | Run a check against a version | `crates/checks` | Fixed answers |
| `Clock`, `Ids` | Time and random IDs | System | Fixed |

A sketch, to show the style:

```rust
/// A boxed future, so that a port can be an `Arc<dyn Port>` and `apps/control` picks the real or the fake side.
pub type Answer<'a, T, E> = Pin<Box<dyn Future<Output = Result<T, E>> + Send + 'a>>;

/// A label on everything we create: which step of which operation made it.
pub struct Tag {
    pub operation: OperationId,
    pub step: usize,
}

pub trait Points: Send + Sync {
    fn capture<'a>(&'a self, machine: &'a MachineId, tag: &'a Tag) -> Answer<'a, PointId, PlatformError>;
    fn ready<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError>;
    // and copy_boot_disk, remove, list
}

pub enum PlatformError {
    Refused { why: String },      // our request is wrong: do not repeat it
    NotNow { why: String },       // the state does not allow it yet
    Full { why: String },         // no room
    Gone,                         // it does not exist
    Unknown { why: String },      // no answer: it may have happened, so look before trying again
}
```

`Unknown` matters most. After a lost answer we never repeat a create call blindly. We look for a machine that carries our operation's label. An empty list is not proof that nothing was made, so cleanup keeps looking for late arrivals.

## The data that matters

**Ledger (SQLite, on the server)**

| Table | Main fields |
|---|---|
| `versions` | id, parent, wish family, wish words, the code change, its release and the file hashes, check, clean point, mode (private or shared), state, build hash |
| `approvals` | build hash, who approved, when, and when it was taken back |
| `machines` | virtax id, world, version, person (private forks only), epoch, state, last used |
| `operations` | id, kind, planned steps, step reached, finished or not |
| `updates` | id, release, state, and the result of each version |

**Live database (Postgres, in its own VM)**

| Table | Main fields |
|---|---|
| App tables | From the app and its releases |
| `release` | The live release and the ID of the last switch. **This row decides** what is live |
| `gate` | Is saving open? |
| `access` | person, version, **epoch**, trial version, trial epoch, end of the trial, last epoch given out |
| `applied_requests` | person, action, step, a fingerprint of the content, and the answer |
| `extras` | wish family, person, key, value: small data that a wish needs and the app has no place for |
| `sessions`, `jobs` | Logins and waiting work |

**World:** every machine belongs to the `live` world or to one test world of one update. The data service picks the database from the calling VM's world, so a test copy cannot reach live data.

## One request, step by step

1. The browser asks for `/assignments` on the random address in our frame. The router finds the session, the person, their version and epoch.
2. `fleet` gives a **lease** on a ready machine: the main app, a shared VM, or this person's fork (woken or started if needed).
3. The router signs a **pass** (person, version, epoch, release, VM, action, expiry) and sends the request to the VM with it.
4. The app needs data. It calls the doorman's address and sends the same pass along.
5. The doorman asks virtax `WhoIs` for the caller's address and forwards the request to `control` with the VM's ID.
6. `access` checks: is this VM known, does the pass belong to it, are the epoch, the release and the person right, is this operation allowed for this person?
7. The page goes back through the router, which adds the browser protection headers. The pass ends and the lease is given back.

## Failure rules

- **Every call that leaves the process has a time limit.**
- **Write the plan first, then act.** A step that creates something is written to `operations` before the call, and its label is put on the machine, point, disk and network.
- **At start, compare and repair.** The controller lists everything with our labels, compares it with the ledger, then finishes or undoes each open operation.
- **When unsure about access, refuse. When unsure about a version, show the main app.**

## Settings

One typed settings struct, read once at start, with an error that names the wrong field. Two committed profiles: `offline` (all fakes, no keys) and `live`. Only three may be missing. Without `owners`, nobody is the owner ([03](specs/03-router.md), "The owner's page about updates"). With `package`, a folder or a list with one for each contract, `control` runs that app in place of the class app ([10](specs/10-app-packages.md)). Without `school`, a new live database begins with the test school ([07](specs/07-class-app.md), "The school of the demo"). Secrets come only from the environment.

## Watching it run

Every log line carries the operation, version and machine IDs. Logs never hold page content, wish text or names. `manage.<host>/map` shows the live tree of versions and machines. It is both our debugging tool and the picture in the demo.
