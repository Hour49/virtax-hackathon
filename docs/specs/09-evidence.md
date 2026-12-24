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

### E5: the smart fork rule on the same clicks

A program without a clock and without virtax plays a file of clicks once with each choice. Code: `apps/bench/src/policy/`, and the program is `e5`. It asks the same functions as the product (`yours_fleet::policy`), so it can't flatter a copy of them.

| Choice | An idle fork |
|---|---|
| Always keep | stays awake, unless its place is needed |
| Always delete | goes at once |
| The guesses from before | sleeps after 10 minutes and goes after 24 hours, looked at once a minute |
| The rule | [01](01-fleet.md), "Smart forks", looked at once a minute |
| Best possible | whatever is cheapest for the whole file, by somebody who knows when everybody comes back. Not for each pause alone, because each sleep makes later pauses dearer |

**The clicks.** One JSON object on each line. The first one says what the file is, and the others who opened a page when, in seconds from the beginning and in this order:

```text
{"format": 1, "origin": "invented", "about": "...", "ends": 86400}
{"at": 28200, "who": "p01"}
{"at": 70765, "who": "p01", "until": 71365}
```

`until`: so long something keeps the fork awake (a lease). `origin` is `invented` or `recorded`, there is no other and no default, and every output repeats it. A wrong line refuses the whole file. No names of real people: `p01`.

**We have no recorded clicks.** So there are three invented files, made by `clicks/make.py` before the rule was built. They are not changed to make the rule look better:

| File | What |
|---|---|
| `lonely-user` | One person, three visits in a day |
| `school-day` | 24 pupils, each in three of four lessons, and homework in the evening |
| `rush` | 40 people in three minutes, with room for 25, and then nobody |

**How it is counted.**

- A click takes no time. At the same second, clicks come before the regular work.
- The first visit of each person needs a new fork with every choice, and it is counted.
- If all places are taken, the fork that was idle longest sleeps. With the rule it is removed instead if it has slept too often. If all are held by leases, the visitor is turned away and counted.
- **Best possible has room for everybody,** and pays nothing after somebody's last click. So it is a line that nothing can go under. If room was short, not even the best choice could reach it, and the output says "out of reach".
- The memory that all forks share is the same for every choice and is not counted.

**What is published,** for each file by itself and never as a sum, so that a good file can't hide a bad one: the seconds awake and asleep, how many visits waited for a wake, for a new fork or were turned away, the time that all people waited together, the cost, and one sentence: "The rule beats both fixed choices", or "The rule does not beat: ..." with their names. A draw is no win. The same with a waited second at a quarter and at four times its price, because that price is our choice.

**It can go against us, and it does somewhere.** Somebody who comes back every 8 minutes is served better by always keeping, and somebody who never comes back by always deleting. In the rush with the high price, even the guesses from before cost less than the rule (4,572 against 4,977 GiB x seconds). And on the school day with the low price, always deleting costs less (6,597 against 8,191). That is a calculation with invented clicks, not a measurement.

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
    --attacks evidence/attacks/results/offline-2026-12-24-1507.json \
    [--kills FILE]... \
    [--faults evidence/faults/results/2026-12-24-125242.json]
```

| Exit code | Meaning |
|---|---|
| 0 | The page is written, and every run was as expected. A planted fault that nobody noticed is a result and not an error |
| 1 | The page is written, and it says in a card what was not as expected. Nobody publishes such a page without reading it |
| 2 | Nothing is written and an older page stays as it is: a file can't be shown, a run did not end, or no `--attacks` file was given. The reason names the file |

**Three parts, in this order.** The files of one part come in the order of the command.

1. **A hostile version.** One group for each `--golden` and `--attacks` file, and in it one card for each attack.
2. **A dead controller.** One card for each kill in each `--kills` file. Without a file, the part says "No run is stored in the repository yet."
3. **A broken version.** The planted faults and the harmless changes of the `--faults` file, always both. Without a file, the part says that
   the page was made without one.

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
  page:** they come from a VM on a busy desktop. `apps/control/tests/copy-switch-live.sh switch` stores such a file in
  `evidence/copy-switch/results`. Until there is one, the page has no kill on it. The tests use a file put together by hand from the
  printed output of one run, and that file says so.
- **A `--faults` file** is a result of `evidence/faults/run.sh`, and a page takes one of them. `evidence/faults/show.py` says what each
  test said and which fault it noticed, so no number is written into the page. Its two halves stand beside each other and look alike: **the faults** and **the harmless changes**,
  because a test that stops everything would notice every fault, too. Each half begins with its count, and the harmless one also says about
  how many more a person is asked. A file without one of the halves is refused, and so is one with a line
  twice, without the version that a line is compared with (its right version), or with a line that has no sentence in `evidence/faults/words.json`.
- **If the run was not the usual one,** for example with `OLD_LABEL=1`, the group says its command. If a commit had "changes that are not
  committed", the line of its group says that too, for every kind of file.
- **What went wrong and is on no card** is said by its group, above the cards, after "NOT AS EXPECTED.": each `FAILED` line of a `--golden`
  file that is no attack, each `FAILED` line of a `--kills` file outside of the kills, and a run in which every check is as expected and
  that still ended with another code than 0. The exit code is 1.
- **A `note:` in the head** of a `--golden` or `--kills` file is shown by its group, after "The file says about itself:". So a file that was
  put together by hand can't pass as a run.
- **The counts at the top** are counted from the cards: attack scenes, stopped, still works, not shown by what, not as expected, kills.
- **If a file has X10,** the page says in one sentence that X10 works in a machine that several people share, and that this is why a version
  is shared only after a review.
- **It says "This page runs nothing"** and that every card is a recording. Its title is "Try to break it · Wishtree".

| Line of a `--faults` file | `data-state` | What it says |
|---|---|---|
| A fault that a test notices: it says something else than without the fault | `noticed` | "Noticed by", each such test, and what it does: stops it, or asks a person |
| A fault that no test notices | `missed` | "NOBODY NOTICED IT", and if it is stopped or asked about: that the right version is too |
| A harmless change that the comparison stops, or a check that lets the version through without the change | `stopped` | "STOPPED, a false alarm", and by which test |
| One that is not stopped so, and that the comparison asks a person about | `asked` | "A person is asked" |
| Every other one | `passed` | "Let through" |

If the same happens to the right version, the line of a harmless change ends with "also without this change". A check that stops the right
version too, as the app's own checks do for wish 5, is no false alarm about the change: the line says it in a sentence of its own.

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
kill is `data-kill`; a line of a `--faults` file is `data-line="<F01>"` with `data-state` and its verdict in `data-with`, inside
`data-half="faults"` or `"harmless"`; the parts are `data-part="attacks"`, `"kills"` and `"faults"`; each count is `data-count="scenes"`, `"stopped"`,
`"still-works"`, `"not-shown"`, `"not-as-expected"`, `"kills"`, `"noticed"` or `"false-alarms"` and begins with its number, the last two
as "4 of 5" and only with a `--faults` file; the sentence about X10 is `data-note="shared"`.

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
  the name of a release ("release 1"). Only this table and one sentence are read.
- **It is counted in the raw file,** never read from a text about it: no README.md, no RESULT.md, no printed or stored summary. If a raw file has a
  sum of its own ("35 checks, 1 failed") that doesn't fit its lines, that is an error too.
- **One line for each number,** in the order of the table, below `== ` and the first cell of its row as plain text: `    ok` or `FAILED`, the number as the README has it, what was counted, what that is,
  and the raw file from the root. The last line is `N numbers, M failed`.
- **Exit code 0** if every number is the counted one, otherwise 1. Also 1, with a line `FAILED` that says why, and never a Python error: a row that has no raw file here, a number
  that nobody counts, words around a number that the command no longer finds, a raw file that is missing or can't be read, no such table.

| Row | Raw file | Counted there |
|---|---|---|
| An update | The file that the row links to, and its `-saves.txt`. For how often it passed, all `golden-2-*.txt` beside it | Runs that ended with 0 and have no `FAILED`. Those that did not pass: before the first that passed, between the first and the last, and after the last. Lines `ok` and all checks. In the ledger's row of the update: the wishes, and those whose new version runs at the end. Saves that were `saved` |
| The same update with mistakes that we planted | The file that the row links to. For how often it passed, all `golden-2-*.txt` beside it that name a wish with a planted mistake | The wishes that it names. Those that were stopped by the comparison alone: the wish's own check and the owner's checks had passed, and the owner was never asked about that build. Lines `ok` and all checks. Runs that passed, and earlier ones that didn't |
| From a sentence to an app of your own | The file that the row links to. For how often it passed, all `golden-1-*.txt` beside it, and the `-wishes.json` of each that passed | Runs that ended with 0 and have no `FAILED`. Lines `ok` and all checks, which have to fit the two sums of the run together: the one of the people in the browser and the one of the script. In the wishes: the different sentences of all these runs, and the people, the accepted and the refused ones, which have to be as many in each run |
| A hostile version | `evidence/golden-3/results/golden-3-*.txt` | Checks in each run, the runs, the attacks, and those that work with no set of defences off |
| 29 attack scenes | The three files in the example of "Try to break it" | The cards of that page, by state |
| Ten wishes | `evidence/ten-wishes/run/wish-*/result.json` and `judge.json`, `second-judge/answers.json` | Wishes, those that ended as `checked`, lines, lines that are right and wishes that are right in every line, for each judge |
| The same ten sentences | `evidence/first-test-2/run/wish-*/`: `move/result.json`, `move/try-*/result.json`, `judge.json`, and `build-1/check.json` | Wishes, those that were moved without losing a right line, the right lines of these and all of them. Wishes that weren't moved because a step with the old label failed |
| Faults that we planted | The one file in `evidence/faults/results/` that the command names, and `evidence/plans/faults.md` | Faults, those that some test notices, harmless changes, those that the comparison stops. Planned lines |
| A real app, Pixelfed | `experiments/pixelfed/vm/results/try-*.txt` | Runs without a `FAILED` in which the updated fork shows what was saved with the wish |

**Three numbers are set and not counted:** our target of 9 (`evidence/first-test-2/PLAN.md`), the two hostile versions of X11c (the name of that attack in
its file), and the one wish and one update for Pixelfed (the releases named in its files). They are compared with where they were set.

When a row gets a new run, its raw file changes here, in the command and in the README together.

**The sentence about how fast the code came:** "The first commit is from 23 December 2026, and on the evening of 24 December there were about 191,000 lines of Rust, about 126,000 of them tests
and fakes". The two days and the two numbers may be others, the words not. It is read as plain text, and a line break is a space. Its three lines come after the table, below `== Written by AI agents`, and
count in the last line. They are checked without the table too, and the table without them.

- **The first day** is the author date of the first commit, the day as it is written there. In the output both are written as 2026-12-23.
- **The two numbers** are counted with git, at the last commit of the day that the sentence names: along the first parents of `HEAD`, the newest one whose committer date, as it is written there, is not after that
  day. A sentence that was true on a day stays true, so it doesn't turn red because the code grows. The year is the one in which that day first comes, counted from the day of the first commit on.
- **What is counted:** the lines of all `*.rs` files in that commit, and of those in `*/tests/*.rs`, `*/tests.rs` and `crates/testkit/*.rs`. A number is right if it is at most 5 % away from the counted one.
- **Red, with the reason:** the sentence is missing or there twice. All three lines are red if DIR is not the top folder of a git repository, or if its history is cut off (a shallow clone).

## Done when

- [ ] One command repeats each experiment, and the README lists them.
- [ ] Every number in the README and the video points to a file in `evidence/`.
- [ ] `evidence/check-readme` finds every number of the README's table "What ran" in the raw files, and the sentence about the first commit and the lines of Rust in the history.
- [ ] Every attack has both runs: defence on, defence off.
- [ ] The page "Try to break it" is made from the stored results, and `evidence/break-it/test_page.py` passes.
