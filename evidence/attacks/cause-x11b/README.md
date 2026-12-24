# Why the processor and memory attacks (X11b) often didn't count

Two small measurements in containers, 24 December 2026, before the measure in [`../live.sh`](../live.sh) was changed. **No virtax.** The computer was
very busy (load 40 to 67 on 16 processors), so the times are not for publishing. The class app with the real
[`hostile.php`](../../../guests/hostile/full/pages/hostile.php), 32 burning processes, ten runs for each line.

**How much slower a page gets under the processor attack** (lowest / middle / highest of ten runs, 1.5 s after the attack began):

| | `/health`, 1 to 2 ms | `work.php`, 65 to 92 ms |
|---|---|---|
| One real processor (`--cpuset-cpus`), as a fork has. Middle of 45 requests | 2.5 / 4.0 / 8.3. Five or more in 2 of 10 | |
| The same, best of three rounds of 15, as `live.sh` counted | 2.3 / 3.8 / 8.2. Five or more in 2 of 10 | |
| The same, middle of 3 requests, after the ones above | | 25.5 / 30.5 / 33.3. **Five or more in 10 of 10** |
| A quota (`--cpus 1`) over 16 processors, as in the rehearsal | 41 / 78 / 105 | 30 / 38 / 53 |

- With one processor, a short page hardly waits. A page with real work gets about a 33rd of the processor, beside 32 others.
- Taking the best of three rounds made no clear difference.
- With a quota, all processes stand still together when it is used up, so a short page waits too. **That is why the rehearsal always showed the attack, and virtax
  didn't.**
- All 32 processes were running after 0.5 to 1.5 s, so a slow start of the attack is not the reason, at least not here.

**How the memory attack grows** (`fill 1024 8 18`, the container's memory in MiB): with 1,536 MiB it has everything after a second and keeps it (2 runs).
With 512 MiB it is full after at most 1.5 s. Then the kernel ends processes, new ones start, and it goes up and down between 328 and
512, once down to 11 (3 runs). So one look at a bad moment sees too little, and what counts is the most that it ever took.

```bash
docker build -t x11b-app guests/class-app                       # then an image x11b FROM it, with hostile.php in pages/ and work.php in public/
python3 -I processor.py cpuset 10 5 >results/processor-one.jsonl   # and: cpus 10 >results/processor-quota.jsonl
python3 -I memory.py 512 7 3 >results/memory-512.jsonl             # and: 1536 9 2 >results/memory-1536.jsonl
```
