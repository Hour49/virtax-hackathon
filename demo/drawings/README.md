# Drawings for the video: where virtax surprised us

Three drawings for the cut of 25 December 2026, which showed them at 2:23. The film in two views ([docs/DEMO.md](../../docs/DEMO.md)) does not show them. They are drawings and no recordings, and each says so. The lower 130 lines are empty, because that cut's subtitles stood there. Each grows in three steps; the last step is here. That cut showed the first drawing growing, so its two earlier steps are here too (`1-snapshot-1.png`, `1-snapshot-2.png`).

| Drawing | What was seen | Raw file in `spikes/live/results` |
|---|---|---|
| [The snapshot call answers before the memory is taken](1-snapshot-3.png) | Saves sent up to 127 ms after the answer were in the copies: the latest one in ten runs. None that was sent after virtax said "ready" | `postgres-single.json` |
| [A copy wakes up locked, by somebody who is not there](2-lock-3.png) | 60 of 60 copies were still locked, and none after their old connections were ended | `postgres-free.json`, `postgres-single.json`, `postgres-gate.json` |
| [The same address, another machine](3-address-3.png) | 20 times a new fork was started on the address of the one just removed, and virtax named the new one each time | `again/g1-run2.json` |

**What they don't say:**

- 127 ms is no speed and no typical time. When exactly the memory is taken was not measured, so that drawing is not to scale.
- **We held a lock on purpose in every run,** a client in the middle of a save or the gate itself. So 60 of 60 shows that a lock lives on in the copy, and not how often there is one.
- **Our test asked for the same address each time.** So 20 of 20 shows that virtax tells the two machines apart, and not how often an address is used again. Without asking, the next fork got the old address too: tried once in each of three runs.
- These are the first tests ([spikes/live](../../spikes/live/README.md)), with stand-ins, on virtax 0.1.19 in a VM on a desktop PC. No run of our server is in them.

```bash
demo/drawings/draw.py OUT                  # all nine pictures, into a new folder. Needs a Chromium without a window
python3 demo/drawings/test_draw.py         # the numbers, without a browser
```

`draw.py` counts each number from the raw files. If they don't carry a picture, it says why and makes nothing.
