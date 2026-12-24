# Golden path 2 on virtax: the live runs

One command, in the VM of [infra](../../infra/README.md), and nobody else may be using it:

```bash
AI=claude COMES="missed-deadlines put-away handed-in" apps/control/tests/golden-2-live.sh
```

The class app is updated from release 1 to release 2 while people use it. The plan, and what each check would show if something were broken, is in
[docs/specs/05-update-tester.md](../../docs/specs/05-update-tester.md), "Golden path 2 on virtax". Every run keeps what it said in `results/`, also when it fails.
The times are of a nested VM on a busy desktop and not for publishing.

**Golden path 2 has not passed yet.** It passes when one run gets to its end by itself and every check is ok.

## Run 7, 24 December 2026, 15:10 (`results/golden-2-2026-12-24-131008*`, commit 6e3604e)

The script ended by itself after 1,572 s. **34 of 35 checks were ok, and one failed: two of 1,028 pages were not the app.** Two wishes were rebuilt by
the real AI (four questions, 0.73 dollars at list prices, with the two for the third wish), compared, accepted by the owner, and came along. The third wish
stayed on its old version, which was tested as safe. All 114 answered saves are there once.

- **One 502,** for `parent-2` at 15:25:46: a data request took `control` longer than the 2 s that the doorman waits. **We don't know what it waited for.** virtax
  was making the point of a new version then, by the times in `-steps`.
- **Our own script may have a part in it.** It had the ledger file of the running `control` open a second time and read it about 13 times a second. With this kind of file a
  reader and a commit stand in each other's way, and every data request waits behind the commits. Its own looks waited over a second 23 times, up to 4.4 s
  (`-ledger-waits`). A full test run of ours was also going on, on the same computer.
- **One 409,** for `teacher-2` during the switch. By its status and the code it was our page "The app is newer now", which spec 03 asks for. The script did not
  know it yet, and did not write its title down. It counts this page on its own now.

## Run 6, 14:43 (`-124332*`)

Stopped in the middle, about 8 minutes after "Begin", by a mistake of the script: its second look into the ledger file found it locked, and the script gave up.

## Runs 1 to 5

They are in the table of the spec. Run 5 was helped by hand at its end (`-115037-by-hand.txt`), so it doesn't count.

## Planted mistakes

`planted/` has two answers of the AI, each with one mistake that we put in with `plant.py`. `PLANTED="missed-deadlines put-away"` puts them where `control` keeps the
answers it already has, so no part of `control` is replaced. Only the comparison should see them. **This has not run yet.**
