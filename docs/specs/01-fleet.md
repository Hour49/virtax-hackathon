# 01. Fleet: machines, forks and cleanup

**Job:** give the right machine to a request, keep the cost down, and never leave anything behind.
**Code:** `crates/fleet`, `crates/adapters/virtax`. **Needs:** nothing. **Everyone else needs it.**

## What it offers the rest

| Operation | Result |
|---|---|
| `build_base(image)` | A clean point of the main app |
| `workspace(from_version)` | A machine for building a change, with test data only |
| `publish(workspace)` | A clean point for a new version, made from a fresh build |
| `machine_for(version, person)` | A machine that is ready to answer |
| `copy_world(update)` | Machines for a test world |
| `retire(world or version)` | Everything of it is gone |

## How a fork is made

1. Write the operation to the ledger. Its ID becomes a label on everything below.
2. Create a private network.
3. Copy the point's boot disk with our own label. We do not use the SDK's shortcut `boot_disk()`, because a crash can leave its copy without our label.
4. Create the machine from the point, with `Egress::Nothing` and a **complete** set of labels. A fork otherwise inherits the labels of its point.
5. Wait for "arrived", then for the app's health page.
6. Write the machine into the ledger with its world, version, person and epoch. **Only now can it receive a request or read data.**

A fork continues with the memory of its point. The point must therefore hold no person's data, no open database connection and no pass. All forks of a point also share `/etc/machine-id`, so the app must not use it as an identity.

## Life of a private fork

```text
 (none) -> starting -> running <-> sleeping
              |           |           |
              +-----------+-----------+--> retiring -> gone
```

- `retiring` refuses new requests, lets running ones finish, then removes the machine, its disk and its network.
- A fork never changes its person or its version. A new version means a new fork.

## Smart forks

When a fork has no open request, connection or draft, a pure function decides:

```text
keep running    while  idle time x private memory  <  cost of waking it
then sleep      while  sleeping time x stored size  <  cost of starting a new one
then delete
```

- The costs come from settings, and the settings come from our measurements. Before First test 1 they are guesses and are named so.
- **Limits come first:** at most N running forks and M GB in total. When full, the fork that has been idle longest goes to sleep. If none is idle, the visitor sees a short "starting your version" page.
- The decision gets the time as an input. It never reads a clock.

## After a crash

At start, before any request is served:

1. List all machines, points, disks and networks with our labels.
2. Compare them with the ledger.
3. An unfinished operation is finished if every later step is safe to repeat. Otherwise it is undone.
4. Something with our label that the ledger does not know is removed. **Something without our label is never touched.**

## Failures

| What happens | What we do |
|---|---|
| No answer to a create call | Search by label first. Create again only if nothing is found |
| A point fails before it is ready | Remove it and capture again, twice at most |
| No room | Sleep an idle fork, then try again. Otherwise tell the user |
| A woken fork has an old epoch | Retire it and start one of the current version |

## Done when

- [ ] A person gets a fork, and it answers a page.
- [ ] Two people on one version get two forks on two networks.
- [ ] A fork sleeps, wakes and still works. An idle fork is deleted in the end.
- [ ] Killing `control` after every step of "make a fork" leaves nothing behind after a restart.
- [ ] The number of running forks never goes over the limit, also with many requests at once.
- [ ] The port tests pass on the fake and on virtax.
