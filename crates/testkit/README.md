# testkit

Fakes for every port of `crates/core`, the test suites for the ports, and test data.

1. Add `yours-testkit.workspace = true` to your `[dev-dependencies]`. `crates/core` itself can use it only from its `tests/` folder.
2. Make the fakes your code needs, for example `Arc::new(FakeLive::new(School::invented(), release("release-1")))`. Each one goes where `Arc<dyn Port>` is asked for.
3. `run(future)` drives your code without a runtime. The fakes never wait. Time moves only with `FakeClock::pass`.
4. Plan a failure for the next call of a kind: `fake.faults.next(LiveCall::Switch, LiveFault::LostButDone)`. At the end, `faults.left()` must be 0, or your code never made that call.
5. `FakePlatform::strange` makes a thing late, twice or with wrong labels. `everything()` lists what is left behind.
   `places::Places` lets the program end before and after every call, one after the other. `watched` hears the name of each place.
6. Build your test data with `build`: people, versions, passes, and `Visitor` for a whole request.
7. If you write the real side of a port, run its suite on it: `suite::ledger::run(async || Setup { .. }).await`. The function makes a new, empty setup for every case.
8. Each suite has a list `NOT_PROVEN`: what no fake can show, so you test it yourself on the real thing.
9. A test file with helper functions needs `#![allow(clippy::unwrap_used)]` at the top.
10. If a fake is kinder than the real thing, that is a bug. Fix it here, with a case in the suite.

| Port | Fake |
|---|---|
| `LiveStore`, `ReleaseState` | `live::FakeLive` |
| `Connections` | `connections::FakeConnections`, on a `FakePlatform` and a `FakeLive` |
| `LiveDatabase`, and `Points` of the live database | `live_database::FakeDatabase`, on a `FakePlatform` and a `FakeLive` |
| `Machines`, `Points`, `Networks`, `Disks`, `Capacity`, `Workspace`, `Dialer`, `Identity` | `platform::FakePlatform`, with a `guest::GuestApp` in each machine |
| `Fleet` | `fleet::FakeFleet`, on a `FakePlatform` and a ledger |
| `PageGate` | `gate::FakeGate`, with pages that stay open as long as your test wants |
| `Ledger`, `OperationLog` | `ledger::FakeLedger` |
| `Model` | `model::FakeModel`, with recorded replies |
| `Checks`, `Rebuild`, `Observations` | `answers`, with the answers of your test |
| `Releases`, `BuildAgain`, `FourWay`, `OldWithNew` | `updates`, with the answers of your test |
| `Factory` | `sharing::FakeFactory`, with the answers of your test |
| `Clock`, `Ids` | `system::FakeClock`, `system::FakeIds` |

## Where the fakes are kinder than the real thing

- They never wait, so they prove nothing about time limits, locks or two calls at the same moment.
- `FakeLive` keeps the names of finished saves for ever. The contract says 24 hours.
- `FakeFleet::retire` does not wait for open leases, and nothing goes to sleep by itself: use `put_idle_to_sleep`.
- `FakeFleet` removes machines by the operation that made them, at once and without failures. A real fleet does it step by step, and each step can fail.
- `FakePlatform` does not keep networks apart and does not count bytes on disks.
