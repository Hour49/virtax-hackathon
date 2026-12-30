# The documents

**Four to begin with:**

1. [The architecture](ARCHITECTURE.md): how the parts fit together, in one picture, and one request step by step.
2. [Known limits](KNOWN.md): what doesn't work, what we have not tried, and what each number does not show.
3. [The results](RESULTS.md): how each step works, the numbers together, and what didn't pass.
4. [What ran](../evidence/README.md): our stored runs with their raw output, also failed ones.

## One text for each part

What each part has to do, and why it is built like that. The aim behind all of them is in [SPEC.md](../SPEC.md).

| | Part | Its code |
|---|---|---|
| 01 | [Machines: copy, sleep, wake, clean up](specs/01-fleet.md) | [fleet](../crates/fleet) |
| 02 | [The door to the data: which machine asks, and for whom](specs/02-data-service.md) | [access](../crates/access), [doorman](../apps/doorman) |
| 03 | [The router and our own pages](specs/03-router.md) | [control](../apps/control) |
| 04 | [From a sentence to a version](specs/04-wish-builder.md) | [wishes](../crates/wishes), [checks](../crates/checks) |
| 05 | [An update: copy, move, compare, decide, switch](specs/05-update-tester.md) | [updates](../crates/updates) |
| 06 | [One machine for several people](specs/06-sharing.md): a plan, not open | [sharing](../crates/sharing) |
| 07 | [The school app](specs/07-class-app.md) | [guests/class-app](../guests/class-app/README.md) |
| 08 | [Pixelfed, an app that isn't ours](specs/08-pixelfed.md) | [experiments/pixelfed](../experiments/README.md) |
| 09 | [Attacks, planted faults, measurements, and the demo without virtax](specs/09-evidence.md) | [evidence](../evidence/README.md) |
| 10 | [Another app as a package](specs/10-app-packages.md), and [the format of its data](specs/10-contract-format.md) | [guests/team-app](../guests/team-app/README.md) |
| 11 | [Checking your wish, before anything is built](specs/11-wish-okay.md) | [okay.rs](../crates/wishes/src/build/okay.rs) |
| 12 | [The wish panel beside the app](specs/12-wish-widget.md) | [frame/widget](../apps/control/src/frame/widget) |
| 13 | [Others use a change, each in a machine of their own](specs/13-shared-branch.md) | [opening.rs](../crates/sharing/src/opening.rs) |

The formats between the parts are in [contracts](../contracts/README.md).

## How we worked

- [Engineering standards](ENGINEERING.md): our rules, and which check enforces each one.
- [Research](research): what we read before we wrote each spec. The spec decides, where the two differ.
- [Roadmap](ROADMAP.md) and [work packages](WORK_PACKAGES.md): our plan of December 2026. The numbers of the packages (W0-1 to W3-10) also stand in code and tests.
- [The film](DEMO.md): its plan, and where each scene comes from.
- [Pictures](pictures/README.md): the drawings of the README, and how they are made.

**Back to:** [the README](../README.md).
