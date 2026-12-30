# Ten wishes through the product's own builder

**24 December 2026. 9 of 10 wishes came out, each at the first try. Two judges: 30 to 33 of 40 lines are right, and 2 or 3 of 10 wishes in
every line.** Wish 6 was refused, as the product does for now with wishes about the look alone.

The first judge counts 33 lines and 3 wishes (4, 5 and 7), the second 30 and 2 (4 and 5). They give the same answer for 37 lines.
[Where the two differ](second-judge/README.md). **The table and the numbers below are the first judge's.**

**On 30 December 2026 the same ten ran on virtax, one run each: nine were built, tried and kept, and wish 6 was not built.** If they are right is not judged
yet. [The section below](#the-same-ten-on-virtax-30-december-2026) says what that shows. The rest of this page is about 24 December, in containers.

These are the ten frozen [wishes](../plans/wishes.md) of [first test 2](../first-test-2/RESULT.md), built on release 1 by the wish builder of
the product (`crates/wishes`) through `claude -p`. Each ran once. None was repeated.

| | Wish | Came out | Tries (check / code) | Seconds | List price | Its check | Lines that are right |
|---|---|---|---|---|---|---|---|
| 1 | Two deadlines missed in a row | yes | 1 / 1 | 37 | $0.32 | passes (one block) | 4 of 5 |
| 2 | Long tasks as steps to tick off | yes | 1 / 1 | 78 | $0.41 | passes, needs 4 of 5 blocks | 3 of 4 |
| 3 | One page for this week | yes | 1 / 1 | 37 | $0.32 | passes (one block) | 4 of 5 |
| 4 | What is still to do first | yes | 1 / 1 | 22 | $0.28 | passes (one block) | **5 of 5** |
| 5 | "Tomorrow" instead of a date | yes | 1 / 1 | 46 | $0.33 | passes, needs 3 of 6 blocks | **4 of 4** |
| 6 | Bigger letters, shorter lines | refused: only looks | 1 / 0 | 1 | $0.11 | none | not judged |
| 7 | Start from an old task | yes | 1 / 1 | 66 | $0.38 | passes, needs 7 of 9 blocks | **4 of 4** |
| 8 | One page for each pupil | yes | 1 / 1 | 54 | $0.36 | passes, needs 2 of 2 blocks | 3 of 5 |
| 9 | Put messages away | yes | 1 / 1 | 44 | $0.33 | passes, needs 3 of 4 blocks | 4 of 5 |
| 10 | Warn of two deadlines on a day | yes | 1 / 1 | 52 | $0.35 | passes, needs 3 of 3 blocks | 2 of 3 |

**Wishes 4 to 10 are the fairer part.** Wishes 1 to 3 were asked [while the prompts were written](../../crates/wishes/src/build/tests/recorded/README.md), and four of the nine rules in the code prompt came after
that. In 4 to 10, 6 of 7 came out, with 22 of 26 lines right. All three wishes that are right in every line are among them.

Together: 19 questions, 437 seconds one after the other, $3.18 at list price. The nine that came out have 40 lines, and 33 are right.

- **"Its check"**: an AI wrote it from the words, before the code. It failed on the app without the wish and passed twice with it. "Needs 4 of 5
  blocks" means that it still passes without one block of the change, so it wouldn't notice if that one were missing. With one block there is
  nothing to try.
- **A passed check is not a right wish.** All nine checks passed, and six of these wishes have a line that is wrong.

## The same ten on virtax, 30 December 2026

Each wish went the whole way of the product, with a real AI: the words were sent, the server built and tested the change, and it was tried in a machine of its own and kept.
Test programs in Chromium were the people. [The table of the runs](live/TABLE.md) is made from the raw files, and [what we expected](live/EXPECTED.md) was written before the first run.

- **9 of 10 came out and were kept,** 6 of 7 among wishes 4 to 10. The AI called wish 6 okay, and then it was refused as before, because it changes only the looks.
- **One run for each wish, and none was repeated.** Each of the nine came out at the first try. No check of a run was red.
- Somebody with the same role looked at their own app before, during and after it, and it stayed the normal one.
- 38 questions, $4.62 at list prices. Nobody paid that.
- **If the nine are right is not judged yet,** so nobody can say that this result is better or worse than the one of 24 December. The prompts for the test and the code are the same, and so is the model.
- The table says where a program saw a change. For wish 5 it doesn't name the home page, though the wish changed that file too: the comparison leaves out the line with the school's
  time, and that is the line that changed there.
- In these runs no update followed.

## The seven lines that are wrong

| Wish, line | What the page does | Where it comes from |
|---|---|---|
| 1, line 1 | The list is on a page of its own and not where the teacher sees who handed in. And late work is named as missed: with both tasks handed in late, Ana is still on it ([picture](judge/wish-01-after-late-work.png)) | The words don't say where. Both prompts prefer a new page behind a new link. The code decided that late counts as missed. The check says "handed in nothing", but has no pupil with late work in a row, so nobody noticed that the two disagree |
| 2, line 1 | Tasks of two short sentences stay as they are. "Read p. 12 and 13. Write down ..." becomes four steps, because it cuts after "p." The whole text also still stands above the steps | The words say "long tasks", and the code drew its own line. The check looks only at the one task with numbered lines, so it never cuts a sentence |
| 3, line 5 | Lina has no task this week, and the page doesn't say so. It says it only if no child has one | The check looks at the tasks that must and must not be there, and not at the child without any |
| 8, line 1 | The names on the page of submissions are no links. The way in is a new page in the menu | As in wish 1 |
| 8, line 2 | The groups don't say how many tasks they have | The words don't ask for a number |
| 9, line 3 | A message that was put away can't be seen again or put back | The words don't ask for it, and the prompt says "nothing more" than the words. The check doesn't miss it |
| 10, line 3 | The warning also comes if only another teacher set a task for that day | "I give a class two deadlines" can mean both. The check has only tasks of the same teacher on that day |

**No prompt and no code of ours made a try fail,** because no try failed. What the table shows is another weakness: a check only covers what its
writer thought of. We changed no prompt in this round. The failing cases are above, for whoever does.

[cards/RESULT.md](cards/RESULT.md) tries one more question to the AI: which decisions did the words leave open? It names four of the seven, and the product's own text names the same four.

In wish 5, the check still passes without the changes to messages, to the home page and to the page of one task. The code did all three right, but
a version that forgot them would have passed.

## Who judged

**A Claude agent, and not a fresh one.** It is the one that started the run, and it had read the summary of the first judge of first test 2 before.
So it knew where to look, and could be too strict or too kind in the same places. No person judged.

**The second judge was fresh:** a Claude agent too, that had not built or judged these versions and wrote down its 40 answers before it opened these.
In wishes 4 to 10 it counts 21 of 26 lines. What follows is about the first judge.

It went through the "Done when" lines and the wrong-answer cases in a browser without scripts, on the app with its development stand-in, and looked at
pictures. [judge/look.py](judge/look.py) is what it did, `judge/look-NN.txt` what the pages said, and `run/wish-NN/judge.json` its answers, in the order of
the lines. For four cases that nobody can make in the app, it started the test school with them: two past tasks with the same deadline, half
past eleven at night, a week with nothing in it, and an old task with the very long title. A line is right only if all of it is. Two were close:

- 10, line 3: read as "the class has nothing else that day", it would be right. The two judges of first test 2 disagreed there, too.
- 7, line 1: only tasks whose deadline has passed can be picked. "An old task" allows that, so it counts as right.

Pupils, teachers and parents who didn't ask see the same pages as without the wish, in all nine ([look-others.txt](judge/look-others.txt), 9 to 11 pages for each wish).
Not looked at: narrow screens.

## Beside first test 2

There, the builds that were judged on release 1 had 35 of 45 lines right, 32 of 40 without wish 6, and the same three wishes were right in every line: 4, 5 and 7.
**This is no fair comparison:** other prompts, "high" effort and not the highest, one build for each wish and not two, another judge.

## What this doesn't show

- One run for each wish, one app, one model. We don't know how a second run would differ, and nine of nine is no rate for other wishes.
- **virtax wasn't in it on 24 December.** The machines, points and forks, the database, the ledger of the wishes and the clock were fakes, and the PHP of the class app
  ran in one container without a way out. Real were the AI, the builder, the check runner, the visits, the access check and the data endpoint.
- The seconds are from a desktop on which about ten other agents worked. They are the time of the whole wish, nearly all of it waiting for the AI.
- On a subscription nobody paid the list price. Claude Code computes it.

## Again

```sh
mkdir -p RUN/client RUN/scratch && echo '{"spent_before_micro_dollars":0}' > RUN/client/spent.jsonl
export CLAUDE_PROGRAM=... CLAUDE_CONFIG_DIR=... CLAUDE_ADDRESS=... FIRST_WISH_CAP=10000000
for n in $(seq 10); do apps/control/tests/first-wish.sh ai RUN $n; done      # asks the AI
cd evidence/ten-wishes/judge
uv run --with playwright --with requests python look.py 1                    # the app of wish 1, without the AI
uv run --with playwright --with requests python look.py others 1
```

`claude` 2.1.358, model `claude-opus-5-6`, prompts `wish-check-2` and `wish-code-3`, at most 32,000 tokens for an answer. `run/wish-NN/` has the answers of
the AI to the letter, the check, the changed files and `result.json`. `run/spent.jsonl` is the ledger of the client.
