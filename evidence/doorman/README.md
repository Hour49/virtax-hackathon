# The doorman on virtax

```bash
apps/doorman/live.sh    # L1 to L4 of apps/doorman/tests/README.md, in the VM of infra/, which nobody else may use
```

The script keeps no file by itself. Each run that is stored here is its whole output, with a head that we wrote afterwards, and the load of the computer beside it. The times are not for publishing.

**Two runs, of the same commit and the same script: the first one failed, the second one passed.** The first was on a very busy computer.

## 24 December 2026, 22:26 (`results/live-2026-12-24-202619.txt`, commit 28955c4): failed

virtax 0.1.19, one server in a VM (8 processors, 8 GiB) on a desktop with 16 processors. The computer was very busy: a load of 86 to 121, from other projects and from builds of ours. 61 checks were ok and 2 failed.

- **"A worker that never answers: 20 requests hear that we were too slow": 16 answers came back in place of 20.** All 16 were the right one, 504. The script ends each command in a
  machine after 10 seconds, and these 20 requests go out in five groups of four. One group needs 1.5 seconds at least, because the doorman waits that long for the worker, so all five need 7.5 of the 10 seconds also on a quiet computer. We think that the limit cut off the last group. We have read that and not tried it. **What the four missing requests got, nobody knows.** The same 20 requests with a large body, right after it, got 20 times 504.
- **"F was refused for being another machine": this was not tested.** The next machine has to send the rest of a half request within 5 seconds. The script tried three times, and each time it was too late (14.0, 5.4 and 6.2 s). It says so itself, and still counts the check as failed.
- The other checks about who a machine is were ok: two forks of one point, an address that is used again, a pass of somebody else, a false address, and a worker that is not there. **Half a request that another machine ends (L3) is not among them:** see above. One of the 61, "control never heard of it" in L3, shows nothing here, because the doorman had already given up on all three requests. So this run says nothing about that rule.

No limit was raised because of this run. It was to be repeated once, at the same commit, on a quieter computer.

## 25 December 2026, 02:41 (`results/live-2026-12-25-004154.txt`, commit 28955c4): passed

That one repeat, with the script unchanged, on the same virtax and the same computer. The load was 16 to 22 this time. All 61 checks of the script were ok. (The first run has 63 lines for them, because it tried L3 three times and looks at the address of F in each try.)

- **"A worker that never answers": all 20 requests got their 504.** That fits what we think about the first run, that the script's own limit cut off the last group. It does not prove it, and what the four missing requests got then is still not known.
- **Half a request that another machine ends (L3) was tested this time, once.** The next machine, F, had the address of C, the half request was still open at the doorman, and F sent the rest in time. F got 403, `control` never heard of the request, and the doorman's log says why: "the address changed its machine". The first run had been too late for that in each of its three tries, as we wrote.
- The other checks were ok in both runs.

The script removed what it had made and says so in its last line. We also looked at the server by hand, less than a minute after the end: no machine, disk, network or point. That look is not in the stored files.

**What the two runs do not show:** that the doorman gives its answers in time on a computer as busy as in the first run. There, 4 of 20 are missing.
