# The programs

Four programs. Each one starts things and connects them. The decisions are in the libraries, in [crates](../crates/README.md).

| Folder | What it is | Start reading |
|---|---|---|
| [control](control) | **The product:** one server that shows the pages, builds wishes, runs updates, looks after the machines and guards the data | [main.rs](control/src/main.rs), then [wiring.rs](control/src/wiring.rs), where the parts are put together |
| [doorman](doorman) | A very small service on the server of virtax. It asks virtax which machine is calling, and passes only then a request on to `control` | [door.rs](doorman/src/door.rs) |
| [demo](demo) | The product without virtax, for one computer: containers stand in for the machines. [demo/start](../demo/README.md) starts it | [lib.rs](demo/src/lib.rs) |
| [bench](bench) | Measurements, and tests that need a real virtax | [lib.rs](bench/src/lib.rs) |

Inside `control/src`:

| Folder | What it does |
|---|---|
| [router](control/src/router) | Who is asking, which version is theirs, and the signed pass for each page |
| [frame](control/src/frame) | Our page around the app: the bar, the closed frame, the wish panel |
| [manage](control/src/manage) | Our own pages: wishes, updates, changes for others, the map |
| [updates](control/src/updates) | Connects the update engine of [crates/updates](../crates/updates) with the running system |
| [wiring](control/src/wiring) | Which real part stands behind each interface: virtax, Postgres, the AI, the clock |

**Tests:** `cargo test -p control` runs without virtax and without a key. Scripts with `live` in their name need the [VM with virtax](../infra/README.md).

**Next:** [the crates](../crates/README.md), or [the architecture](../docs/ARCHITECTURE.md) with one request step by step.
