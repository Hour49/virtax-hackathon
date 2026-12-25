# What a sleeping fork takes on the disk: two tries

A sleeping fork gives its memory back, and what it holds lies in virtax's storage then. Two runs on virtax 0.1.19 looked at how much that is. **Both are tries on a computer that was in use, with one run each. They are too few and too disturbed for a measurement: we publish only counts from them, and no times.**

- **24 December 2026, `sleep-small-2026-12-24-73f893a5.json`:** three forks slept five times each. Each of the first four sleeps, with one page opened in between, took 192 MiB more. Before the fifth, 80 MiB were written into the fork, and that sleep took 256 MiB. So a sleep takes more when more is new. Three other forks slept once: waking gave nothing back, and removing them gave back all.
- **25 December 2026, `often-2026-12-25-5f44be55.json`:** one fork slept twelve times, the last time for half an hour.
  - Each sleep took 192 MiB more here too.
  - **Twice virtax gave a part back, 320 MiB each time, and both times the fork was awake:** after its 6th sleep and after its 11th. virtax's log has a line about merged layers at both moments. So after twelve sleeps the fork held 1,728 MiB. That is 64 for its disk, twelve times 192, and twice 320 less.
  - The half hour of sleep gave nothing back. Removing the fork gave back all: the storage was as large as before the fork, to the byte.
  - By virtax's source it merges layers when a part of the memory has more than eight of them, and only while the machine is awake. What we saw fits that, but we saw it in one run with one fork, and did not measure how many layers it had.

Beside the second file: `-pool.txt` has the size of the storage every 10 seconds, with virtax's two log lines at the end, and `-watched.txt` has what the computer did.

Storage is counted in places of 64 MiB, so all these numbers are multiples of 64. They say how much room a fork takes, and not how much is written in it.

The program that measured this is not on this branch. It is `apps/bench/src/machines/run.sh`, called with `sleep small` at commit `73f893a5` (pull request #220) and with `often` at commit `5f44be55` (pull request #414, which builds on #220).
