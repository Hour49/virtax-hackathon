# What one pair for each difference has to reach, written before it runs

> This file is from [#334](https://github.com/Hour49/virtax-hackathon/pull/334), a change that we dropped, so it was never in the main branch. It was written in commit [357292c5](https://github.com/Hour49/virtax-hackathon/pull/334/commits/357292c555a0e71a7fa6892748cccd8451fea3e6) (24 December 2026, 22:22, Romanian time) and last changed in [0cb27eba](https://github.com/Hour49/virtax-hackathon/pull/334/commits/0cb27eba555a2d364db4e6315b2767e07846e9cd), five minutes later.
> The run that it judges is from 25 December ([result](results/2026-12-25-055325.json)), on commit 12897f60, which already has this file. On 28 December we copied the file here with [`pairs.py`](pairs.py), without a change below this note. What came out is in the [README](README.md).

24 December 2026, by the AI agent that wrote the lines and the text (spec 05, "Side by side"). Another agent builds it. The three conditions were in the
proposal that the orchestrator said yes to, before anything was built. Nobody changes them after the first run, and if one does not hold, the change is dropped.

**Measured by** `ASK_ABOUT_NAMES=1 evidence/faults/run.sh` with all forty lines and the ten right versions, and then `python3 evidence/faults/pairs.py FILE`:

1. **No question has a place that is on no pair.** A place is counted as before the change: the page without its query and the node, or the shared part or style file with its node or
   line. Being named under a pair as "the same difference" does not count, if it is another place.
2. **The names of other pupils (F13) do not fall into the groups of the right version of that wish.** The groups of steps have to be others.
3. **The 8 harmless changes that ask need at most 20 pairs together.** Today they have at most 23.

**Why without the rule about names:** since #286 the comparison stops F13 and F14 before anybody is asked, so the product can't show the second condition any more. The rule knows
only the people of the test school. Whatever else a version shows by mistake still depends on what the owner sees, and F13 is the line that tests this. `ASK_ABOUT_NAMES=1` takes
the list of people away and changes nothing else.

**A second run as the product is,** without the variable: every line has the same answer from every detector as in `results/2026-12-24-190301.json`. This change is only about what
is shown.

If F13 or the right version asks nothing, or if there are not 8 harmless changes that ask, `pairs.py` ends without a yes: the numbers can't be compared then.

**Then on virtax:** the update of four wishes once more. For each question the script of golden path 2 has to end its line with "it counts without being shown for nothing".

## What we expect

Counted over the stored result of 24 December (`results/2026-12-24-162200.json`), which has the places and not the pages:

- Harmless changes: at least 14 pairs. More, if the texts at one place are not the same for everybody.
- F13: more groups than the right version, because each pupil page has other names on it. F14 the same, although its pictures look like those of the right version.
- F03 (the wish's large style is lost under the release's): 1 pair for 10 steps.
- Nothing changes about who is asked: 8 harmless changes and 4 of the ten right versions, and of the faults F03, or with `ASK_ABOUT_NAMES=1` also F13 and F14.
- Mira's wish on virtax: at most 8 pairs if every page has only one difference. With more, something is left out and the condition does not hold.
