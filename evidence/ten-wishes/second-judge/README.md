# The second judge of the ten wishes

**24 December 2026. The two judges give the same answer for 37 of the 40 lines. The first counts 33 right, the second 30.** The second also found a
fault that the first had not named (wish 1, line 2). By the second judge, 2 wishes are right in every line and not 3: wish 7 is not.

## Where we differ

In all three, the first judge says right and the second says wrong.

| Wish, line | What the page does | Why we differ |
|---|---|---|
| 1, line 2: what "in a row" means | Late work counts as missed. And if two tasks have the same deadline and a pupil hands in the one that was set first, the other no longer counts as in a row with the missed one before. By the line it does, because nothing was handed in that was due *between* the two. The pupil is not on the list ([wish-01.txt](raw/wish-01.txt), "Élia missed 4"). If they hand in the one that was set second, the list is right ([same-deadline.txt](raw/same-deadline.txt)) | The first judge saw the late work and counted it once, under line 1. They tried two missed tasks with one deadline, which works, and not one missed and one handed in. That is a fault of its own, so line 2 is wrong in any reading. **The version of this wish that the film shows has it too,** on both releases |
| 3, line 4: "If I have more than one child here, I see them all" | A child without a task this week isn't on the page at all. In the test data, Iona has two children and sees one | One fault, and we agree on it: it is why line 5 is wrong for both judges. The second counts it here too, because the line says "all". Close |
| 7, line 1: "I can pick one of my earlier tasks" | Only tasks whose deadline is over can be picked. The task with the very long title, a case that the wish names, was set three days before and can't be picked yet | Is a task that is still open "an old task"? The wish says "old", the line says "earlier". Both judges call it close |

On wish 10, line 3, which the first judge calls close, we agree: wrong, because the warning also comes for a colleague's task.

So 30 to 33 lines of 40, depending on how three lines are read. Without the two that are only a question of reading, it is 32.

## How the second judge worked

- **The answers came first:** [answers.json](answers.json) was committed in 8aed54f, before this judge opened the first judge's text, pictures or answers. It is unchanged since.
- `run.py` starts each stored version (its files over the unchanged class app, with the development data service) and does what the lines say, as the
  people of the test school. [raw/](raw) is what they saw. It gives no verdict. For cases that nobody can make in the app, it changes the test data or its clock.
- A line is right only if it is right for everybody in the test school, and in each case that the line or "Would show a wrong answer" names. `close`
  in `answers.json` marks an answer that depends on how the line is read.
- `compare.py` makes [compare.txt](compare.txt) from the files of both judges.

```sh
python3 -B evidence/ten-wishes/second-judge/run.py        # all nine, needs Docker; or run.py 01 09
python3 -B evidence/ten-wishes/second-judge/compare.py
```

## What this doesn't show

- **The second judge is no person either.** It is a Claude agent (Opus 5.6), the same model that built the versions and that judged first. It had not built
  them and had not read a verdict. It had read the code of the versions before trying them, and the beginning of one sentence of `result.json` about what
  the builder's own check of wish 1 looks for.
- It read the pages as text, over HTTP, without a browser. How they look, and narrow screens, were not judged.
- One run of `run.py` for each wish, wish 9 twice: the first time stopped because of a mistake in our script. Desktop, Docker, not on virtax.
