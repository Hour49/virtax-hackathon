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
| Best possible | whatever is cheapest for each pause alone, by somebody who knows when it ends |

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
- If all places are taken, the fork that was idle longest sleeps. If all are held by leases, the visitor is turned away and counted.
- **Best possible has room for everybody,** and pays nothing after somebody's last click. So it is a line that nothing can go under. If room was short, not even the best choice could reach it, and the output says "out of reach".
- The memory that all forks share is the same for every choice and is not counted.

**What is published,** for each file by itself and never as a sum, so that a good file can't hide a bad one: the seconds awake and asleep, how many visits waited for a wake, for a new fork or were turned away, the time that all people waited together, the cost, and one sentence: "The rule beats both fixed choices", or "The rule does not beat: ..." with their names. A draw is no win. The same with a waited second at a quarter and at four times its price, because that price is our choice.

**It can go against us, and it does somewhere.** Somebody who comes back every 8 minutes is served better by always keeping, and somebody who never comes back by always deleting. In the rush with the high price, even the guesses from before cost less than the rule (4,549 against 4,974 GiB x seconds). That is a calculation with invented clicks, not a measurement.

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

## Done when

- [ ] One command repeats each experiment, and the README lists them.
- [ ] Every number in the README and the video points to a file in `evidence/`.
- [ ] Every attack has both runs: defence on, defence off.
