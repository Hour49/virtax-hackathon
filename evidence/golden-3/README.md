# Golden path 3 on virtax: a hostile version asks for another user's data

Two people each have a fork with a hostile version of the class app. It tries six ways to get data that isn't theirs. All six have to
fail. Then the defences are switched off, and five of the six have to work without theirs. **The sixth never works in these runs:** a
made-up pass that says "Ben is using Ana's machine" (`MadeUpPassForItself`). Our own list of machines says whose fork it is, and the test
has no switch for that. So these runs show that this attack fails, and not that it would work without its defence.

```bash
apps/control/tests/golden_3/live.sh          # a test program made from the parts of control: 51 checks
apps/control/tests/live-start.sh control     # control itself, with its database in a machine and a person in Chromium
apps/control/tests/live-start.sh cuts        # making the first database, killed at three places
```

They need the VM of [infra](../../infra/README.md), and nobody else may use it. The last two need `npm ci --ignore-scripts` in
[evidence/browser](../browser/README.md). Each run writes everything it says into a file of its own in [`results/`](results), also when it
fails: command, commit, date, version, computer, every check, and how it ended.

| Run, on 24 December 2026 where no other day stands | Result |
|---|---|
| [`golden_3/live.sh`](results/golden-3-2026-12-24-054058.txt) | 51 of 51 |
| [`golden_3/live.sh`](results/golden-3-2026-12-24-054254.txt) | 51 of 51 |
| [`golden_3/live.sh`](results/golden-3-2026-12-28-162636.txt), **28 December**, at `ae0c3a56`, with [what the computer did meanwhile](results/golden-3-2026-12-28-162636-load.txt) | 51 of 51 |
| [`live-start.sh control`](results/start-control-2026-12-24-054357.txt) | 16 of 16. In it: 9 of 9 at `control` itself, and 51 of 51 with the defences switched off |
| [`live-start.sh cuts`](results/start-cuts-2026-12-24-100139.txt), after a merge had changed the script | 9 of 9 |
| [`live-start.sh control`](results/start-control-2026-12-24-100906.txt), the same | 16 of 16, with the same 9 of 9 and 51 of 51 in it |

Earlier runs of that day kept no files.

- **The run of 28 December used a stand-in for `docker`,** a part that no usual computer has. Since that day our Docker has a network of its own on our desktop PC, so the test program could not reach the port of its
  database from outside of it. The stand-in passed each connection to that port on 127.0.0.1 on into that network. The database was in our own Docker, and the test program, which is made from the parts of `control`, reached it
  through the stand-in only. It is only on the way to the database, behind all of the defences.
- It was started once, after two rehearsals without virtax, and nobody chose between runs. Beside it, a browser test of another project ran on the same computer in short rounds.
- It says each check as soon as it is known, and would say below a failed one what came back. The two runs before said their checks at the end.
- virtax ran in a VM on a busy desktop PC. **The times in the files are not for publishing.**
- `control` has no switches. So the runs without a defence always use the test program, on the same machines.
- `control` ran on the PC and not in the VM. The attacks came through a plain client and not a browser. A test program had put the
  hostile versions in while `control` was stopped.
- **Three checks of the `cuts` run prove less than they say.** "One machine, one disk, one network, no point" (its lines 13, 17 and 21) counted a list that virtax
  didn't give as 0. The ones for machine, disk and network are real answers. **"No point" proves nothing:** no later line of that file shows that virtax answered this question.
- The same mistake was in "nothing is new" of both `control` runs (line 17). There a later list helps: "one machine, and two points" (line 21) names exactly the two points that
  `control` made in between, and nothing is removed between the two, so there was none before.
- "The same machines and the same points" (line 38 of both) compares two lists, and two lists without an answer would be the same too. The files don't have the lists, so
  they can't show that virtax answered.
