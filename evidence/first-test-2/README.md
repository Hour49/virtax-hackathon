# First test 2: scripts, prompts and raw output

[PLAN.md](PLAN.md) says what is measured, and [RESULT.md](RESULT.md) what came out. [EXTRA.md](EXTRA.md) has two more runs that were made
when the result was known. This page says how to run it all. You need Docker, git,
[uv](https://docs.astral.sh/uv/) and a logged-in `claude`.

| File | What it does |
|---|---|
| `ft2.py` | The test: build, cross, move, serve, summary. `uv run ft2.py --help` explains the commands |
| `ask.py` | One clean call to the coding agent. `python ask.py` shows what is sent, without sending it. `proof/` has the answer of a real call that was asked what it got |
| `world.py` | A fresh app with its development stand-in, in containers without a way out |
| `stand_in.py` | Runs the checks of the counted result. The variable `CHECK_RUNNER` names another program, such as the product's own runner, to repeat them |
| `personal.py` | Looks for personal data in everything we publish |
| `count.py` | The numbers of RESULT.md that `ft2.py summary` doesn't give, such as how many lines the judges found right |
| `repeat.py` | Runs everything on release 1 again, without a model call, and compares each step with what is stored |
| `renamed.py` | The stored answers for the update, against the frozen checks with the renamed label put in. Not part of the counted result |
| `product.py` | Runs every check of the counted result again with the product's own check runner, and compares the two step by step. Without `--again` it only compares what is stored |
| `runner/` | The program for it: it gives the product's check library (`crates/checks`) pages over HTTP and decides nothing itself. Built with the library of commit 0e24a30: `cargo build` in this folder of such a checkout |
| `prompts/` | Every text that the AI gets, and `judge.md` for the judge |
| `run/` | Every question, answer and run of the test. `run/judges/` has what the two judges wrote, `run/at-fault/` what a fresh agent says about the four wishes that were not moved. `run/renamed/` and `run/product-runner/` belong to EXTRA.md |
| `test_*.py` | Self-checks, without a model call: `python -m unittest test_ask test_count`, and `uv run` for each of the others |
| `trial/` | A try of the scripts with one made-up wish. Nothing in it counts for the result |

## The full test

```sh
uv run ft2.py build run --calls 120 --jobs 4                        # ten wishes, two builds each, on release 1
uv run ft2.py cross run
python personal.py run && git add run && git commit                 # before anybody opens release 2
uv run ft2.py move run --release2 <checkout> --calls 30 --jobs 4
uv run ft2.py serve run --only 3 --on 1                             # for the judge. Then --on 2, and --plain for the app without the wish
uv run ft2.py clean
uv run ft2.py summary run
python count.py run
```

`<checkout>` needs release 2 in `guests/class-app`, because the scripts look only there. In commit 3895c0e it is in `guests/class-app-v2`: take a
checkout of that commit, delete its `guests/class-app`, and give `guests/class-app-v2` that name. Otherwise the scripts run the app of release 1
without a warning.

The scripts changed once after the build and before the move, in commit 46fac8b: they could not start release 2. All runs on release 1 were
repeated with the new ones, and every step was the same (`run/output-repeat.txt`).

After the run, `world.py` changed so that Linux can repeat it: Docker's client there refuses one container both a network of ours and Docker's
`bridge`, so the stand-in gets a second network of ours for its port. The app is still only on the network without a way out.

A run that stopped, for example at a usage limit, goes on when the same command is given again. The judge's answers go into
`run/wish-03/judge.json`, one value for each "Done when" line, and `null` for "gone":
`{"release-1": [true, true, false], "release-2": [true, null, false]}`.
