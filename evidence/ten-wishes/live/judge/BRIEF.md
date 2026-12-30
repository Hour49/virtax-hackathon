# Judge the ten wishes that ran on virtax (for one fresh agent, first or second)

You are **NAME** (first or second). You answer 45 questions with yes or no: is each "Done when" line of the ten wishes right in the version that was built on virtax on 30 December 2026?

**Open only these files until your answers are committed:**

- `evidence/plans/wishes.md`: frozen. The words, "What holds for every wish", the lines, "Would show a wrong answer"
- `contracts/seed.json`: the test school
- `guests/class-app`: the app without a wish
- in this folder `BRIEF.md`, `stored.py` and `live_app.py`, and what they use: `evidence/ten-wishes/judge/app.py` and `evidence/first-test-2/world.py`
- your own folder

**Everything else is closed:** the rest of this repository, `.agents` (you run `turn.sh` and don't read there), `git log` and other branches, pull requests, the website, and whatever the other judge wrote. No search over the whole repository. What others counted stands in many places, and you should not know it. If you have seen any of it, say so in `read_before`.

**How:** `live_app.py` starts the app with exactly the files of the virtax run, in containers, with a browser without scripts. `stored.py` checks their hashes. Write your own `look.py` in your folder `evidence/ten-wishes/live/judge/NAME`: for each wish it does what the lines and the cases say, as the people of the test school, and prints what the pages say. It gives no verdict. It begins with

    import sys; from pathlib import Path; sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from live_app import TITLES, app, main

and you start it like this, one wish at a time:

    cd evidence/ten-wishes/live/judge/NAME
    JUDGE=$PWD /home/bogdan/Repo/virtax-hackathon/.agents/turn.sh build uv run --with playwright --with requests python -B look.py N >raw-NN.txt

`app(N, plain=True)` is the app without the wish. `app(N, change=...)` gets the test school before the app starts, for a case that nobody can make in the app. `python3 -B ../stored.py` lists the ten wishes with their files. After you have looked at the pages of a version you may read its code: `stored.files(N)` gives the path and text of each changed file. Open nothing in `live/results` yourself.

**The rules:** a line is right only if all of it is, for everybody in the test school and in each case that the line or "Would show a wrong answer" names. `close` marks an answer that depends on how the line is read; say in `why` how you read it. A break of "What holds for every wish" makes a line wrong only if the line or one of its cases names it. Write any other one into `beside`. A wish that was not built has all its lines wrong. There is no number that we hope for.

**Write** `answers.json` in your folder: `{"judge": "NAME", "read_before": [], "wishes": {"1": [{"line": 1, "right": true, "close": false, "why": "one sentence, with the page that shows it"}, ...], ...}, "beside": [{"wish": 1, "what": "one sentence"}]}`, all 45 lines in the order of the file. Commit it with `look.py` and the raw output **before** you open anything that is closed, in a branch of your own, and don't change it afterwards.
