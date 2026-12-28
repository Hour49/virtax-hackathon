# 01. Fleet: machines, forks and cleanup

**Job:** give the right machine to a request, keep the cost down, and never leave anything behind.
**Code:** `crates/fleet`, `crates/adapters/virtax`. **Needs:** nothing. **Everyone else needs it.**

## What it offers the rest

| Operation | Result |
|---|---|
| `build_base(release, school)` | A clean point of this release's main app. The caller has made `school` first: the clean point of a database with this release's schema and the invented school, for test worlds. A release is never recorded without it. The points of two releases exist side by side during an update |
| `workspace(from_point)` | A machine for building a change, with test data only |
| `publish(version, from_point)` | A clean point for a new version, made from a fresh build that no person has used |
| `lease(version, person)` | For the main app: `lease(release)`. A machine that is ready to answer, and a **lease** on it. The machine cannot be put to sleep or removed until the lease is given back |
| `trial(version, person)` | The same, for a version the person is only trying |
| `copy_world(update, version)` | Machines for one test world |
| `free_room()` | How much is free now, in declared sizes, and how large an app machine and a database are. An idle fork that is awake is not free. What such forks take is a second number beside it: whoever may put them to sleep adds it. It is only a look, reserves nothing and puts nobody to sleep |
| `retire(world, version or release)` | Everything of it is gone |
| `retire(old forks)` | The private machines of these people from before their epoch of now. Called after a switch |
| `retire(all worlds of a wish or an update)` | Also a half-made one that nobody could name after a crash. Every wish check and every update test begins with it |

**The fleet never decides which release is live.** Only the live database knows that ([05](05-update-tester.md), "One moment decides"). Whoever asks for a machine of the main app names the release. Otherwise two places would hold the same fact, and a crash between them would make them disagree.

## How a fork is made

1. Write the operation to the ledger. Its ID becomes a label on everything below.
2. Create a private network.
3. Copy the point's boot disk with our own label. We do not use the SDK's shortcut `boot_disk()`, because a crash can leave its copy without our label.
4. Create the machine from the point, with `Egress::Nothing` and a **complete** set of labels. A fork otherwise inherits the labels of its point. Everything that we make also has a name, like `yours-fork-1f2e3d4c-5`, so that `vx machine list` says what it is: the kind, eight letters that all things of one operation share, and the step. The names are for people, and we search by the labels only. A guest can read the name of its machine, so the name holds nothing of a person or a wish: the letters come from a hash.
5. Wait for "arrived", then for the app's health page. **"Running" does not mean reachable:** a new fork wakes up with the address of the machine it was copied from, and gets its own a moment later. In our live test the first answer came about 150 ms after "running" (seen in a nested VM, no measure of virtax's speed). A call that starts earlier can keep the old address and then never gets an answer. Waiting longer doesn't help, a new try does. **Our own calls don't have this problem:** they go through virtax's tunnel, which names the machine by its ID and not by its address, so they can't reach another machine either. It stays true for calls that a guest makes. And "running" doesn't mean that the app listens yet: a clean point is taken only after the health page answered, or every fork of it starts with an app that isn't there. So the first two tries without an answer have a short time limit (0.3 seconds as a starting value), and we ask again. **An app can also be slow:** each later try gets 10 seconds, which is what the test of a wish gives the same page. There are only two short ones, because the app goes on with a question that we gave up, and its machine has one processor: with five short ones and longer and longer ones after them, a page that computes for 3 seconds never got to its end (measured with the class app in a container, 24 December 2026). All of it stays inside the 30 seconds that a start may take. A try that nobody listens to doesn't count, and is repeated after 0.3 seconds.
   **If virtax loses the new machine meanwhile, that is trouble of the platform,** and whoever asked may try again. "Not built" means that the point is not there.
6. Write the machine into the ledger with its world, version, person and epoch. **Only now can it receive a request or read data.**

A fork continues with the memory of its point. The point must therefore hold no person's data, no open database connection and no pass. All forks of a point also share `/etc/machine-id`, so the app must not use it as an identity. A random number generator that was already running in the point can give the same numbers in every fork, so IDs that must be unique come from `control`.

## Life of a private fork

```text
 (none) -> starting -> running -> draining -> sleeping -> waking -> running
              |           |                       |
              +-----------+-----------------------+--> retiring -> gone
```

- **`draining`** starts only when no lease is open. A request that arrives meanwhile waits, and the fork is woken once for all of them.
- **A lease lasts until the whole answer is sent,** not until the first byte.
- **A fork can finish a call that its template had begun,** with the template's name in it. So nothing that a guest read before the clean point says who it is. Only its address does, through `WhoIs`.
- **A lease that is given up counts as finished,** for example when the visitor leaves. The guest may still be working, but its pass ends with the page request ([02](02-data-service.md)), so it can't reach data any more.
- **`unknown`:** we got no answer to a call. The machine gets no requests until we have looked it up.

- To retire a machine, we first stop giving out leases and wait until the last one is back. **Only then** does it become `retiring`, which refuses all data, and is removed with its disk and its network. If a lease does not come back in time (30 seconds as a starting value), the machine is retired anyway.
- **A machine that the platform reports as failed is not waited for.** It can't send an answer any more, so its leases protect nothing. It becomes `retiring` at once, which also refuses its data requests, and the next request gets a new machine. A slow answer or an unanswered health question is not a failure: only the platform's own report counts.
- A fork never changes its person or its version. A new version means a new fork.

## Smart forks

An idle private fork is kept until the memory that it has used costs as much as bringing it back. Then it sleeps, and later it goes. **The rule decides cost and never safety:** it can't move anybody to a shared VM, and what must be retired is decided elsewhere. Code: `crates/fleet/src/policy/`.

**Everything has one unit: bytes kept for a time.** A fork can be in three states, and each has a price for holding it and a price for the next visit:

| State | Holding it for a time | The next visit |
|---|---|---|
| Awake | time x (its memory + its size on disk / 50) | nothing |
| Asleep | time x its size on disk after one more sleep / 50 | the wait for a wake |
| Gone | nothing | the wait for a new fork |

At every moment the fork is in the state that would have been cheapest if the visitor came right now. The longer nobody comes, the further down in the table that is. That gives two times, counted from the last use:

```text
size(n)       =  disk + n x what one sleep adds           after n sleeps, awake or asleep
sleep after   =  price of a wake                          / (memory + size(n) / 50 - size(n + 1) / 50)
remove after  =  (price of a new fork - price of a wake)  / (size(n + 1) / 50)
price of a wait  =  seconds x what one second of waiting is worth
```

If a fork would be removed before sleeping has paid off, it doesn't sleep any more, and it is removed after `price of a new fork / (memory + size(n) / 50)`. All times are rounded up to whole seconds.

**Each sleep makes the next one dearer.** In both of our runs each sleep of a fork that had answered one page since the last one took 192 MiB more on the disk, and removing the fork gave all of it back. So the rule counts the sleeps of each fork, and one that has slept often is removed and not put to sleep again. Nothing of a person is in a fork, so removing one loses nothing: the next visit gets a new one from the clean point.

**The 192 MiB are an estimate for a fork that writes little,** and can be wrong in both directions:

- **Too low for a fork that writes a lot.** After 80 MiB more were written into its memory, a sleep took 256 MiB, in all three forks that we tried. Nothing in the rule notices that, so such a fork is kept longer than it is worth. The most sleeps that a fork gets, seven, are the same for it.
- **Too high where virtax merges.** While a fork is awake, virtax can merge layers of its memory and give a part back. One fork that slept twelve times got 320 MiB back twice, right after it woke from its 6th and from its 11th sleep, and held 1,728 MiB at the end, where the count says 2,368. Then a fork is removed a little early, which costs one wait for a new one and never loses anything.

We model neither: we saw the merges twice, in one run, and virtax doesn't say how much one machine has written.

**Why this rule:** it needs no data about people, and it has a promise. However late the visitor comes, this pause has cost **at most twice** as much as the best choice for it of somebody who knew the time of the visit. What the fork cost while it was held is exactly the lowest line at that moment, and the way back is never dearer than that line. The idea is known from putting computers and disks to sleep. The promise holds while room is not short, and the regular work adds up to a minute to each time, because it comes once a minute.

**The promise is for each pause by itself, not for a whole day.** A sleep makes everything after it dearer, and the rule doesn't know how many pauses will follow. Somebody who comes back eight times, each time just after the fork fell asleep, costs 2.05 times the best possible (195,801 against 95,706 MiB x seconds, worked out in `apps/bench/src/policy/tests/by_hand.rs`).

### The facts

| Fact | From | If it is missing |
|---|---|---|
| Is it awake? | The ledger's row. In the states between, virtax's `phase` (`lifecycle.rs`, `tidy_one`) | No answer: the fork is left alone until the next pass |
| Open leases | The fleet's own count (`activity.rs`, `Leases::open`) | It can't be. After a restart all requests are gone, and so are their leases |
| Last use | The end of the last lease, in memory and at every pass in the ledger (`activity.rs`, `last_used`) | After a crash up to a minute too old: the fork sleeps a minute early. A clock that went back counts as "not idle" |
| The time | An input. The rule never reads a clock | |
| How often it slept | The ledger's row (`MachineRecord::sleeps`), so it survives a restart. It goes up **before** virtax is asked to put the fork to sleep. A machine that is found asleep although its row doesn't say so counts as one more: stopping the VM puts every machine to sleep | After a crash or an error of virtax it can be too high, and the fork goes sooner. A row from before we counted has 0, which is too low |
| Memory of a fork, size on disk, both waits | Settings (`policy::Costs`), from measurements | **A number that nobody measured counts as the most that it can be,** and is named below |

**virtax doesn't say how much memory one machine has used.** The port `Capacity` has only numbers for the whole server (`ports/platform.rs`, `Room`), because the crate (0.1.19) says for one machine only how much it was given, and what is in use only for a whole server. The tool `virtax-module-look` knows it, but it is not in virtax's release, and we use it for measurements only. So the costs are the same for every fork, and all that tells two forks apart is how long they were idle and how often they slept. That is less than the word "smart" promises. What it gives over the guesses is that the times follow from measured numbers, and the promise above.

### What keeps a fork awake

**A lease, and only a lease.** The rule never touches a fork that has one. So whatever must keep a fork awake has to hold a lease:

- **A page that is being answered** holds one until the whole answer is sent. This is built.
- **A page that stands open in a browser** holds nothing, and nobody can know that it is there: it has no connection to us, our pages have no script, and a closed tab doesn't say goodbye. Its fork goes to sleep like any other, and the next click waits for the wake.
- **A text that somebody is writing** is in their browser and not in the fork. Only the router could guess it: it gave out a form ID that has not come back (`router/views.rs`, `issue_form`). It doesn't hold a lease for that today. **Nothing gets lost by it:** the form ID is in the router, a sleeping fork keeps its memory, and a new one takes the save as well. The save only waits a little longer.

Whoever builds a lease for a text needs a limit of time for it, or a forgotten tab holds a fork for a day. And `retire` must not wait for such a lease, or each one holds up a switch for 30 seconds.

### When room is short

Limits come before the rule (see "Room"). The fork without a lease that was idle longest goes to sleep first, also before its time, and with the same time the lower ID. If it has slept so often that another sleep isn't worth it, it is removed instead, which makes the same room. Its person then waits for a new fork and not for a wake. Every fork has the same declared size, so only the time decides the order. If all the others have a lease, the visitor sees the short "starting your version" page.

### What the numbers give

All from virtax 0.1.19 in a nested VM on a desktop, with a stand-in for the app or a tiny program, but for the third run under "Size of a fork on disk", which had the class app. **The times are not for publishing.** The memory is, with these words and the run count ([the rule](../../spikes/live/README.md)):

| Number | Now | From | Still to be measured |
|---|---|---|---|
| Memory of one more fork | 22 MiB | 21.0 / 21.8 / 23.7 in three runs, after 100 pages, by the server's memory: `spikes/live/results/g2-forks-256M-{5,10}-health-run{1,2,3}.json`. virtax's own count says 7.9, without what lies outside of the guest. We take what the server really loses | E1, with the class app |
| Size of a fork on disk | 64 MiB, and 192 more for each sleep | **Measured in two runs, on a busy computer:** three forks with four sleeps each (`evidence/machines/tries/sleep-small-2026-12-24-73f893a5.json`) and one fork with twelve (`evidence/machines/tries/often-2026-12-25-5f44be55.json`). Every sleep with one page before it took 192 MiB more in virtax's pool, and one after 80 MiB of writing took 256. Removing the fork gave back everything, half an hour asleep nothing. A third run read only the sum: 768 MiB more for four machines that slept once each (`evidence/everybody-home/README.md`). Awake, virtax merged layers twice and gave back 320 MiB each time. So it is an estimate for a fork that writes little. The pool counts in places of 64 MiB, so it is the room that a fork takes, not what is written in it | How much the class app writes between two sleeps, and how often virtax merges, in more than one run |
| Wake | 112 ms | The highest of 67 to 112 in three runs with a tiny program, without a page: `infra/README.md`, "Times". There is no raw file | E2: first page of a woken fork, less that of a running one. Our two runs of sleeping forks, both on a busy computer, don't agree if waking is faster than a new fork: `evidence/smart-forks/README.md` |
| New fork | 294 ms | 244 / 294 / 599 in 40 runs, from copying the disk to the first answer: `spikes/live/results/again/first-out-200ms-run1.json` | E2: first page of a new fork, less that of a running one |
| Disk against memory | 50 to 1 | A guess | It is a price, not a measurement |
| One second of waiting | 1 GiB for one minute | **Our choice.** No measurement can give it | E5 is also run with a quarter and four times of it |

With these, a new fork sleeps after **379 seconds** (6 minutes) and goes after **2,184 seconds** (36 minutes), in place of 10 minutes and 24 hours. Each sleep shortens the second time:

| Slept before | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|---|
| Sleeps after | 379 s | 379 s | 379 s | 379 s | 379 s | 379 s | 379 s | not any more | not any more |
| Goes after | 2,184 s | 1,248 s | 874 s | 672 s | 546 s | 460 s | 398 s | 361 s | 335 s |

**So a fork sleeps at most seven times.** More than that happens only if somebody else puts it to sleep. How much hangs on the numbers that are least certain:

| Memory of a fork | Each sleep adds | Sleeps after | Goes after, never slept | Goes after, slept 3 times | Sleeps at most |
|---|---|---|---|---|---|
| 22 MiB | 192 MiB | 379 s | 2,184 s | 672 s | 7 times |
| 22 MiB | 64 MiB | 333 s | 4,368 s | 1,748 s | 25 times |
| 22 MiB | nothing | 313 s | 8,736 s | 8,736 s | without a limit |
| 8 MiB | 192 MiB | 1,655 s | 2,184 s | 869 s | once |

So these times are worth as much as two runs on a busy computer. **They may be published only as what our rule gives with today's numbers,** never as something measured. The front page says it like that.

**What the rule leaves out:** the work of writing a fork to the disk, and the visitor who comes while it is just falling asleep. Falling asleep took 2.7 to 6.7 s in six runs of our adapter, and 0.2 to 0.5 s with a tiny program.

## Room: how many machines fit

virtax starts a machine only if **both** are true ([source](https://github.com/boxd-sh/virtax), `cluster/src/apply/place.rs`, version 0.1.19):

1. The server's free memory is at least the machine's **declared** size.
2. The declared sizes of all running and paused machines stay under the server's memory times the **overcommit ratio**. The default ratio is 2.0.

So forks that share memory use less, but each one still counts in full for the second rule. A sleeping machine does not count.

| Setting | Starting value | Why |
|---|---|---|
| App machine | 1 processor, 256 MiB. Enough for a stand-in app in the first live test, to be confirmed with the real one | A fork has the size of its point, so this is fixed before the first point |
| Database machine | 512 MiB | Worked with a small Postgres 17 in the first live test. A large database was not tried |
| Overcommit ratio | 1.0 | Hostile code can fill all the memory it was given. A run with 2.0 is a separate, booked experiment |

**First live test** (virtax 0.1.19 in a nested VM with 8 GiB on a desktop, stand-in app, ratio 1.0, one run for each size): 30 forks of 256 MiB or 15 of 512 MiB ran at once. The declared size was the limit: the 30 forks really used about 770 MiB together. The database and the test worlds also need their share of this room. **Changing the ratio changes the worker, and every machine must be stopped or asleep for that.** We choose it when we install virtax.

The fleet keeps its own count and reserves room **before** it starts or wakes a machine, so many requests at once cannot go over the limit.

## After a crash

`Recovery::pass` runs at start and then every few minutes. The regular work (`Tidying`) calls it where it calls `tidy` now. It runs beside people's requests: requests don't wait for the first pass, and no pass waits for a request.

1. Every operation of the fleet that began and did not end is ended: a removal is finished, everything else is undone (`tidy`). `control` also does this point in the middle of its start, but only if it would give up otherwise, because half-made machines can have the room that a way back of the live database needs ([05](05-update-tester.md), "6. Switch").
2. We list all machines, points, disks and networks with our mark, and **then** read the ledger: first the operations, then the rows.
3. What is left over is removed (the table below). **Something without our mark is never touched.** The mark belongs to one ledger: it ends with a random name that the ledger got at its first use, so two programs with the same settings don't remove each other's machines. A copy of the ledger file has the same name, so only one of the two may ever be used. Two programs on the same file would finish or take back each other's work, so `control` and `first-database` lock an empty file beside it (`.in-use`), and the second one does not start. The operating system holds the lock, so a killed program leaves nothing behind.
4. A machine that has a row and is in no list is asked how it is. Only "it does not exist" counts. Then its row becomes `gone`, and its disk and its network are removed. The live database's row is never changed, by this comparison or by `tidy`: its loss is only reported. While a way back of the live database is not over, the row of the old one says `retiring`, and its disk is the only place beside the point that still has what people saved. So only the way back itself removes it, once the new machine runs (`LiveMachine`), and it is repeated until it is through.
5. A base, a test school or a version whose point is gone is reported. Only whoever made the point can make it again.

If something fails, the pass goes on with the rest, and its result names what was not looked at or not removed. Without the ledger, nothing is removed.

**How a leftover is told from something that is just being made.** No clock takes part. The plan of an operation is in the ledger before it makes anything, and its rows are there before it is done. So with the lists read first, the ledger can explain everything in them. The first line that fits counts:

| What we see | What happens |
|---|---|
| A row that is not `gone`, a base or a version names it | It stays |
| It is the live database's machine, or has the label of the operation that made that machine | It stays |
| Its operation has not ended | It stays, whoever runs it |
| It is the point of a finished `publish`, and this run of `control` still remembers it, or `publish` is about to answer, or an open operation has it as the result of a step | It stays: somebody is about to save it |
| Its operation is the fleet's own | It is removed. This also covers what appears late, and the second of two |
| Its operation is of another package and is done | It stays. That package looks after it |
| Its operation is of another package and was undone, or the ledger does not know it | It is removed, but never a point |
| Its label can't be read | It is removed, but never a point, once all operations have ended that were open when we first saw it. Later ones could not have made it |

The last two lines could hit the live database, which an undone switch may have made. So `LiveDatabase` is asked first. If it gives no answer, or the label of its machine can't be read, nothing of these two lines is removed. Points in them are never removed, because one of them could be the point that an update goes back to.

`retire(version)` finds the points of that version in the same way: the label of a point leads to its `publish`, and that names the version. So it also removes a point that nobody saved.

## Failures

| What happens | What we do |
|---|---|
| No answer to a create call | The operation stays open and the machine is `unknown`. We search by label. An empty list is not proof, because the machine can still appear. We try again under a **new** operation, and remove the old machine if it shows up later |
| A wait for a disk or a point ends | That is no success yet: virtax also ends the wait when it **failed**. We read the state every time |
| Two disks are made from a new image at the same moment | virtax can write the image twice and leave a broken copy, and then no machine starts from it (seen in 2 of 4 rounds with a 550 MB image). We make these disks one at a time. This covers one `control` process, so a second one must not start while the old one still ends |
| A point fails before it is ready | Remove it and capture again, twice at most |
| The platform reports a machine as failed | Retire it at once, also with open leases, and start a new one. In a test world: `CannotStart` |
| We remove a machine that is just falling asleep | Let it fall asleep first (2.7 to 6.7 s in six runs). A stop in the middle took 30 s |
| No room | Sleep an idle fork, then try again. Otherwise tell the user |
| No room for the live database on its way back | The switch removes all test worlds at once and tries again ([05](05-update-tester.md), "6. Switch"). It takes no fork away from a person |
| A woken fork has an old epoch | Retire it and start one of the current version |

## Done when

- [ ] A person gets a fork, and it answers a page.
- [ ] Two people on one version get two forks on two networks.
- [ ] A fork sleeps, wakes and still works. An idle fork is deleted in the end.
- [ ] Killing `control` after every step of "make a fork" leaves nothing behind after a restart.
- [ ] The number of running forks never goes over the limit, also with many requests at once.
- [ ] A fork with an open request is never put to sleep, in every order of sleep, request and crash.
- [ ] A machine that appears after its create call timed out is found and removed.
- [ ] The port tests pass on the fake and on virtax.
