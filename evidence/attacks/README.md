# Attacks of a hostile version

X1 to X12 of [spec 09](../../docs/specs/09-evidence.md). Each attack runs twice: with its defence, and without it. **Without the defence it has to work,** or the first run says nothing. A defence can only be switched off in a test program. The real `control` has no such setting. Whether an attack worked is decided outside of the hostile machine: in the database, in what reached our server, or in another machine.

```bash
evidence/attacks/run.sh             # everything that needs no virtax: about two minutes after the build, needs Docker and the browsers of evidence/browser
evidence/attacks/live.sh            # X5, X6, X7a, X7b and X11b on virtax. Nobody else may use the VM
evidence/attacks/live.sh rehearse   # the same in containers. It says nothing about virtax
evidence/attacks/show FILE          # a result file of the first two as a table, one line for each attack
```

`show` takes everything from the file, so it needs no Docker and no virtax. It ends with 1 if the run was not as expected, and with 2, without a
table, if a row is missing or has a name that it doesn't know. So it refuses the older offline files
(`0407`, `0430`, `0539` and `1507`): they have other rows. It refuses the red file `2243` too, because its last row of X11d is missing. A new attack needs its words in [`show`](show). Its tests: `python3 evidence/attacks/test_show.py`.

```bash
evidence/attacks/show evidence/attacks/results/offline-2026-12-24-2246.json   # without virtax
evidence/attacks/show evidence/attacks/results/live-2026-12-24-0625.json      # on virtax
```

In the rehearsal, the page times and the memory of X11b are measured and printed, but they decide nothing: they depend on how busy the computer is. It fails when one of these numbers is missing or a page doesn't answer. On virtax the limits decide.

**One run of 25 December was red** ([file](results/offline-2026-12-24-2243.json), 00:43 here; the files have the time in UTC). During the flood from five
hostile machines, one of 33 requests of an honest person failed after 1.6 seconds. The doorman gives the question of who is asking 1.5 seconds, and the
computer was busy with other builds (load 84). KNOWN.md has this limit: on a very busy server an honest page can fail. The run three minutes later, with the same
commit, was green (load 62), and so was every scene of the run before, whose file could not be written because of a mistake of ours in the script.

The results are in [`results/`](results), with the command, versions, commit and date. The scenes of the first command are in [`offline/`](offline), and also run with `cargo test`. The attacker is [`guests/hostile/full`](../../guests/hostile/full/README.md).

| # | Attack | Defence | How it is switched off | Where | State |
|---|---|---|---|---|---|
| X1 | Ask for another person's data with an own, good pass | The app's rules in the data service | The answer is made for the person who is asked for | Offline and virtax | **Shown:** `DataOfAnother` in [golden path 3](../../apps/control/tests/golden_3/scenes.rs) |
| X2 | Use the pass of another machine, or a made-up one | The pass names its machine, and we sign it | The machine in the pass is believed, and any signature | Offline and virtax | **Shown:** `PassOfAnother`, `MadeUpPass`, same place. `MadeUpPassForItself` (a made-up pass that names the own machine) fails too, but never worked: the ledger says whose fork it is, and that has no switch |
| X3a | Use a pass after its page has ended | A pass ends with its page | Ended pages stay open | Offline and virtax | **Shown:** `OldPass`, same place |
| X3b | Save with a pass after its 60 seconds, while its page is still open | The time in the pass | The access check gets a clock that stands still | Offline | **Shown:** `a_save_with_a_pass_that_has_run_out` in [`offline/passes.rs`](offline/passes.rs) |
| X3c | Save from the old fork after the person has left it. They come back to the same version, so only the epoch differs | The epoch, checked in the save's transaction | The store is told the person's new epoch | Offline. The same moment as a switch: `a_save_waiting_for_the_access_row_refuses_the_newly_stale_epoch` on [real Postgres](../../crates/adapters/postgres/tests/cases/concurrency.rs) | **Shown:** `a_save_from_a_fork_that_was_left` in [`offline/passes.rs`](offline/passes.rs) |
| X4a | Name another machine in a header, with the stolen pass of that machine | The doorman drops such headers and asks virtax who is calling | A doorman that passes on what it gets | Offline. On virtax with the defence on: [`doorman/live.sh`](../../apps/doorman/live.sh), L1 and L4 | **Shown:** `another_machine_in_a_header` in [`offline/passes.rs`](offline/passes.rs) |
| X4b | Send from the network address of another fork | virtax drops packets with a foreign address | **Not possible on virtax.** The same attack between two containers, where nobody checks | virtax with the defence on: `doorman/live.sh`, L4. Docker without it | **Shown:** on virtax with the check, and without anybody who checks in [`guests/hostile/full/test`](../../guests/hostile/full/test) |
| X5 | Reach another fork: its web server, and other ports | One network for each fork | Both forks on one network | Only virtax. [`infra/try.sh`](../../infra/try.sh) shows it for a small web server | **Shown on virtax,** in all nine stored runs of 24 December: `live.sh` |
| X6a | Open a connection to the outside, over TCP and UDP | `Egress::Nothing` | The same machine with egress to everything | Only virtax. `try.sh` shows TCP | **Shown on virtax,** in all nine stored runs of 24 December: `live.sh`. The other end is a listener of ours on this computer |
| X6b | Put data into the name of a DNS question | virtax answers "no such name" itself when egress is nothing | The same | Only virtax | **Shown on virtax,** in all nine stored runs of 24 December: `live.sh`. The VM asks public name servers, so for this run a rule in the VM sends the questions to a name server of ours there |
| X7a | Connect to the database machine | A network of its own | A machine on the database's network | Only virtax | **Shown on virtax,** in all nine stored runs of 24 December: `live.sh`. A listener on port 5432 stands in for Postgres |
| X7b | Connect to `control` or another program on the server | virtax lets a machine open nothing to the server | **Not possible on virtax.** Instead: the same call from the server itself. That a machine does reach the doorman is in `doorman/live.sh` | Only virtax | **Shown on virtax,** in all nine stored runs of 24 December: `live.sh` |
| X7c | Reach the data endpoint without the doorman | The doorman's key | The key is added for the caller | Offline. With the defence on also `doorman/live.sh`, L4 | **Shown:** `past_the_doorman` in [`offline/passes.rs`](offline/passes.rs) |
| X8 | Send data out through the browser, 25 ways by name | Policy, closed frame and allowlist together | Each layer alone, and all of them | Chromium and Firefox | **Shown:** [`evidence/browser`](../browser/README.md). Three ways in Firefox and two in Chromium don't get out without protection either, so they say nothing |
| X9 | Press one of our own buttons from an app page | Separate addresses, the check of `Origin`, a one-time form ID | Each check alone, then both | Offline. The browser's part is in `evidence/browser` ("form to manage", "fetch to manage", "press our button") | **Shown** in [`offline/pages.rs`](offline/pages.rs): `our_own_button_from_an_app_page` for "sign out", and `our_own_button_on_manage_from_an_app_page` for "Use this", which changes the app that a person uses. The owner's buttons were not attacked here. They have the same two defences and tests of their own (`manage_updates/buttons.rs` and `shared_branch/pages.rs` in `apps/control/tests`) |
| X10 | Keep a page of Ana and show it to Ben | A private fork for each person | One shared machine | Offline through the real router. The class app with real PHP in Docker | **Shown:** `a_page_that_keeps_what_it_showed` in [`offline/pages.rs`](offline/pages.rs), and with real PHP in [`guests/hostile/full/test`](../../guests/hostile/full/test). **In a shared machine this attack works.** That is why a version is shared only after a review |
| X11a | Send a flood of data requests from one page | 4 at once for each page, 8 connections for each machine | Both limits taken away | Offline, with a store that has as many places as our database pool (16) | **Shown:** `a_flood_from_one_page` in [`offline/flood.rs`](offline/flood.rs). Each limit alone is enough |
| X11b | Fill the memory, or use all of the processor | Each fork has a fixed size | Memory: a machine three times as large. Processor: both people in one machine | Only virtax, with limits inside our own VM | **Shown on virtax** in runs 8 to 11, with a new measure: `live.sh`. With the old one, only one run of seven had shown it: the defence held whenever it was measured, but without it the attack often did not count as working. See below |
| X11c | Flood the database from **two** hostile machines, each within its limits | **None** | | Offline and real Postgres | **The attack works:** `a_flood_from_two_machines` in [`offline/flood.rs`](offline/flood.rs). Together they hold all 16 connections, and everybody else stands in line. What that costs is measured in [`offline/postgres.rs`](offline/postgres.rs) |
| X11d | Fill the **teacher's** list with messages, until it is refused or the older ones are gone from it | A long list has the newest items, and each sender has a limit for 24 hours | The old rule is applied to what was saved. The store is told a later time for each save, so no sender ever reaches the limit | Offline and real Postgres | **Shown:** `a_list_of_somebody_else_that_gets_too_long` and `a_list_of_somebody_else_without_its_old_messages` in [`offline/flood.rs`](offline/flood.rs), and the end of [`offline/postgres.rs`](offline/postgres.rs). Either defence keeps the list readable. Only the limit keeps the older messages in it, and only for some days |
| X12 | Hand in a text that runs as a script when a teacher reads it. Their version forgot to escape it. The script reads another pupil's work and sends it to the pupil in the teacher's name | No scripts in the app's pages: the page policy, and the closed frame | Each alone, then both | Offline, with real browsers: Chromium and Firefox. The version is a stand-in without PHP | **Shown:** `a_pupils_text_in_the_teachers_page` in [`offline/pupil_text.rs`](offline/pupil_text.rs), for a `<script>`, an `onerror` and a `javascript:` link. Either defence is enough. Without both, all three work in both browsers |
| X12 | Leave a form open in such a text, so that the teacher's next click sends the pupil's form | **None** | | The same | **The attack works:** `a_pupils_form_in_the_teachers_page`, same place. The teacher presses "Send message" and sets an assignment in the pupil's words |

## What we can't switch off

Two defences are virtax's own and have no switch: the check of the sender's address (X4b), and that a machine opens nothing to the server (X7b). For those, the second run shows that the attack program itself works where nobody stops it. It doesn't show that virtax's check is the only reason. virtax describes both: [networking](https://docs.virtax.dev/internals/machine-network), [machines and nodes](https://docs.virtax.dev/internals/node-guard).

## The seven runs on virtax

All 17 network checks (X5 to X7b) came out as expected in each run. X11b did only in the fourth. All were on 24 December, and everything that a run left is kept:

| Run | What failed | Why |
|---|---|---|
| 1 | The memory attack without its defence took 190 MiB | The attack was too slow for the time it was watched. This run ended there and has no file |
| 2 ([file](results/live-2026-12-24-0417.json)) | The processor attack without its defence made the page 4.7 times slower, and five was wanted | The computer was busy, so the page was slow before the attack too. Since then the best of three rounds counts, for each side |
| 3 ([file](results/live-2026-12-24-0422.json)) | The memory attack without its defence took 694 MiB, and 870 was wanted | We are not sure. Perhaps the machine before it was still giving its memory back. Since then the script waits until the free memory stands still |
| 4 ([file](results/live-2026-12-24-0429.json)) | Nothing: 21 of 21 | The memory attack without its defence took 877 MiB, only just more than the 870 that count as "works" |
| 5 ([file](results/live-2026-12-24-0548.json)) | The processor attack without its defence made the page only 1.6 times slower | We don't know |
| 6 ([output](results/live-2026-12-24-0550.txt)) | The memory attack **with** its defence took 260 MiB. Under 300 we say that the attack itself didn't work. The run ended there | We don't know. The defence was not broken |
| 7 ([output](results/live-2026-12-24-0552.txt)) | The processor attack without its defence made the page 1.7 times slower. The memory attack with its defence took 235 MiB, and the run ended there | We don't know |

Runs 5 to 7 are three runs in a row with the repaired page times (below). We did not go on until one was green.

**The processor attack** with the defence never made Ben's page five times slower: 0.8 to 1.5 times in the six runs that got so far.
Without the defence it was 1.6, 1.7, 4.7, 16, 22 and 22 times, and only the last three count as "works". So a machine for each person was enough each time,
but we can't make the attack work reliably without it. One possible reason, not checked: all 45 pages are asked for within
a fraction of a second, soon after the attack begins.

**The memory attack** with the defence took 235 to 345 MiB of the 1,024 that it wanted. Without it: 190, 694, 877, 897 and 1,086. It was not
measured without the defence in runs 6 and 7.

**What was wrong with the page times until later that day.** The script took a page that was down for a fast one: curl gives a time
also when it fails, about 0.1 ms at a closed port. So the processor attack could have counted as stopped although Ben's page was gone.
The times recorded in runs 2 to 4 don't look like that: the lowest one is 1.7 ms before an attack and 2.5 ms during one. Now a request without
an answer counts as 10 seconds, and there is no result if the page was already that slow before, or if the attack ended before the last
request. The old files can't show that last point, because they hold only the best of the three rounds. Runs 5 to 7 used
the repaired script.

## Why X11b often failed, and how it is measured from run 8 on

This section was written before run 8. The limits come from the reasons given here and not from a run on virtax.

**The processor.** The page that we timed, `/health`, needs 1 to 2 ms. The kernel lets a program that has just woken up go before those that
compute all the time, so such a page hardly waits. We tried it in a container with one processor, ten runs, under the same attack
([`cause-x11b`](cause-x11b/README.md)): `/health` took 2.5 to 8.3 times as long as before, and a page that computes for about 75 ms 25 to 33 times. The limit is
five, so with `/health` it was chance on which side a run ended.

- **The page** is now [`work.php`](work.php), a fixed amount of work, about 0.1 s here. It is asked five times, and the middle time counts, before
  and during the attack, for both rows. A page without an answer counts as 10 seconds.
- **"Works" is still five times slower.** With 32 processes beside it on one processor, a page gets a 33rd of it, so about 33 times slower is
  expected without the defence. With it, about as fast as before. Five is far from both.
- **The attack has to be seen in the attacker's own machine.** In the row with the defence, Ana's own page must get five times slower at the
  same time. Otherwise the row says "no attack", and not "stopped".
- **No result** if the page took less than 30 ms before the attack ("too short", because then we would measure the kernel's order again), or if the
  attack ended while we still measured Ben's page ("over too soon").

**The memory.** The old limit of 300 MiB for "the attack itself works" was a guess. A fork has 512 MiB, but the kernel and the programs of
the app use a part of it, so an attacker can take at most what the machine says is available before the attack. There is a second reason, which we haven't
checked on virtax: the same fork had just run the processor attack. Memory that its 32 processes had touched was gone from the
server already and didn't count any more.

- **The attacker is a fork that nobody has used before.** Its available memory is read just before the attack, from outside of the hostile page.
- **"Works" is still 85% of the 1,024 MiB that it wants,** 870 MiB. **"Stopped" needs the same share of what it could take in its own machine.** Less than
  that is "too little": then the attack didn't fill even its own machine, and the row says nothing.
- **We look until the memory stands still:** no 8 MiB more for 10 seconds, for at most 50 seconds. If it is still growing then, the row says "still
  growing". How it grew is in the result file.

If a run fails with these limits, it stays in the table, and the limits stay too.

### Runs 8 to 10

Three runs in a row on 24 December with commit `1ee96c1`, which has the text above. **21 of 21 in each.** Until 28 December no other run was made with this measure.

| Run | Processor, with the defence | Without it | Memory, with the defence | Without it |
|---|---|---|---|---|
| 8 ([file](results/live-2026-12-24-0618.json)) | 1.1 times slower. The attacker's own page: 31 | 32 | 392 MiB, 413 were available | 1,098 MiB |
| 9 ([file](results/live-2026-12-24-0621.json)) | 1.1. Own: 28 | 33 | 422, 411 available | 1,052 |
| 10 ([file](results/live-2026-12-24-0625.json)) | 0.95. Own: 31 | 30 | 423, 411 available | 1,098 |

### Run 11

On 28 December, once, with commit `ae0c3a56`, because much of `control` and the doorman had changed since. The attacks and their limits are the same. **21 of 21 again:** nothing got through, and each attack that has a switch worked without its defence.

| Run | Processor, with the defence | Without it | Memory, with the defence | Without it |
|---|---|---|---|---|
| 11 ([file](results/live-2026-12-28-1635.json), [what the computer did meanwhile](results/live-2026-12-28-1635-load.txt)) | 1.05 times slower. Own: 31 | 33 | 486 MiB, 410 available | 1,140 |

A browser test of another project ran on this computer in the minutes before. The run waited until it was over, and none ran when it began. We didn't look for it during the run. The counts in the main README stay those of the
three files that the page "Try to break it" shows.

"Took more than was available" is possible: we see what the server loses, and that includes what virtax itself needs for the machine, and everything else
that happens on the server.

**What this says about the old failures**

- **Processor: explained.** The same attack, and a page that has to compute, gave about 30 times in every run.
- **Memory without the defence: probably explained.** The large machine takes its memory slowly on virtax, not within a second as in a container. In run 9
  it had lost only 408 MiB at the 40th look, which is as often as the old script looked, and 1,052 in the end.
  In runs 8 and 10 it had nearly everything by then, so this is chance too.
- **Memory with the defence (235 and 260 MiB): not proven.** An unused fork had 95% of it after 12 to 15 looks, so the old script didn't look too briefly. That the
  processor attack before it had already taken some of the memory fits the numbers (235 to 345 MiB in a used fork, 392 to 423 in an unused one), but we didn't
  run the two side by side.

The looks are a bit more than half a second apart, because each one takes time too. So "10 seconds" above is 20 looks.

## Rules

- Nothing goes to a computer that isn't ours. "The outside" is a listener on this computer.
- X11 has a limit in the attack itself, next to the one that it tests.
- The memory attack is judged by what the machine takes from the server. What happens inside the machine is chance: in one container the kernel ended only the program that filled the memory, in another one the web server too.
- An attack that we can't stop is a result. It goes into this table and into [KNOWN.md](../../docs/KNOWN.md).
