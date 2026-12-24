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
4. Create the machine from the point, with `Egress::Nothing` and a **complete** set of labels. A fork otherwise inherits the labels of its point.
5. Wait for "arrived", then for the app's health page. **"Running" does not mean reachable:** a new fork wakes up with the address of the machine it was copied from, and gets its own a moment later. In our live test the first answer came about 150 ms after "running". A call that starts earlier can keep the old address and then never gets an answer. Waiting longer doesn't help, a new try does. **Our own calls don't have this problem:** they go through virtax's tunnel, which names the machine by its ID and not by its address, so they can't reach another machine either. It stays true for calls that a guest makes. And "running" doesn't mean that the app listens yet: a clean point is taken only after the health page answered, or every fork of it starts with an app that isn't there. So the first tries have a very short time limit (20 ms as a starting value), and we ask again.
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

When a fork has no open request, connection or draft, a pure function decides:

```text
keep running    while  idle time x private memory  <  cost of waking it
then sleep      while  sleeping time x stored size  <  cost of starting a new one
then delete
```

- The costs come from settings, and the settings come from our measurements. Before First test 1 they are guesses and are named so.
- **Limits come first** (see "Room"). When full, the fork that has been idle longest goes to sleep. If none is idle, the visitor sees a short "starting your version" page.
- The decision gets the time as an input. It never reads a clock.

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

**First live test** (virtax 0.1.19 in a nested VM with 8 GiB, ratio 1.0, not for publishing): 30 forks of 256 MiB or 15 of 512 MiB ran at once. The declared size was the limit: the 30 forks really used about 770 MiB together. The database and the test worlds also need their share of this room. **Changing the ratio changes the worker, and every machine must be stopped or asleep for that.** We choose it when we install virtax.

The fleet keeps its own count and reserves room **before** it starts or wakes a machine, so many requests at once cannot go over the limit.

## After a crash

`Recovery::pass` runs at start and then every few minutes. The regular work (`Tidying`) calls it where it calls `tidy` now. It runs beside people's requests: requests don't wait for the first pass, and no pass waits for a request.

1. Every operation of the fleet that began and did not end is ended: a removal is finished, everything else is undone (`tidy`).
2. We list all machines, points, disks and networks with our mark, and **then** read the ledger: first the operations, then the rows.
3. What is left over is removed (the table below). **Something without our mark is never touched.** The mark belongs to one ledger: it ends with a random name that the ledger got at its first use, so two programs with the same settings don't remove each other's machines. A copy of the ledger file has the same name, so only one of the two may ever be used. Two programs on the same file would finish or take back each other's work, so `control` and `first-database` lock an empty file beside it (`.in-use`), and the second one does not start. The operating system holds the lock, so a killed program leaves nothing behind.
4. A machine that has a row and is in no list is asked how it is. Only "it does not exist" counts. Then its row becomes `gone`, and its disk and its network are removed. The live database's row is never changed: its loss is only reported.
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
