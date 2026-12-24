# /// script
# requires-python = ">=3.11"
# dependencies = ["jsonschema==4.26.0", "beautifulsoup4==4.14.3", "html5lib==1.1", "requests==2.32.5"]
# ///
"""First test 2: do wishes survive an update? PLAN.md says what is measured and how it is counted.

  uv run ft2.py build <run> --calls 80         asks for a check and for the code of each wish, twice, and tries them on release 1
  uv run ft2.py cross <run>                    runs each of the two checks against the other one's code
  uv run ft2.py move <run> --release2 <root>   carries each wish over to release 2: git first, then the AI
  uv run ft2.py serve <run> --only 3 --on 2    starts one version for whoever judges it, and leaves it running
  uv run ft2.py clean                          removes these, and all containers that a crash left
  uv run ft2.py summary <run>                  counts

A run is a folder. It keeps every question and answer, so a stopped run goes on where it was and asks nothing twice.
A release is the root of a checkout. CHECK_RUNNER can name a program that runs the checks instead of stand_in.py: see run_check.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
import threading
import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.dont_write_bytecode = True
sys.path.insert(0, str(ROOT / "contracts"))

import requests

import ask
import rules
import stand_in
import world

TRIES = 3
NO_CHECK = {"version": 1, "names": {"links": [], "headings": [], "labels": [], "records": []}, "scenes": []}
# The words that the product will use (spec w1-15).
HINTS = {
    "change.no_match": "The lines of SEARCH are not in the file. Copy whole lines as they are there. An earlier block may have changed them.",
    "change.ambiguous": "The lines of SEARCH fit in more than one place. Add lines before or after them until they fit only one.",
    "change.missing": "There is no such file. A new file is made with NEW.",
    "change.exists": "This file exists already. It is changed with FILE.",
}


class Unusable(Exception):
    """An answer that can't be used: a failed try. `code` is for counting, the text goes into the next question."""

    def __init__(self, code, text, **more):
        super().__init__(text)
        self.record = {"usable": False, "code": code, "text": text} | more


# What the builders are asked

def read_wishes(path):
    """{number: (who, their words)}. Nothing else of that file may reach a builder, above all not how the wish is judged."""
    found = re.findall(r'^## Wish (\d+): (\w+),.*\n\n> "(.+)"$', Path(path).read_text(encoding="utf-8"), re.M)
    return {int(number): (who, words) for number, who, words in found}


def prompt(name, **values):
    """A prompt with its {{places}} filled in, all at once, so that nothing inside a value is taken for a place."""
    text = (HERE / "prompts" / name).read_text(encoding="utf-8")
    return re.sub(r"\{\{(\w+)\}\}", lambda place: values[place[1]].strip("\n"), text)


def shown(release):
    """The app and its test data as a builder sees them. The data's own small records stay out: they show how one of the wishes could work."""
    return prompt("app.md", files="\n".join(f'<file path="{path}">\n{text}</file>' for path, text in release.files.items()),
                  data=pretty({key: value for key, value in release.school.items() if key != "extras"}))


def check_question(who, words, release):
    return prompt("check.md", app=shown(release), who=who, words=words, rules=prompt("rules.md"), example=prompt("example-check.json"),
                  vocabulary=(ROOT / "contracts/check/app-names.json").read_text(encoding="utf-8"))


def change_question(who, words, release, check):
    """It holds the names of the check and nothing else of it."""
    names = rules.code_names(check) if check["scenes"] else {"version": check["version"], "names": check["names"]}
    return prompt("change.md", app=shown(release), who=who, words=words, names=pretty(names), rules=prompt("rules.md"),
                  example=prompt("example-change.txt"))


# What is done with an answer

def read(answer, reader):
    """`reader(answer)`. If only a code fence or other words around it are in the way, that is a failed try too, but it is counted apart."""
    try:
        return reader(answer)
    except rules.ContractError as error:
        only_wrapped = False
        for first, last in (("{", "}"), ("CHANGE 1\n", "\nDONE")):
            start, end = answer.find(first), answer.rfind(last)
            if 0 <= start < end:
                try:
                    reader(answer[start:end + len(last)])
                    only_wrapped = True
                except rules.ContractError:
                    pass
        raise Unusable(error.code, f"Our program can't use it: {error}", only_wrapped=only_wrapped) from error


def valid_check(text):
    check = rules.parse_json(text)
    rules.validate("check", check)
    return check


def applied(text, files):
    """rules.apply_change, but an error says in which block."""
    try:
        return rules.apply_change(text, files)
    except rules.ContractError as whole:
        lines, start = text.split("\n"), 1
        for number, end in enumerate((n for n, line in enumerate(lines) if line == "END" and lines[0] == "CHANGE 1"), 1):
            try:
                rules.apply_change("\n".join([*lines[:end + 1], "DONE"]), files)
            except rules.ContractError as error:
                raise rules.ContractError(error.code, f"{str(error).split(': ', 1)[1]}, in block {number} ({lines[start]}). "
                                          + HINTS.get(error.code, "")) from error
            start = end + 1
        raise whole


def run_check(check, url):
    """One entry per step, as stand_in.run returns them. The program in CHECK_RUNNER gets a file with the check and the address of the
    router. It prints the same list as JSON and ends with 0, whatever came out. It ends with 1 if the check breaks a rule, and with
    another number if it had trouble of its own. Then the reason is on stderr."""
    if not check["scenes"]:
        return []
    try:
        if not (program := os.environ.get("CHECK_RUNNER")):
            return stand_in.run(check, url)
        with tempfile.TemporaryDirectory(prefix="ft2-") as folder:
            store(Path(folder, "check.json"), check)
            done = subprocess.run([*program.split(), str(Path(folder, "check.json")), url], capture_output=True, text=True, encoding="utf-8")
        if done.returncode:
            raise rules.ContractError("check.refused", done.stderr[-300:]) if done.returncode == 1 else world.Trouble(f"the check runner: {done.stderr[-300:]}")
        return json.loads(done.stdout)
    except requests.RequestException as error:
        raise world.Trouble(f"the router: {type(error).__name__}") from error


def two_runs(release, files, check, place):
    """The check in two fresh worlds at the same time. Both results are kept in `place`. If they don't agree, the answer can't be used."""
    def one(number):
        with world.World(release, files) as url:
            results = run_check(check, url)
        store(place / f"run-{number}.json", results)
        return results
    try:
        with ThreadPoolExecutor(2) as pool:
            first, second = pool.map(one, (1, 2))
    except rules.ContractError as error:
        raise Unusable(error.code, f"Our program can't run the check: {error}") from error
    if [verdict(r) for r in first] != [verdict(r) for r in second]:
        raise Unusable("two_runs_differ", "Two runs of the check on the same app gave different results.")
    return first


def verdict(step):
    return step["result"], step["failure"]["reason"] if step["result"] == "failed" else None


def proves(results):
    """Without the wish an expectation has to fail, or to be out of reach because an action before it found nothing."""
    stopped = {r["scene"]: verdict(r)[1] for r in results if r["result"] == "failed" and not r["operation"].startswith("expect_")}
    return any(r["result"] == "failed" or r["result"] == "not_reached" and stopped[r["scene"]] == "not_found"
               for r in results if r["operation"].startswith("expect_"))


def usable_check(answer, release, place):
    """The acceptance rules of contracts/check, as far as they are about the app without the wish."""
    if answer.strip() == "NO CHECK":
        return NO_CHECK
    check = read(answer, valid_check)
    results = two_runs(release, None, check, place)
    steps = "\n".join(" ".join(filter(None, (f"Scene {r['scene']}, step {r['step']}: {r['operation']}", *verdict(r)))) for r in results)
    if any(verdict(r)[1] == "ambiguous_target" for r in results):
        raise Unusable("ambiguous_without_the_wish", "On the app without the change, two or more things fit where only one may. Say which one is meant.\n\n" + steps)
    if not proves(results):
        raise Unusable("proves_nothing", "On the app without the change none of its expectations failed, so it doesn't show that the change is missing.\n\n" + steps)
    return check


def works(files, release, check, place):
    """Raises Unusable unless the app runs with these files and no step of the check fails."""
    try:
        results = two_runs(release, files, check, place)
    except world.Broken as error:
        raise Unusable("broken", f"PHP can't load the app with this change:\n\n{error}") from error
    failure = next((r["failure"] for r in results if r["result"] == "failed"), None)
    if failure:
        raise Unusable("check_failed", prompt("failed.md", failure=pretty(failure)), failure=failure)


def usable_change(answer, release, check, place):
    files = read(answer, lambda text: applied(text, release.files))
    if files == release.files:
        raise Unusable("change.nothing", "It changes nothing.")
    works(files, release, check, place)
    return answer


# The steps of the test

class Asker:
    """ask.ask, but at most so many new calls."""

    def __init__(self, calls):
        self.left, self.lock = calls, threading.Lock()

    def __call__(self, question, folder):
        if not (folder / "call.json").exists():
            with self.lock:
                if not self.left:
                    raise ask.NoAnswer("no calls left, see --calls")
                self.left -= 1
        return ask.ask(question, folder)


def three_tries(question, folder, asker, use):
    """Asks until an answer can be used, at most three times. Returns what `use` made of it, or None."""
    more = ""
    for number in range(1, TRIES + 1):
        place = folder / f"try-{number}"
        started = time.monotonic()
        answer, call = asker(question + more, place)
        try:
            if call["cut_off"]:
                raise Unusable("cut_off", "It got too long and was cut off.")
            result = use(answer, place)
        except Unusable as no:
            store(place / "result.json", no.record)
            say(place, no.record["code"], started)
            more = prompt("again.md", number=str(number + 1), why=str(no), answer=answer)
        else:
            store(place / "result.json", {"usable": True})
            say(place, "usable", started)
            return result
    return None


def build(run, number, which, wish, asker, old):
    """One of two independent builds of a wish on release 1: a check that is frozen, then code that passes it."""
    folder = run / f"wish-{number:02}" / f"build-{which}"
    if (folder / "result.json").exists():
        return
    change = None
    if check := three_tries(check_question(*wish, old), folder / "check", asker, lambda answer, place: usable_check(answer, old, place)):
        store(folder / "check.json", check)
        change = three_tries(change_question(*wish, old, check), folder / "change", asker, lambda answer, place: usable_change(answer, old, check, place))
        if change:
            write(folder / "change.txt", change)
    store(folder / "result.json", {"built": bool(change), "stopped_at": None if change else "change" if check else "check"})


def built(run, number):
    """The builds of a wish that worked: [(check, change, folder)]. The first one is the one that is moved."""
    folders = [run / f"wish-{number:02}" / f"build-{which}" for which in (1, 2)]
    return [(load(f / "check.json"), (f / "change.txt").read_text(encoding="utf-8"), f) for f in folders if (f / "change.txt").exists()]


def cross(run, number, old):
    """Each check against the other build's code. A failure is told apart: did the two only choose other names, or does the page say
    something else than the other check expects?"""
    both = built(run, number)
    if len(both) < 2 or not all(check["scenes"] for check, _, _ in both):
        return
    for (check, _, mine), (_, change, _) in (both, both[::-1]):
        place = run / f"wish-{number:02}" / f"cross-{mine.name}"
        try:
            results = two_runs(old, applied(change, old.files), check, place)
            reasons = Counter(verdict(r)[1] for r in results if r["result"] == "failed")
        except Unusable as no:
            results, reasons = [], {no.record["code"]: 1}
        verdicts = "passed" if not reasons else "only other names" if set(reasons) == {"not_found"} else "says something else"
        store(place / "result.json", {"verdict": verdicts, "steps": len(results), "failed_steps": reasons})


def merged(old, mine, new):
    """A plain `git merge` of the wish into the new release. Returns all files, and the names of those in conflict."""
    with tempfile.TemporaryDirectory(prefix="ft2-") as folder:
        nobody = {f"GIT_{who}_{what}": value for who in ("AUTHOR", "COMMITTER") for what, value in (("NAME", "ft2"), ("EMAIL", "ft2@example.test"))}
        settings = os.environ | nobody | {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}  # the owner's settings must not count

        def git(*args, fails=False):
            done = subprocess.run(["git", *args], cwd=folder, env=settings, capture_output=True, text=True, encoding="utf-8")
            if done.returncode and not fails:
                raise world.Trouble(f"git {args[0]}: {done.stderr[-300:]}")
            return done

        def commit(files, *branch):
            git("checkout", "-q", "-b", *branch)
            git("rm", "-rqf", "--ignore-unmatch", ".")
            for path, text in files.items():
                Path(folder, path).parent.mkdir(parents=True, exist_ok=True)
                Path(folder, path).write_bytes(text.encode("utf-8"))
            git("add", "-A")
            git("commit", "-qm", branch[0], "--allow-empty")

        git("init", "-q")
        commit(old, "old")
        commit(mine, "wish", "old")
        commit(new, "new", "old")
        merge = git("merge", "-q", "--no-edit", "wish", fails=True)
        conflicts = git("diff", "--name-only", "--diff-filter=U").stdout.splitlines()
        if merge.returncode and not conflicts:
            raise world.Trouble(f"git merge stopped without a conflict: {merge.stderr[-300:]}")
        found = [f for f in Path(folder).rglob("*") if f.is_file() and ".git" not in f.relative_to(folder).parts]
        return {f.relative_to(folder).as_posix(): f.read_bytes().decode("utf-8") for f in sorted(found)}, conflicts


def move(run, number, wish, asker, old, new):
    """Carries a wish over to release 2 with git. If that fails, or the check does, the AI writes it again, at most three times."""
    folder = run / f"wish-{number:02}" / "move"
    if (folder / "result.json").exists() or not built(run, number):
        return
    check, change, source = built(run, number)[0]
    result = {"build": source.name, "release_has_it": False, "conflicts": [], "moved_by": None}
    if check["scenes"]:
        try:
            works(new.files, new, check, folder / "without")
            result["release_has_it"] = True
        except Unusable:
            pass
    files, result["conflicts"] = merged(old.files, applied(change, old.files), new.files)
    try:
        if result["conflicts"]:
            raise Unusable("conflict", "Git could not do it. The change and the new version changed the same lines of " + ", ".join(result["conflicts"]) + ".")
        works(files, new, check, folder / "merge")
        result["moved_by"] = "merge"
    except Unusable as no:
        result["merge"] = no.record
        why = "Git could do it, but then it didn't work. " * (not result["conflicts"]) + str(no)
        question = change_question(*wish, new, check) + prompt("move.md", why=why, old=change)
        if answer := three_tries(question, folder, asker, lambda answer, place: usable_change(answer, new, check, place)):
            write(folder / "change.txt", answer)
            result["moved_by"] = "ai"
    store(folder / "result.json", result)


def version(run, number, on, old, new):
    """All files of a wish's version on release 1 or 2."""
    _, change, _ = built(run, number)[0]
    files = applied(change, old.files)
    if on == 1:
        return files
    folder = run / f"wish-{number:02}" / "move"
    moved_by = load(folder / "result.json")["moved_by"]
    if moved_by == "ai":
        return applied((folder / "change.txt").read_text(encoding="utf-8"), new.files)
    return merged(old.files, files, new.files)[0] if moved_by else sys.exit("This wish was not moved.")


def serve(run, number, on, plain, old, new):
    """Starts a version, or the app without the wish, for whoever judges it. On release 2 it starts with the records saved on release 1."""
    extras, name = [], f"ft2-judge-{number}-{'plain' if plain else 'wish'}-"
    if on == 2 and not plain:
        before = "http://" + world.docker("port", f"{name}1-stub", "8080").splitlines()[0]
        extras = requests.get(before + "/__test/state", timeout=20).json()["seed"]["extras"]
    place = world.World(new if on == 2 else old, None if plain else version(run, number, on, old, new), extras, f"{name}{on}")
    try:
        print(place.start() + "/__dev", f"({len(extras)} records from release 1)" if extras else "")
    except BaseException:
        place.stop()
        raise


# Counting

def outcome(folder):
    """What became of a wish. judge.json is written by hand. For each release it has one true or false per "Done when" line, in their
    order, or null if the release took away what the line is about."""
    if not (folder / "move/result.json").exists():
        done = [load(place)["built"] for place in folder.glob("build-*/result.json")]
        return "never right" if len(done) == 2 and not any(done) else "not moved yet"
    if load(folder / "move/result.json")["moved_by"] is None:
        return "not moved"
    if not (folder / "judge.json").exists():
        return "moved, not judged"
    before, after = (load(folder / "judge.json")[key] for key in ("release-1", "release-2"))
    if not any(before):
        return "never right"
    return "lost unnoticed" if any(b and a is False for b, a in zip(before, after, strict=True)) else "survived"


def summary(run):
    """Every number of PLAN.md that the scripts can count."""
    wishes = sorted(run.glob("wish-*"))
    tries = [(path.parent.relative_to(run).as_posix(), load(path)) for path in sorted(run.glob("wish-*/**/try-*/result.json"))]
    calls = [call for path in run.glob("wish-*/**/call.json") if not (call := load(path)).get("made_up")]
    codes = lambda part: dict(Counter(r["code"] for place, r in tries if f"/{part}/" in place and not r["usable"]).most_common())
    used = lambda place: len(list(place.glob("try-*/result.json")))
    rows = {}
    for folder in wishes:
        moved = load(folder / "move/result.json") if (folder / "move/result.json").exists() else {}
        rows[folder.name] = {
            "builds": {f.name: load(f / "result.json") | {"tries": [used(f / "check"), used(f / "change")]} for f in sorted(folder.glob("build-*")) if (f / "result.json").exists()},
            "cross": {f.name: load(f / "result.json")["verdict"] for f in sorted(folder.glob("cross-*"))},
            "moved_by": moved.get("moved_by"), "tries_of_the_ai": used(folder / "move"), "conflicts": moved.get("conflicts"),
            "release_has_it": moved.get("release_has_it"), "outcome": outcome(folder)}
    usage = lambda key: sum(call["usage"].get(key, 0) for call in calls)
    return {"wishes": rows, "outcomes": dict(Counter(row["outcome"] for row in rows.values())),
            "answers": len(tries), "only_wrapped": sum(r.get("only_wrapped", False) for _, r in tries),
            "failed_tries": {"check": codes("check"), "change": codes("change"), "move": codes("move")},
            "calls": {"count": len(calls), "minutes": round(sum(c["duration_ms"] for c in calls) / 60000, 1),
                      "longest_minutes": round(max((c["duration_ms"] for c in calls), default=0) / 60000, 1),
                      "input_tokens": usage("input_tokens") + usage("cache_creation_input_tokens") + usage("cache_read_input_tokens"),
                      "output_tokens": usage("output_tokens"), "list_price_usd": round(sum(c["total_cost_usd"] for c in calls), 2)}}


# Files, and the command line

def pretty(value):
    return json.dumps(value, ensure_ascii=False, indent=1)


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.encode("utf-8"))


def store(path, value):
    write(path, pretty(value) + "\n")


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def say(place, what, started):
    print(f"{time.strftime('%H:%M:%S')} {'/'.join(place.parts[-4:])}: {what} after {time.monotonic() - started:.0f} s", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=("build", "cross", "move", "serve", "clean", "summary"))
    parser.add_argument("run", type=Path, nargs="?")
    parser.add_argument("--wishes", type=Path, default=ROOT / "evidence/plans/wishes.md")
    parser.add_argument("--only", type=int, nargs="+", help="numbers of wishes")
    parser.add_argument("--release1", type=Path, default=ROOT)
    parser.add_argument("--release2", type=Path)
    parser.add_argument("--calls", type=int, default=0, help="at most so many new calls, 0 if not given")
    parser.add_argument("--jobs", type=int, default=4, help="so many at the same time")
    parser.add_argument("--on", type=int, choices=(1, 2), default=1, help="serve: which release")
    parser.add_argument("--plain", action="store_true", help="serve: the app without the wish")
    args = parser.parse_args()
    if args.command == "clean":
        return world.sweep()
    if args.command == "summary":
        return print(pretty(summary(args.run)))
    wishes = {number: wish for number, wish in read_wishes(args.wishes).items() if number in (args.only or [number])}
    old, new = world.Release(args.release1), world.Release(args.release2) if args.release2 else None
    if args.command == "serve":
        return serve(args.run, *wishes, args.on, args.plain, old, new)
    asker = Asker(args.calls)
    if args.command == "move":
        new.look()
    # The first builds come first, so that a limit leaves one build of every wish and not two of the first five.
    jobs = {"build": lambda: [(build, number, which, wish, asker, old) for which in (1, 2) for number, wish in wishes.items()],
            "cross": lambda: [(cross, number, old) for number in wishes],
            "move": lambda: [(move, number, wish, asker, old, new) for number, wish in wishes.items()]}[args.command]()

    def attempt(job):
        step, *rest = job
        try:
            step(args.run, *rest)
        except (ask.NoAnswer, ask.Personal, world.Trouble) as error:
            return f"wish {rest[0]} stopped: {type(error).__name__}: {error}"

    try:
        with ThreadPoolExecutor(args.jobs) as pool:
            stopped = list(filter(None, pool.map(attempt, jobs)))
    finally:
        world.sweep(f"ft2={world.RUN}")
    print("\n".join(stopped))
    sys.exit(bool(stopped))


if __name__ == "__main__":
    main()
