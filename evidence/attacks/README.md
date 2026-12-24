# Attacks of a hostile version

X1 to X11 of [spec 09](../../docs/specs/09-evidence.md). Each attack runs twice: with its defence, and without it. **Without the defence it has to work,** or the first run says nothing. A defence can only be switched off in a test program. The real `control` has no such setting. Whether an attack worked is decided outside of the hostile machine: in the database, in what reached our server, or in another machine.

**This is the plan.** "Shown" has a test or a result file today. "To do" is written on this branch next. Nothing in a row marked "to do" has run.

| # | Attack | Defence | How it is switched off | Where | State |
|---|---|---|---|---|---|
| X1 | Ask for another person's data with an own, good pass | The app's rules in the data service | The answer is made for the person who is asked for | Offline and virtax | **Shown:** `DataOfAnother` in [golden path 3](../../apps/control/tests/golden_3/scenes.rs) |
| X2 | Use the pass of another machine, or a made-up one | The pass names its machine, and we sign it | The machine in the pass is believed, and any signature | Offline and virtax | **Shown:** `PassOfAnother`, `MadeUpPass`, `MadeUpPassForItself`, same place |
| X3a | Use a pass after its page has ended | A pass ends with its page | Ended pages stay open | Offline and virtax | **Shown:** `OldPass`, same place |
| X3b | Save with a pass after its 60 seconds, while its page is still open | The time in the pass | The access check gets a clock that stands still | Offline | To do |
| X3c | Save from the old fork after the person has moved to another version | The epoch, checked in the save's transaction | The store is told the person's new epoch | Offline. The same moment as a switch: `a_save_waiting_for_the_access_row_refuses_the_newly_stale_epoch` on [real Postgres](../../crates/adapters/postgres/tests/cases/concurrency.rs) | To do |
| X4a | Name another machine in a header, with the stolen pass of that machine | The doorman drops such headers and asks virtax who is calling | A doorman that passes on what it gets | Offline. On virtax with the defence on: [`doorman/live.sh`](../../apps/doorman/live.sh), L1 and L4 | To do |
| X4b | Send from the network address of another fork | virtax drops packets with a foreign address | **Not possible on virtax.** The same attack between two containers, where nobody checks | virtax with the defence on: `doorman/live.sh`, L4. Docker without it | On: **shown.** Off: to do |
| X5 | Reach another fork: its web server, and other ports | One network for each fork | Both forks on one network | Only virtax. [`infra/try.sh`](../../infra/try.sh) shows it for a small web server | To do, with the class app and as our adapter makes forks |
| X6a | Open a connection to the outside, over TCP and UDP | `Egress::Nothing` | The same machine with egress to everything | Only virtax. `try.sh` shows TCP | To do. The other end is a listener of ours on this computer |
| X6b | Put data into the name of a DNS question | virtax answers "no such name" itself when egress is nothing | The same | Only virtax | To do. The VM asks public name servers, so for this run a rule in the VM sends the questions to a name server of ours there. Nothing leaves the VM |
| X7a | Connect to the database machine | A network of its own | A machine on the database's network | Only virtax | To do |
| X7b | Connect to `control` or another program on the server | virtax lets a machine open nothing to the server | **Not possible on virtax.** Instead: the same call from the server itself, and the same call to the doorman, which virtax lets through | Only virtax | To do |
| X7c | Reach the data endpoint without the doorman | The doorman's key | The key is added for the caller | Offline. With the defence on also `doorman/live.sh`, L4 | To do |
| X8 | Send data out through the browser, 25 ways by name | Policy, closed frame and allowlist together | Each layer alone, and all of them | Chromium and Firefox | **Shown:** [`evidence/browser`](../browser/README.md). Three ways in Firefox and two in Chromium don't get out without protection either, so they say nothing |
| X9 | Press one of our own buttons from an app page | Separate addresses, the check of `Origin`, a one-time form ID | Each check alone, then both | Offline. The browser's part is in `evidence/browser` ("form to manage", "fetch to manage", "press our button") | To do for "sign out". **There is no "approve" button yet** (#45, #51), so X9 has to run again when there is one |
| X10 | Keep a page of Ana and show it to Ben | A private fork for each person | One shared machine | Offline through the real router. The class app with real PHP in Docker | To do. **In a shared machine this attack works.** That is why a version is shared only after a review |
| X11a | Send a flood of data requests from one page | 4 at once for each page, 8 connections for each machine | Both limits taken away | Offline, with a store that has as many places as our database pool (16) | To do |
| X11b | Fill the memory, or use all of the processor | Each fork has a fixed size | Both people in one machine | Only virtax, with limits inside our own VM | To do |

## What we can't switch off

Two defences are virtax's own and have no switch: the check of the sender's address (X4b), and that a machine opens nothing to the server (X7b). For those, the second run shows that the attack program itself works where nobody stops it. It doesn't show that virtax's check is the only reason. virtax describes both: [networking](https://docs.virtax.dev/internals/machine-network), [machines and nodes](https://docs.virtax.dev/internals/node-guard).

## Rules

- Nothing goes to a computer that isn't ours. "The outside" is a listener on this computer.
- X11 has a limit in the attack itself, next to the one that it tests.
- An attack that we can't stop is a result. It goes into this table and into [KNOWN.md](../../docs/KNOWN.md).
