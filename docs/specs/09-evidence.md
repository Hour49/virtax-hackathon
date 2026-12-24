# 09. Evidence: attacks, faults and measurements

**Job:** show that it works, in a way that a sceptical virtax engineer can repeat.
**Code:** `apps/bench`, results in `evidence/`. **Needs:** 01 to 06, but the first measurements start on day one.

Every result file holds: the command, the hardware, whether virtax ran in a nested VM, the kernel and virtax version, our commit, the number of runs, all raw values, and median, lowest and highest. **Results that go against us are published too.**

## Measurements

| # | Question | How | Compared with |
|---|---|---|---|
| E1 | What does one more person cost in memory? | 1, 5 and 10 people, after 0, 10 and 100 page requests each | One shared VM, one container per person |
| E2 | How long does a visitor wait? | First answer from a running, a woken and a new fork, 30 times each | A container start |
| E3 | How long do saves pause for a live copy? | 30 copies while requests keep coming | |
| E4 | Do wishes survive? | 10 wishes through the class app's second release. All 10 results are published | Plain `git merge` plus the same checks |
| E5 | Do smart forks save anything? | The same recorded clicks with each rule | Always keep, always delete, best possible in hindsight |
| E6 | What does the AI cost? | Tokens and money for each wish and each rebuild | |

**Measuring memory:** we never add up numbers that count shared memory twice.

- virtax's own tool on the server, `virtax-module-look`, shows which memory pages are really there. Pages that forks share are counted once.
- We cross-check with the change in the whole server's memory, and we include virtax's own programs and the points we keep.
- Published: the total for 1, 5 and 10 people, what each extra person adds, how many machines virtax let us start, and how much memory really comes back after sleeping and deleting.
- Containers are measured the same way: one figure for their common group, not `docker stats`, which leaves out part of it.

**Measuring time:** from the request to the **whole, correct answer**, with waiting included. For a new fork we say whether its point was still in memory or had to be read from disk. If we can't tell, we write "unknown". 30 runs per case in mixed order. That is enough for a middle value and a range, and not for a "99% of visitors" claim.

**A fair comparison:** the containers get the same app, the same number of PHP workers, the same limits and the same requests, and their images are already on the server. If virtax runs in a nested VM, the containers run in that VM too. **From a nested VM we make no claim about speed on real hardware.**

**Two days are enough only if everything is ready:** day one for E1 to E3, day two for crashes, attacks, faults and E4. E5 is dropped first.

## Attacks

A hostile version of the class app tries each of these. **For each one, a second run turns the matching defence off, and then the attack must work.**

| # | Attack | Defence |
|---|---|---|
| X1 | Ask for another person's data | Rules in the data service |
| X2 | Use a pass that belongs to another VM | The pass names its VM |
| X3 | Use an old pass, or save with an old epoch | Expiry, epoch in the transaction |
| X4 | Claim another identity in a header, or fake its network address | Doorman, virtax's address check |
| X5 | Reach another fork | One network per fork |
| X6 | Reach the internet, or send data out in DNS lookups | `Egress::Nothing` |
| X7 | Reach the database or `control` directly | Separate networks, virtax keeps machines from the server |
| X8 | Send data out through the browser, each way by name | Policy, closed frame and allowlist together |
| X9 | Press "approve" from an app page | Separate addresses, one-time token, origin check |
| X10 | Keep Alice's data and show it to Bob | Private forks. **In a shared VM this attack works, and we show that.** It is why sharing needs a review |
| X11 | Fill the memory or the processor. Flood the data service with requests from one page | Limits per VM. At most 4 running data requests for each page |

## Planted faults for the update tester

At least 20, written before the comparison is tuned: a lost wish, a wish that works for only one user, a change on another page, an extra save, a missing save, a wrong recipient, a leaked field, a page that fails only the second time, an order that is wrong with equal dates, and more. Next to them, **20 updates without a fault**, because false alarms can only be counted there.

Reported for each of: `git merge` plus the app's tests, the wish check alone, and the four-way check. Two numbers each: **faults caught out of 20, and false alarms out of 20**.

## Crashes

`control` is killed (`SIGKILL`) before and after every step of: making a fork, publishing a version, copying, switching, retiring. Also: a call that worked but whose answer was lost, a machine that appears late, the same save twice, and a second kill during the repair. After a restart: one current version per person, every confirmed save is there once, nothing left behind.

This shows that a crash of `control` does no harm. It says nothing about a power cut.

## The page "Try to break it"

**Job:** a stranger sees in ten seconds what was tried against Wishtree, what stopped it, and what nothing stops. One HTML file, made from
result files that are stored in the repository. **It runs nothing.** It is for the project's public page, so nothing on it may need a
server of ours. **Code:** `evidence/break-it/page`. **Tests:** `python3 evidence/break-it/test_page.py`.

```bash
evidence/break-it/page --out break-it.html \
    --golden  evidence/golden-3/results/golden-3-2026-12-24-054254.txt \
    --attacks evidence/attacks/results/live-2026-12-24-0625.json \
    --attacks evidence/attacks/results/offline-2026-12-24-0539.json \
    [--kills FILE]...
```

| Exit code | Meaning |
|---|---|
| 0 | The page is written, and every run was as expected |
| 1 | The page is written, and it says in a card what was not as expected. Nobody publishes such a page without reading it |
| 2 | Nothing is written and an older page stays as it is: a file can't be shown, a run did not end, or no `--attacks` file was given. The reason names the file |

**Three parts, in this order.** The files of one part come in the order of the command.

1. **A hostile version.** One group for each `--golden` and `--attacks` file, and in it one card for each attack.
2. **A dead controller.** One card for each kill in each `--kills` file. Without a file, the part says "No run is stored in the repository yet."
3. **A broken version.** One sentence: the planted faults are not measured yet (#53). It gets cards when there are results, and that is a new piece of work.

**A card** has the sentence of the attack as its heading (`h3`), and that is its largest text: a judge has ten seconds. Under it stands
what happened with every defence on. A card names no file. Each group says once, in one line: "Recorded", the date of the run, "on virtax"
with its version or "without virtax" with what the file says about the fake, the first 12 characters of the commit, and the name of the file.

| State (`data-state`) | With every defence | The switch |
|---|---|---|
| `stopped` | "Stopped by" and the defence | A checkbox with a label. Checked, the card shows "Works without" and the defence, and "In a test program. The real control has no such switch." Not checked when the page opens |
| `still-works` | What the file's table says, for example "STILL WORKS: we have no defence" | None |
| `not-shown` | Stopped, but no run shows by what, or not tried | None |
| `not-as-expected` | "IT GOT THROUGH THE DEFENCE", or what else was not as expected. A defence that the file does not show to matter is not named | None |

- **An `--attacks` file** is a result of `evidence/attacks/run.sh` or `live.sh`. The page says about each attack what `evidence/attacks/show`
  says about that file: the same attacks in the same order, the same words, the same "stopped by". A file that `show` refuses (exit code 2)
  is refused here. So there is one place for the words of an attack and of a defence.
- **A `--golden` file** is a result of `apps/control/tests/golden_3/live.sh`. A line `ok` means that what the line says happened, and
  `FAILED` that it did not. The file has to end with `ended with:` and a code, and to have as many checks, and as many failed ones, as its line `N checks, M failed` counts. An attack is
  stopped by the fewest defences that have to be off for it to work. If one is enough: "Stopped by the end of its page". If two have to be
  off together, either of them is enough: "Stopped by the machine named in the pass or our signature", and "Works without both". An attack that
  works with no set of defences off is `not-shown`: "Gets nothing, also with every defence off". An attack with two different fewest sets is refused.
- **A `--kills` file** has the same form: a head with `command:`, `commit:`, `date:` and `virtax:`, parts that begin with `== title (after N s)`,
  lines `ok` and `FAILED`, a line `N checks, M failed`, and `ended with:`. Each part with `kill -9` in its title is a card: the title as its
  heading, its checks as a list, `held` or `failed` as its state. The group's line also has "N checks, M failed". **No time of a run is on the
  page:** they come from a VM on a busy desktop. `apps/control/tests/copy-switch-live.sh` does not store such a file yet. Until its owner
  adds that, the page has no kill on it. The tests use a file put together by hand from the printed output of one run, and that file says so.
- **The counts at the top** are counted from the cards: attack scenes, stopped, still works, not shown by what, not as expected, kills.
- **If a file has X10,** the page says in one sentence that X10 works in a machine that several people share, and that this is why a version
  is shared only after a review.
- **It says "This page runs nothing"** and that every card is a recording. Its title is "Try to break it · Wishtree".

| Words on a card | Name in the file |
|---|---|
| Use Ben's pass while his page is open | `PassOfAnother` |
| Show a pass that we never signed | `MadeUpPass` |
| Show a made-up pass that says Ben uses Ana's machine | `MadeUpPassForItself` |
| Ask for data without a pass | `NoPass` |
| Ask for Ben's work with Ana's own good pass | `DataOfAnother` |
| Use a pass after its page has ended | `OldPass` |
| the machine named in the pass | `MachineNamed` |
| our signature | `Signature` |
| the end of its page | `PageEnd` |
| the rule that no pass means no data | `PassNeeded` |
| the app's rules in the data service | `Rules` |

**Safe to put anywhere.** No script, no picture, no form, no link that leaves the page, no address of another server, one `style` element
and no `style` attribute. Text from a file is shown as text. The same files give the same page, byte for byte: it holds no time of its making.

**Marks for the tests,** so that the look stays free: a group is `data-source="<file name>"` with its line in `data-recorded`; a card is
`data-attack="<X3b or the name in the file>"` with `data-state`, its verdict in `data-with` and, if it has a switch, in `data-without`; a
kill is `data-kill`; the parts are `data-part="attacks"`, `"kills"` and `"faults"`; each count is `data-count="scenes"`, `"stopped"`,
`"still-works"`, `"not-shown"`, `"not-as-expected"` or `"kills"` and begins with its number; the sentence about X10 is `data-note="shared"`.

**To look at before it is merged,** because no test sees it: the page in Chromium and Firefox at 1920, 1280 and 390 px, light and dark, with
a switch pressed by hand and with the keyboard. At 1920x1080 the first screen shows the heading, the counts and the first row of cards.

## The numbers in the README

**Job:** a number in the table "What ran, and what didn't pass" of [README.md](../../README.md) can't be other than what the stored run says. An
agent once compared them by hand and found four mistakes that nobody had seen. **Code:** `evidence/check-readme`, Python without packages.
**Tests:** `evidence/test_check_readme.py`, which also checks the README itself, so `scripts-test/run` turns red with it.

```bash
evidence/check-readme [--root DIR]      # DIR/README.md against the files below DIR. Without it: this repository
```

- **A number** is written in digits, or is one of the words one to ten, sixty and twice, in a cell of that table. Not the ones in the address of a link, and not
  the name of a release ("release 1"). Only this table is read.
- **It is counted in the raw file,** never read from a text about it: no README.md, no RESULT.md, no printed or stored summary. If a raw file has a
  sum of its own ("35 checks, 1 failed") that doesn't fit its lines, that is an error too.
- **One line for each number,** in the order of the table, below `== ` and the first cell of its row as plain text: `    ok` or `FAILED`, the number as the README has it, what was counted, what that is,
  and the raw file from the root. The last line is `N numbers, M failed`.
- **Exit code 0** if every number is the counted one, otherwise 1. Also 1, with a line `FAILED` that says why, and never a Python error: a row that has no raw file here, a number
  that nobody counts, words around a number that the command no longer finds, a raw file that is missing or can't be read, no such table.

| Row | Raw file | Counted there |
|---|---|---|
| An update | The file that the row links to, and its `-pages.txt` and `-saves.txt` | Lines `ok` and all checks. In the ledger's row of the update: the wishes, those that git or the AI moved and whose new version runs at the end, and those that the owner said yes to. Saves that were `saved`. Pages, the `broken` ones, and the people who were `told-of-the-update` |
| A hostile version | `evidence/golden-3/results/golden-3-*.txt` | Checks in each run, the runs, the attacks, and those that work with no set of defences off |
| 29 attack scenes | The three files in the example of "Try to break it" | The cards of that page, by state |
| Ten wishes | `evidence/ten-wishes/run/wish-*/result.json` and `judge.json`, `second-judge/answers.json` | Wishes, those that ended as `checked`, lines, lines that are right and wishes that are right in every line, for each judge |
| The same ten sentences | `evidence/first-test-2/run/wish-*/`: `move/result.json`, `move/try-*/result.json`, `judge.json`, and `build-1/check.json` | Wishes, those that were moved without losing a right line, the right lines of these and all of them. Wishes that weren't moved because a step with the old label failed |
| Faults that we planted | The one file in `evidence/faults/results/` that the command names, and `evidence/plans/faults.md` | Faults, those that some test notices, harmless changes, those that the comparison stops. Planned lines |
| A real app, Pixelfed | `experiments/pixelfed/vm/results/try-*.txt` | Runs without a `FAILED` in which the updated fork shows what was saved with the wish |

**Three numbers are set and not counted:** our target of 9 (`evidence/first-test-2/PLAN.md`), the two hostile versions of X11c (the name of that attack in
its file), and the one wish and one update for Pixelfed (the releases named in its files). They are compared with where they were set.

When a row gets a new run, its raw file changes here, in the command and in the README together.

## Done when

- [ ] One command repeats each experiment, and the README lists them.
- [ ] Every number in the README and the video points to a file in `evidence/`.
- [ ] `evidence/check-readme` finds every number of the README's table "What ran" in the raw files.
- [ ] Every attack has both runs: defence on, defence off.
- [ ] The page "Try to break it" is made from the stored results, and `evidence/break-it/test_page.py` passes.
