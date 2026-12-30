#!/usr/bin/env python3
"""The ten wishes on virtax, one run of evidence/golden-1/live.sh for each. EXPECTED.md says what counts and why; here it is decided, from the stored files only.

    all.py            starts the runs that are still missing, one after the other. It asks the AI and needs the VM of infra/ for itself
    all.py --plan     says which run would be next, and what was spent. It starts nothing
    all.py --table    writes TABLE.md from the raw files

It starts nothing with changes that are not committed, and nothing if the product is another one than in the first run.

Each start is on the disk, in results/starts.jsonl, before the run begins. A start whose end this program did not see counts with 3.00 dollars, also if the
whole computer went down and nothing else of that run is left. So stop it between two runs, with the hold below, and not in the middle of one.

Between two runs it waits as long as the file /data/virtax/ten-wishes.hold is there, so that somebody else can have the computer for a while.
It can be stopped and started again: a wish that has a result isn't asked again. Only a person or an agent who has found out that a run broke by our own
fault (network, VM, script) can change that, with a file ours.txt in the folder of that run that says why. Both runs stand in the table then.
"""
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RESULTS = HERE / "results"
HOLD = Path("/data/virtax/ten-wishes.hold")
WISHES = range(1, 11)
# In micro-dollars at list prices. Only the owner of this computer raises them. live.sh has the first one too, as the cap of its ledger.
ONE_RUN, ALL_RUNS = 3_000_000, 8_000_000
# A page with one of these says nothing about the wish (`No` in crates/wishes/src/build/mod.rs). Every other reason is a result.
NOT_ABOUT_THE_WISH = (
    "The app was updated while we worked on your wish.",
    "The app was updated before we could begin with your wish.",
    "We can't finish this wish. The owner of the app has to look at it.",
)
# What the wishes are built by and in, their words, and what we expect. It doesn't change until all ten are done.
PRODUCT = ("crates", "apps/control/src", "apps/control/profiles", "apps/doorman", "guests", "contracts", "releases", "infra", "Cargo.toml", "Cargo.lock",
           "evidence/plans/wishes.md", "evidence/ten-wishes/live/EXPECTED.md")
# The first line of live.sh after which a question can be asked, and its last one, when its cleanup is over.
CAN_ASK = re.compile(r"^== build, the images, the doorman, and the first start of control ", re.M)
IS_CLEAN = re.compile(r"^(all checks passed, everything removed|FAILED, see above)$", re.M)
NOT_ALL_STORED = "not all raw files could be stored"
STARTS = "starts.jsonl"
OUR_CAP = "the spend cap is reached"


def spent(lines):
    """What the answers cost, and for a question without an answer all that was set aside for it."""
    calls = {}
    for line in map(json.loads, lines):
        if "call" in line:
            calls.setdefault(line["call"], {}).update(line)
    return sum(call["cost"] if call.get("cost") is not None else call["reserved"] for call in calls.values())


class Run:
    """One run, from its output wish-NN-DATE-TIME.txt and the folder of the same name."""

    def __init__(self, output, end_was_seen=True):
        self.output, self.folder, self.name = output, output.with_suffix(""), output.stem
        self.wish = int(re.fullmatch(r"wish-(\d\d)-\d{4}-\d\d-\d\d-\d{6}", self.name).group(1))
        # If the computer went down, there may be no file, or only its beginning.
        self.text = text = output.read_text(encoding="utf-8", errors="replace") if output.exists() else ""
        ended = re.search(r"^ended with: (\d+)$", text, re.M)
        self.is_green = bool(ended) and ended.group(1) == "0"
        self.red = re.findall(r"^FAILED  (.+)$", text, re.M)
        self.commit = (re.search(r"^commit: +(\w+)", text, re.M) or [None, "unknown"])[1]
        ledger, outcome = self.folder / "spent.jsonl", self.folder / "outcome.json"
        # Without a line that says how it ended, nobody knows anything. A ledger is believed, and none counts as 0, only if the cleanup came to its end
        # and stored everything. Any other run, for example one that was killed for its memory, counts with all that it could have spent.
        if not end_was_seen or not ended:
            self.spent = ONE_RUN
        elif not CAN_ASK.search(text):
            self.spent = 0
        elif not IS_CLEAN.search(text) or NOT_ALL_STORED in text:
            self.spent = ONE_RUN
        else:
            self.spent = spent(ledger.read_text(encoding="utf-8").splitlines()) if ledger.exists() else 0
        said, ours = self.folder / "control.said", self.folder / "ours.txt"
        self.hit_the_cap = said.exists() and OUR_CAP in said.read_text(encoding="utf-8", errors="replace")
        self.ours = " ".join(ours.read_text(encoding="utf-8").split()) if ours.exists() else ""
        self.outcome = json.loads(outcome.read_text(encoding="utf-8")) if outcome.exists() else None
        if self.outcome and self.outcome["wish"] != self.wish:
            raise ValueError(f"{self.name} has the outcome of wish {self.outcome['wish']}")
        if self.ours and self.outcome and self.outcome["outcome"] != "ready":
            raise ValueError(f"{self.name} has a file ours.txt, and its wish was {self.outcome['outcome']}. Only one that was ready and then broke can be asked again")
        self.lost_files = [path for path in (self.outcome or {}).get("files", {}) if not (self.folder / "files" / path).is_file()]

    @property
    def has_a_result(self):
        """The page said that the wish is ready to try, or that it was not built and why."""
        if not self.outcome or self.ours:
            return False
        return self.outcome["outcome"] != "not built" or not any(text in self.outcome["told"] for text in NOT_ABOUT_THE_WISH)

    @property
    def is_a_try(self):
        """A run that broke before the AI was asked anything is none."""
        return self.has_a_result or self.spent > 0


def git(*words):
    return subprocess.run(["git", "-C", ROOT, *words], capture_output=True, text=True, check=False)


def why_not_now(runs, git=git):
    """What this checkout has that would make the next run another measurement. None: nothing."""
    changed = git("status", "--porcelain", "--", ".", f":!{RESULTS.relative_to(ROOT)}")
    if changed.returncode or changed.stdout:
        return f"there are changes that are not committed: {(changed.stdout or changed.stderr).splitlines()[0]}"
    first = next((run.commit for run in runs if run.commit != "unknown"), None)
    if first and git("diff", "--quiet", first, "HEAD", "--", *PRODUCT).returncode:
        return f"the product is not the one of the first run ({first[:8]})"
    return None


def writes_down(folder, line):
    """On the disk when this returns, and not only on its way there."""
    folder.mkdir(parents=True, exist_ok=True)
    journal = folder / STARTS
    with journal.open("a", encoding="utf-8") as file:
        file.write(json.dumps(line) + "\n")
        file.flush()
        os.fsync(file.fileno())
    there = os.open(folder, os.O_RDONLY)
    try:
        os.fsync(there)
    finally:
        os.close(there)


def runs_in(folder):
    """Every run that has a file, and every start that has none."""
    outputs = {path.stem: path for path in folder.glob("wish-??-*.txt")}
    journal = folder / STARTS
    lines = [json.loads(line) for line in journal.read_text(encoding="utf-8").splitlines()] if journal.exists() else []
    ended = {line["ended"]: line["run"] for line in lines if "ended" in line}
    unseen = set()
    for line in lines:
        if "begun" not in line or line["begun"] in ended:
            continue
        wish, at = f"wish-{line['wish']:02}-", line["begun"]
        # The run takes its name some moments after the start. Without a file it gets the one of the start.
        its = sorted(name for name in outputs if name.startswith(wish) and name[8:] >= at and name not in ended.values() and name not in unseen)
        name = its[0] if its else wish + at
        outputs.setdefault(name, folder / f"{name}.txt")
        unseen.add(name)
    return [Run(outputs[name], name not in unseen) for name in sorted(outputs, key=lambda name: name[8:])]


def what_next(runs):
    """The next wish and None, or None and why there is no next one."""
    results = {run.wish for run in runs if run.has_a_result}
    tries = [run for run in runs if run.is_a_try]
    broken = {wish: sum(run.wish == wish for run in tries) for wish in WISHES if wish not in results}
    # Everybody's first run comes before anybody's second one, and there is no third.
    waiting = sorted((wish for wish, times in broken.items() if times < 2), key=lambda wish: (broken[wish], wish))
    if not waiting:
        return None, "every wish has a result or has had its two runs"
    money = sum(run.spent for run in runs)
    if money + ONE_RUN > ALL_RUNS:
        return None, f"{dollars(money)} are spent, so one more run could pass {dollars(ALL_RUNS)}. These wishes have no result: {', '.join(map(str, sorted(broken)))}"
    return waiting[0], None


def dollars(micro):
    return f"${micro / 1e6:.2f}"


def seconds_of(run):
    """From "Send" to the page that says how it ended, as the page of the person saw it."""
    found = re.findall(r"^ *(\d+) ms  \S+: (?:Your wish is ready to try|We didn't build this wish)$", run.text, re.M)
    return f"{int(found[-1]) / 1000:.0f}" if found else "-"


def questions(run):
    asked = [json.loads(line) for line in (run.folder / "spent.jsonl").read_text(encoding="utf-8").splitlines()]
    return " / ".join(str(sum(line.get("prompt") == prompt for line in asked)) for prompt in ("wish-check", "wish-code"))


def table(runs):
    wishes = dict(re.findall(r'^## Wish (\d+): .*\n\n> "(.+)"$', (ROOT / "evidence/plans/wishes.md").read_text(encoding="utf-8"), re.M))
    lines = ["# The runs, from their raw files", "",
             "`all.py --table` writes this file. It says how each run ended, and not if a wish is right: the judges say that.", "",
             "| Run | Commit | Wish | Words | How it ended | Tries (check / code) | Seconds | List price | Changed files | Where a program saw a change | Checks of the run |",
             "|---|---|---|---|---|---|---|---|---|---|---|"]
    for run in runs:
        got = run.outcome or {}
        ended = {"kept": "kept", "ready": "**ready to try, and the run broke after that**", "not built": f"not built: {got.get('told')}"}.get(got.get("outcome"), "**broke**")
        if run.hit_the_cap:
            ended += f", at our own cap of {dollars(ONE_RUN)} for a run"
        if not run.has_a_result:
            ended += ". **No result**" + (f", by our own fault: {run.ours}" if run.ours else "")
        checks = "all passed" if run.is_green else "**red:** " + ("; ".join(run.red) or "it ended early")
        asked = questions(run) if (run.folder / "spent.jsonl").exists() else "-"
        saw = got.get("a_program_saw_it_on")
        files = ", ".join(got.get("files", {})) or "-"
        if run.lost_files:
            files += " (not stored from a machine)"
        cells = [f"[{run.name}](results/{run.output.name})", run.commit[:8], str(run.wish), wishes[str(run.wish)], ended, asked, seconds_of(run), dollars(run.spent),
                 files, "-" if saw is None else ", ".join(saw) or "nothing", checks]
        lines.append("| " + " | ".join(" ".join(cell.replace("|", "\\|").split()) for cell in cells) + " |")
    done = {run.wish: run for run in runs if run.has_a_result}
    missing = [str(wish) for wish in WISHES if wish not in done]
    fairer = [run for wish, run in done.items() if wish >= 4]
    came_out = lambda some: sum(run.outcome["outcome"] != "not built" for run in some)
    # Of ten and of seven, whatever has no result: that one did not come out either.
    lines += ["", f"**{came_out(done.values())} of 10 wishes came out,** {came_out(fairer)} of 7 among wishes 4 to 10. "
              f"Kept: {sum(run.outcome['outcome'] == 'kept' for run in done.values())}. Without a result: {', '.join(missing) or 'none'}. {len(runs)} runs, {sum(not run.has_a_result for run in runs)} of them without a result, "
              f"{sum(not run.is_green for run in runs)} red. Together {dollars(sum(run.spent for run in runs))} at list prices.", ""]
    return "\n".join(lines)


def now():
    """As live.sh writes it into the name of a run."""
    return time.strftime("%Y-%m-%d-%H%M%S", time.gmtime())


def starts(wish):
    """The run stores everything itself. How it ended is read from its files."""
    subprocess.run([ROOT / "evidence/golden-1/live.sh"], env=dict(os.environ, WISH=str(wish)), check=False)


def goes_through(folder=RESULTS, start=starts, hold=HOLD, wait=time.sleep, check=why_not_now, clock=now):
    broke = 0
    while True:
        before = runs_in(folder)
        wish, why_not = what_next(before)
        if not wish:
            print(f"== no more runs: {why_not}", flush=True)
            return
        while hold.exists():
            print(f"== somebody else has the computer: {hold} is there", flush=True)
            wait(10)
        why_not = check(before)
        if why_not:
            sys.exit(f"== stopped: {why_not}")
        print(f"== wish {wish}, {dollars(sum(run.spent for run in before))} spent until now", flush=True)
        begun, old = clock(), {path.name for path in folder.glob("wish-??-*.txt")}
        writes_down(folder, {"begun": begun, "wish": wish})
        start(wish)
        # We saw its end. live.sh makes its file before anything else, so without a new one nothing was asked.
        files = sorted(path.stem for path in folder.glob("wish-??-*.txt") if path.name not in old)
        os.sync()
        writes_down(folder, {"ended": begun, "run": files[0] if files else None})
        new = [run for run in runs_in(folder) if run.name in files]
        if [run.wish for run in new] != [wish]:
            sys.exit(f"wanted one new run of wish {wish}, got {[run.name for run in new]}")
        [run] = new
        print(f"== {run.name}: {'a result' if run.has_a_result else 'NO RESULT'}, {'green' if run.is_green else 'red'}, {dollars(run.spent)}", flush=True)
        broke = 0 if run.has_a_result else broke + 1
        if not run.is_a_try or broke == 2:
            sys.exit("== stopped: " + ("the run broke before the AI was asked anything" if not run.is_a_try else "two runs in a row have no result") + ", so somebody has to look first")


def main():
    if sys.argv[1:] == ["--table"]:
        (HERE / "TABLE.md").write_text(table(runs_in(RESULTS)), encoding="utf-8")
    elif sys.argv[1:] == ["--plan"]:
        runs = runs_in(RESULTS)
        wish, why_not = what_next(runs)
        print(f"{len(runs)} runs, {dollars(sum(run.spent for run in runs))} spent. Next: {f'wish {wish}' if wish else why_not}")
    elif len(sys.argv) == 1:
        goes_through()
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
