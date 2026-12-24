# Trial of the scripts, 24 December 2026

One made-up wish ([wish.md](wish.md)) went through every step, on release 1 and on two next releases that we made up as well. **Nothing here
counts for the result of first test 2.** It shows that the scripts work, and what a call costs.

| What was tried | What came out |
|---|---|
| Two builds of the wish (`run/`) | Both checks and both changes were right at the first try |
| Each other's check | One step fails in each direction, 1 of 46 and 1 of 50, because the two chose another heading. Field, button and saved record have the same names in both |
| Move to [next-easy.diff](next-easy.diff) | Git alone, without a call (`move-easy.json`) |
| Move to [next-hard.diff](next-hard.diff) | Git found a conflict. The AI moved it at the first try (`run/wish-00/move/`) |
| A mistake planted by hand: one note for all assignments (`repair/`) | The check failed at the right place, and the AI repaired it at the next try |
| Used in a browser | All four "Done when" lines hold on both releases, and a note saved on release 1 is there after the move. The writer of the scripts looked, so it is no fresh judgement (`run/wish-00/judge.json`) |
| A second made-up wish that changes only the look ([look.md](look.md)), only its check | "NO CHECK", as it should be (`look/`) |

## What a call costs

Claude Opus 5.6 at its highest effort, `claude` 2.1.357, one run each. List prices; the calls ran on a subscription.

| Call | Seconds | Tokens in | Tokens out | List price |
|---|---|---|---|---|
| Check, build 1 | 338 | 27,779 | 41,406 | $1.05 |
| Check, build 2 | 291 | 27,779 | 35,833 | $0.94 |
| Code, build 1 | 242 | 26,433 | 31,516 | $0.84 |
| Code, build 2 | 303 | 26,425 | 38,537 | $0.98 |
| Move | 107 | 28,096 | 14,695 | $0.52 |
| Repair | 186 | 28,468 | 23,876 | $0.71 |
| Check of the look-only wish | 3 | 27,784 | 116 | $0.22 |

Two of these ran side by side most of the time, and three for two seconds. A running call needs about 185 MB of memory and a test world about 35 MB. A check in two fresh
worlds takes 5 to 8 seconds.

## Repeat it

From `evidence/first-test-2`. The stored answers are used again, so this needs no model call:

```sh
git worktree add --detach ../../../next && git -C ../../../next apply "$PWD/trial/next-hard.diff"
rm -r trial/run/wish-00/build-*/result.json trial/run/wish-00/move/result.json
uv run ft2.py build trial/run --wishes trial/wish.md
uv run ft2.py cross trial/run --wishes trial/wish.md
uv run ft2.py move trial/run --wishes trial/wish.md --release2 ../../../next
uv run ft2.py summary trial/run
```
