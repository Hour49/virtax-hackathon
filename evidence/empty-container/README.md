# The README's commands in an empty container

Does what the [README](../../README.md) says (since 30 December 2026 most of its commands are in [docs/RESULTS.md](../../docs/RESULTS.md#how-to-run-it)) work for somebody who has only what it names? `run.sh` starts an empty `ubuntu:24.04`, puts git and curl into it, and then before each command only what the README names for it. A user without rights types the commands.

```bash
evidence/empty-container/run.sh      # needs Linux, Docker and git. About 15 minutes
```

**[One run](results/2026-12-28-154800.txt), 28 December 2026, commit 453463de, everything passed.** On a desktop with an AMD Ryzen 7 9800X3D, limited to 4 of its 16 threads and 5 GiB of memory, with other work beside it.

| Command | Result | Time |
|---|---|---|
| `demo/start --check` | 5 checks ok | 129 s, with the first build of the demo and all downloads |
| `cargo test` | 3,671 passed, 0 failed, 114 ignored | 347 s. The first build took 2 min 59 s of it, with the libraries downloaded already, and left 14,462 MiB in `target/` |
| `cargo run -p control --features offline -- ...` | It starts, and the page for signing in names Mira Lumen | 23 s |
| `evidence/check-readme` | 169 numbers, 0 failed | under 1 s |
| `evidence/faults/run.sh F01 H03`, then `show.py` | F01 is noticed, H03 is not stopped | 10 s |
| `evidence/attacks/run.sh` | "all as expected": of 16 attacks 13 are stopped, 2 still work, 1 can't be tried without virtax | 269 s, with its own build |

## What it does not show

- It is one run on one computer. The times are not for comparing.
- The clone came from a copy of this checkout and not from GitHub, because the repository was still private.
- The update in the offline program was not clicked through in this container, and number 3 of "Check us in five minutes" (now in [docs/RESULTS.md](../../docs/RESULTS.md#check-us-in-five-minutes)) was not run.
- The container has a Docker of its own inside and runs with `--privileged`. A usual computer has neither.
- Before the attacks, `run.sh` also installs the system's libraries for the two browsers (`npx playwright-core install-deps`). It did not try without them.
- Nothing here ran on virtax.

## Before: 54 GiB

The first try, on commit 6618d2bd, passed as well ([output](before/2026-12-28-152303.txt)), and `target/` had 54 GiB after `cargo test`. Each of about 200 test programs carries its own debug information. We had not seen it, because our own scripts and CI build without any. Then we built all tests twice more in the same container ([output](before/less-debug-information.txt)), and changed `Cargo.toml` to the last row:

| Debug information | `target/` | First build |
|---|---|---|
| All of it, as cargo does by itself | 54 GiB | 5 min 29 s, with downloading the libraries |
| Line numbers only | 19,462 MiB | 3 min 14 s |
| Line numbers for our own code, nothing for the libraries | 14,463 MiB | 3 min 5 s |

One build each. A panic still names file and line in our own code; the output has a backtrace of both. The scripts for these first tries were not kept here. `run.sh` does the same as the first one, and more.
