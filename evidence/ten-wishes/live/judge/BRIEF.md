# Judge the ten wishes that ran on virtax (for one fresh agent, first or second)

You are **NAME** (first or second). You answer 45 questions with yes or no: is each "Done when" line of the ten wishes right in the version that was built on virtax on 30 December 2026?

**Read:** `evidence/plans/wishes.md` (frozen: words, "What holds for every wish", the lines, "Would show a wrong answer"), `contracts/seed.json` (the test school), `guests/class-app` (the app without a wish), and in this folder `BRIEF.md`, `stored.py` and `live_app.py`.
**Do not open** before your answers are committed: anything else in `evidence/ten-wishes` (README.md, `live/EXPECTED.md`, `live/TABLE.md`, `live/results`, `judge/look*`, `second-judge`, `run`, `cards`, their pictures; `judge/app.py` is allowed), `evidence/first-test-2/RESULT.md`, `docs/`, the README, the website, pull requests, and whatever the other judge wrote. They say what others counted, and you should not know it. If you have read one of them, say so in `read_before`.

**How:** `live_app.py` starts the app with exactly the files of the virtax run, in containers, with a browser without scripts. `stored.py` checks their hashes. Write your own `look.py` in your folder `evidence/ten-wishes/live/judge/NAME`: for each wish it does what the lines and the cases say, as the people of the test school, and prints what the pages say. It gives no verdict. It begins with

    import sys; from pathlib import Path; sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from live_app import TITLES, app, main

and you start it like this, one wish at a time:

    cd evidence/ten-wishes/live/judge/NAME
    JUDGE=$PWD /home/bogdan/Repo/virtax-hackathon/.agents/turn.sh build uv run --with playwright --with requests python -B look.py N >raw-NN.txt

`app(N, plain=True)` is the app without the wish. `app(N, change=...)` gets the test school before the app starts, for a case that nobody can make in the app. `python3 -B ../stored.py` lists the ten wishes with their files. You may read the code of a version, after you have looked at its pages.

**The rules:** a line is right only if all of it is, for everybody in the test school and in each case that the line or "Would show a wrong answer" names. If it depends on how a line is read, answer by the strictest fair reading, and mark it `close`. A wish that was not built has all its lines wrong. There is no number that we hope for.

**Write** `answers.json` in your folder: `{"judge": "NAME", "read_before": [], "wishes": {"1": [{"line": 1, "right": true, "close": false, "why": "one sentence, with the page that shows it"}, ...], ...}}`, all 45 lines in the order of the file. Commit it with `look.py` and the raw output **before** you open anything on the list above, in a branch of your own, and don't change it afterwards.
