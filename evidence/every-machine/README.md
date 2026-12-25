# Every machine of one run

![Each machine of the run is a line. Most are short; three go on at the end: the database, the new main app and one person's version](wide.svg)

One run on virtax 0.1.19 (25 December 2026, [output](../golden-1/results/wish-update-2026-12-25-005217.txt)): two people make a wish, one keeps it, and then
the app gets a new release. While it ran, we stored what `vx cluster events` said. This script counts those events and compares them with our ledger. It needs only Python.

```bash
evidence/every-machine/count.py       # counts, and says what doesn't fit
evidence/every-machine/draw.py        # draws wide.svg and narrow.svg again
```

```text
wish-update-2026-12-25-005217: 888 lines of virtax's events
made      101 machines, 29 before "Begin" and 72 after it, at most 16 running at once
removed   98
left      3: the database; the app of everyone, release-2; the version of parent-1
disks     111 made, 105 removed, 6 left
networks  60 made, 57 removed, 3 left
points    10 made, 7 removed, 3 left
          2 of the points are of the live database
numbers   skipped in 237 places, see README.md
every count closes
```

"Begin" is the owner's button for the update. The picture has the events from left to right in their order, **and no times**.

## What has to fit

- Nothing is made twice, removed twice or removed before it was made. Each machine ran, and stopped before it was removed.
- The machines that are left are those of our ledger, by their ids, and so are their disks and networks.
- The run also asked virtax for its lists, just before "Begin" and at the end. They don't come from the events, and the events leave as many machines, disks,
  networks and points at both moments. (A point has a disk of its own, which that list doesn't count.)
- An update begins with a point of the live database, so no machine is made between "Begin" and that point. The click has the time of another clock than the events.

If one doesn't, the script says which and ends with 1, and nothing is drawn. If a file is cut off or can't be read, or if it can't tell which disk is a point's, it
counts nothing and ends with 2. [The tests](test_count.py) take out each "made" and each "removed" in turn, and cut the file off after each line.

**Why 60 networks for 101 machines?** A person's version has a network of its own. A test world has one for its database and its app, or its two apps
([`copy_world`](../../crates/fleet/src/machines/build.rs)). Nobody uses a test world, and it is removed as a whole.

## What it doesn't show

- **Events can be missing, and nobody is told.** virtax compares its state between two looks and tells the differences, so a machine that was made and removed between
  two looks is in no line. If the connection breaks, a few lines can be skipped too. We know this from reading the source of 0.1.19, and can't tell if it happened here.
  So 101 and 16 are what virtax told of, and there can have been more. The 3 don't hang on that: the ledger and virtax's own list at the end have 3 as well.
- **The skipped numbers.** The number of an event belongs to a look: it is that of the last entry in the log of the cluster that this look took in. So a skipped
  number is an entry that changed nothing that is told, or one whose change is told under a later number. This file shows that looks take in several entries:
  five numbers have lines of things that don't belong together. Nobody can say from it if an event is missing.
- **What each machine was for.** The events don't say it, nor which point a machine was started from. Our ledger names only the three that are left.
- **Whether we clean up after a crash.** Nothing was killed in this run.
- **"Left" means at the end of the run,** before the script took the whole installation down. The events stop there.
- It is one run. virtax wrote the log, but we stored it, on our own computer.
