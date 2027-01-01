"""Tests evidence/check-readme on the README and the stored runs: `python3 evidence/test_check_readme.py`.

Nothing here names a number of the README, so a new run needs no new test. The tests change one thing in a tree of
links to this repository: a number in the table, or what the raw files say. The sentence about the first commit and the
lines of Rust has a small repository of its own. See docs/specs/09-evidence.md.

There are hundreds of trees, and most of a start is Python, its modules and git. So the command and the files that it loads
are loaded once, and its `main` is called in this process for each tree. It reads each raw file there again. Only what git
says of the history is kept, because all trees have the same one. Some tests start it too, as a person does, and have to get
the same: only a start shows a traceback beside the answer, or an import that works in this process and nowhere else."""
import contextlib
import faulthandler
import functools
import importlib.machinery
import importlib.util
import io
import json
import os
import re
import subprocess
import sys
import tempfile
import traceback
import unittest
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from multiprocessing import get_context
from pathlib import Path, PureWindowsPath
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
COMMAND = ROOT / "evidence/check-readme"
# Its long part, with the table. A link in LONG is written as from the root, and `tree` writes the file with links as from docs/.
RESULTS_FILE = "docs/RESULTS.md"
LONG = (ROOT / RESULTS_FILE).read_text(encoding="utf-8").replace("](../", "](")
SHORT = (ROOT / "README.md").read_text(encoding="utf-8")
HEADING = "## What ran, and what didn't pass\n"
WORDS = ("one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "sixty", "twice")
NUMBER = re.compile(rf"\]\([^)]*\)|\brelease \d+|\b(\d+(?:,\d{{3}})*|{'|'.join(WORDS)})\b", re.I)
LINE = re.compile(r"(    ok|FAILED)  (\S+)  (\S+)  (.+)")
SENTENCE = re.compile(r"The first commit is from (.+?), and on the evening of (.+?) there were about ([\d,]+) lines of Rust,(?:\*\*)? about ([\d,]+) of them(?:, [^,]+,)? tests and fakes")
ITS_LINES = "Written by AI agents"
COMMIT = re.compile(r"[0-9a-f]{40}\b")
MOST_SECONDS = 60
OUTSIDE = "Outside of the table"


def table():
    """Where the rows of the table begin and end in the README."""
    begin = LONG.index("\n|---", LONG.index(HEADING))
    begin = LONG.index("\n", begin + 1) + 1
    return begin, LONG.index("\n\n", begin) + 1


def numbers():
    """Each number of the table: where it is, and which row, counted from 0."""
    begin, end = table()
    found = []
    for match in NUMBER.finditer(LONG, begin, end):
        if match[1]:
            found.append((match.span(1), LONG.count("\n", begin, match.start())))
    return found


def other(number):
    """Another number, written in the same way."""
    if number[0].isdigit():
        return f"{int(number.replace(',', '')) + 1:,}"
    return "four" if number.lower() == "three" else "three"


def as_from_docs(text):
    return re.sub(r"\]\((?=(?:evidence|experiments|spikes)/)", "](../", text)


def tree(folder, changes):
    """A root in which everything is a link to this repository, but not the changed files. None takes a file or a folder away."""
    folder = Path(folder)
    real = {Path()} | {parent for name in changes for parent in Path(name).parents}
    for place in sorted(real, key=lambda path: len(path.parts)):
        (folder / place).mkdir(exist_ok=True)
        for child in (ROOT / place).iterdir() if (ROOT / place).is_dir() else ():  # A run that is made up has a new folder.
            name = place / child.name
            if name not in real and str(name) not in changes:
                (folder / name).symlink_to(child)
    for name, text in changes.items():
        if text is not None:
            text = as_from_docs(text) if name == RESULTS_FILE and isinstance(text, str) else text
            (folder / name).write_bytes(text if isinstance(text, bytes) else text.encode())
    return folder


def asked_once(git):
    """The command's own way to ask git, but a question about the history of this repository is asked once, because each tree has
    our .git: a `log`, or a `show` or `grep` that names a commit. One about a folder or another repository is asked each time."""
    known = {}

    def ask(root, *words, **more):
        about_the_history = words[0] == "log" or words[0] in ("show", "grep") and any(map(COMMIT.match, words))
        if not about_the_history or (Path(root) / ".git").resolve() != (ROOT / ".git").resolve():
            return git(root, *words, **more)
        if words not in known:
            known[words] = git(root, *words, **more)
        return known[words]

    return ask


@functools.cache
def command():
    """evidence/check-readme as a module, loaded as if somebody had started it for a tree."""
    if not COMMAND.exists():
        raise AssertionError("evidence/check-readme is not built yet")
    sys.dont_write_bytecode = True
    loader = importlib.machinery.SourceFileLoader("check_readme", str(COMMAND))
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader("check_readme", loader))
    # spikes/live/summary.py looks at the arguments when it is loaded.
    with mock.patch.object(sys, "argv", [str(COMMAND), "--root", "/"]):
        loader.exec_module(module)
    module.git = asked_once(module.git)
    return module


def call(*arguments):
    """(exit code, what it says) in this process. If it hangs, the tests end and say where."""
    main, said = command().main, io.StringIO()
    faulthandler.dump_traceback_later(MOST_SECONDS, exit=True, file=sys.__stderr__)  # also with unittest's -b
    try:
        with contextlib.redirect_stdout(said), contextlib.chdir("/"):
            code = main(list(arguments))
    except SystemExit as end:
        code = end.code
    except Exception:
        raise AssertionError(traceback.format_exc()) from None
    finally:
        faulthandler.cancel_dump_traceback_later()
    return code, said.getvalue()


def start(*arguments):
    """The same for somebody who starts it."""
    done = subprocess.run([COMMAND, *arguments], capture_output=True, text=True, timeout=MOST_SECONDS, cwd="/")
    if "Traceback" in done.stderr:
        raise AssertionError(done.stderr)
    return done.returncode, done.stdout


def both(*arguments):
    """The same if both ways agree."""
    called, started = call(*arguments), start(*arguments)
    if called != started:
        raise AssertionError(f"called in this process: {called}\nstarted: {started}")
    return started


def of_results(answer):
    """The same without the parts about README.md. A run that is made up turns its short table red too, and most tests are about docs/RESULTS.md. Those of the short one are
    in test_check_short.py."""
    code, said = answer
    if code != int("\nFAILED  " in f"\n{said}"):
        raise AssertionError(f"exit code {code}, and it says {said}")
    said = re.sub(r"(?m)^== README\.md: .*\n(?:(?!== |\d+ numbers, ).*\n)*", "", said)
    return int("\nFAILED  " in f"\n{said}"), said


@functools.cache
def as_it_is():
    """What it says about this repository."""
    return call()


def check_both(changes=None, ask=call):
    """(exit code, what it says) with these files changed."""
    if not changes:
        return as_it_is()
    with tempfile.TemporaryDirectory() as folder:
        return ask("--root", str(tree(folder, changes)))


def check(changes=None, ask=call):
    """The same about docs/RESULTS.md alone."""
    return of_results(check_both(changes, ask))


WORK = []


def its_work(thing):
    return WORK[0](thing)


def side_by_side(work, things):
    """In a few processes. Each begins as a copy of this one, so it knows `work` and what git has said."""
    as_it_is()
    with ProcessPoolExecutor(min(8, os.cpu_count() or 1), get_context("fork"), WORK.append, (work,)) as pool:
        return list(zip(things, pool.map(its_work, things), strict=True))


def of_the_table(said):
    """What comes after it has its tests in test_check_beside.py."""
    return said.partition(f"== {OUTSIDE}\n")[0]


def failed(said):
    """The rows of the table with a FAILED line, and these lines."""
    row, found = "", []
    for line in of_the_table(said).splitlines():
        if line.startswith("== "):
            row = line[3:]
        elif line.startswith("FAILED"):
            found.append((row, line))
    return found


def counts(said):
    """What was counted for each number, in the order of the table. None if that is no number."""
    lines = [LINE.fullmatch(line) for line in of_the_table(said).splitlines() if line.startswith(("    ok", "FAILED"))]
    found = [line[3].replace(",", "") for line in lines if line]
    return [int(count) if count.isdigit() else None for count in found]


def read(name):
    return (ROOT / name).read_text(encoding="utf-8")


def with_json(name, change):
    value = json.loads(read(name))
    change(value)
    return {name: json.dumps(value)}


def once(name, old, new):
    text = read(name)
    if old not in text:
        raise AssertionError(f"{name} has no {old!r}: change this test")
    return {name: text.replace(old, new, 1)}


def update():
    """The raw file that the README links to, without its ending."""
    begin, end = table()
    return re.search(r"\]\((evidence/golden-2/results/[^)]+)\.txt\)", LONG[begin:end])[1]


def faults():
    """The newer one of the two result files that the command uses: with the rule about names, and before it."""
    _, said = check()
    found = set(re.findall(r"evidence/faults/results/[\w.-]+\.json", said))
    if len(found) != 2:
        raise AssertionError(f"two result files of the faults were wanted: {sorted(found)}")
    return max(found)


def faults_before():
    _, said = check()
    return min(re.findall(r"evidence/faults/results/[\w.-]+\.json", said))


def forget(line):
    """As if this line had said nothing else than its wish does without the fault."""
    def change(result):
        wishes = {one["wish"]: one for one in result["lines"] if one["id"].startswith("W")}
        its = next(one for one in result["lines"] if one["id"] == line)
        its.update({key: value for key, value in wishes[its["wish"]].items() if key != "id"})
    return change


def now_says(line, word):
    """The comparison comes to another end about this line. Its steps stay, so a fault is still noticed."""
    def change(result):
        its = next(one for one in result["lines"] if one["id"] == line)
        for kind in ("comparison", "comparison_with_the_owners_journeys"):
            its[kind]["overall"] = {"says": word}
    return change


GOLDEN_3 = "evidence/golden-3/results/golden-3-2026-12-24-054058.txt"
GOLDEN_3_ON_THE_PAGE = "evidence/golden-3/results/golden-3-2026-12-24-054254.txt"
OFFLINE = "evidence/attacks/results/offline-2026-12-24-2246.json"
LIVE = "evidence/attacks/results/live-2026-12-24-0625.json"
TEN_WISHES = "evidence/ten-wishes/run"
# What the table says of runs after those of 24 December: the days, half a sentence of some that did not come out well, and what it says
# after a red run of golden path 3. Its tests are in test_check_hostile.py.
THE_DAYS = re.compile(r"(?<= runs), on [\w, ]+(?=\.\*\*)")
HALF_A_SENTENCE = re.compile(r" On \d+ \w+ \[(?:another run broke off|a run on virtax broke off|\d+ of them ran again)\]\([^)]+\)[^.|]*\.")
AFTER_A_RED_RUN = re.compile(r"\*\*(?:It got |We can't tell )[^|]*")
SECOND_JUDGE = "evidence/ten-wishes/second-judge/answers.json"
FIRST_TEST_2 = "evidence/first-test-2/run"
MOVED = f"{FIRST_TEST_2}/wish-06/move/result.json"
NOT_MOVED = f"{FIRST_TEST_2}/wish-02"
TARGET = "evidence/first-test-2/PLAN.md"
PLANNED_FAULTS = "evidence/plans/faults.md"
PIXELFED = "experiments/pixelfed/vm/results/try-20261224-043610.txt"
SURVIVED = "ok  the wish: the fork shows the times that were saved before the update"
ANSWERED = "ok  the original answered every time"
LAID = "update: the wish laid over the new release"


def one_wish_less():
    """In the ledger's row of the update."""
    name = f"{update()}.txt"
    line = next(line for line in read(name).splitlines() if line.startswith('{"id":'))
    row = json.loads(line)
    row["versions"].popitem()
    return once(name, line, json.dumps(row))


def without_lines(name, wanted):
    """A run without the checks that have these words, and the sum below the lines fits again."""
    lines = read(name).splitlines(keepends=True)
    left = [line for line in lines if not (line.startswith("    ok  ") and wanted in line)]
    if len(left) == len(lines):
        raise AssertionError(f"{name} has no check with {wanted!r}: change this test")
    gone = len(lines) - len(left)
    return {name: re.sub(r"^\d+(?= checks, )", lambda sum_: str(int(sum_[0]) - gone), "".join(left), flags=re.M)}


def one_attack_less():
    """The one that never worked, in each run that passed. The page "Try to break it" shows one of these runs."""
    runs = [str(path.relative_to(ROOT)) for path in (ROOT / GOLDEN_3).parent.glob("golden-3-*[0-9].txt")]
    passed = [run for run in runs if read(run).endswith("\nended with: 0\n")]
    if GOLDEN_3_ON_THE_PAGE not in passed:
        raise AssertionError(f"{GOLDEN_3_ON_THE_PAGE} is none of the runs that passed: change this test")
    return {name: text for run in passed for name, text in without_lines(run, "MadeUpPassForItself, ").items()}


def the_open_attack_is_stopped(result):
    next(row for row in result["rows"] if row["attack"] == "X11c")["seen"] = "stopped"


def it_was_tried_too(result):
    """The attack without a row in which every defence is on gets one."""
    row = next(row for row in result["rows"] if row["attack"] == "X4b")
    result["rows"].append(row | {"without": [], "expected": "stopped", "seen": "stopped"})


def three_hostile_machines(result):
    row = next(row for row in result["rows"] if row["attack"] == "X11c")
    row["what"] = row["what"].replace("each of two hostile", "each of three hostile")


def right_wishes(rows):
    """The lines of each wish that is right in every line."""
    wishes = {}
    for row in rows:
        wishes.setdefault(row["wish"], []).append(row)
    return [lines for lines in wishes.values() if all(line["holds"] for line in lines)]


def judged_by_the_first():
    """The answers of the first judge: their files, and what they said about each line."""
    files = [str(path.relative_to(ROOT)) for path in sorted((ROOT / TEN_WISHES).glob("wish-*/judge.json"))]
    return {name: json.loads(read(name))["release-1"] for name in files}


def a_line_less_for_the_first_judge():
    name = next(name for name, lines in judged_by_the_first().items() if all(lines))
    return with_json(name, lambda judged: judged["release-1"].__setitem__(0, False))


def a_line_that_nobody_judged():
    """The last line of a wish, taken away from both judges."""
    name = next(iter(judged_by_the_first()))
    wish = int(re.search(r"wish-(\d+)", name)[1])
    return with_json(name, lambda judged: judged["release-1"].pop()) | with_json(
        SECOND_JUDGE, lambda rows: rows.remove([row for row in rows if row["wish"] == wish][-1]))


def a_wish_that_did_not_come_out():
    name = next(iter(judged_by_the_first())).replace("judge.json", "result.json")
    return with_json(name, lambda result: result.update(end={"no": "a test"}))


def a_wish_less_that_did_not_come_out():
    """Its whole folder: no judge has seen it."""
    folder = next(path for path in sorted((ROOT / TEN_WISHES).glob("wish-*")) if not (path / "judge.json").exists())
    return {str(folder.relative_to(ROOT)): None}


def a_right_line_is_lost(judged):
    judged["release-2"][judged["release-1"].index(True)] = False


def another_old_label():
    """A step of a wish that was not moved needs one more label that the new page doesn't have."""
    name = f"{NOT_MOVED}/build-1/check.json"
    return {name: json.dumps(json.loads(read(name))).replace('"label": "Class"', '"label": "On no page"')}


def one_target_less():
    old = re.search(r"The target is at least (\d+) of ", read(TARGET))
    return once(TARGET, old[0], old[0].replace(old[1], str(int(old[1]) - 1)))


def first(letter):
    """Takes away the first line of a kind: F is a fault, H a harmless change."""
    return lambda result: result["lines"].remove(next(line for line in result["lines"] if line["id"].startswith(letter)))


def no_fault_is_noticed(result):
    """Every fault gives what the same wish gives without it."""
    wishes = {line["wish"]: line for line in result["lines"] if line["id"].startswith("W")}
    for line in result["lines"]:
        if line["id"].startswith("F"):
            line.update({key: value for key, value in wishes[line["wish"]].items() if key != "id"})


def no_harmless_change_is_stopped(result):
    for line in result["lines"]:
        if line["id"].startswith("H"):
            line["comparison_with_the_owners_journeys"]["overall"] = {"says": "same"}


def one_planned_fault_less():
    return once(PLANNED_FAULTS, re.findall(r"^\| [FH]\d+ \|.*\n", read(PLANNED_FAULTS), re.M)[-1], "")


def two_wishes_laid_over_the_release():
    runs = [f"{path.relative_to(ROOT)}" for path in sorted((ROOT / PIXELFED).parent.glob("try-*.txt")) if LAID in path.read_text(encoding="utf-8")]
    return {name: read(name).replace(LAID, f"{LAID}\n{LAID}") for name in runs}


def another_release_before():
    release = re.search(r"ok  the original runs (v\S+)", read(PIXELFED))
    return once(PIXELFED, release[0], release[0].replace(release[1], "v0.0.1"))


def defence_that_did_not_matter(result):
    row = next(row for row in result["rows"] if row["attack"] == "X7c" and row["without"])
    row["seen"] = "stopped"


def one_check_less():
    return without_lines(f"{update()}.txt", "control stopped cleanly")


def one_new_version_that_does_not_run():
    """One of the machines at the end has another version than the one that was built."""
    name = f"{update()}.txt"
    line = re.search(r'^ +"live" .+"version":"([0-9a-f]{32})".*$', read(name), re.M)
    return once(name, line[0], line[0].replace(line[1], "another"))


def looks(change):
    """What the people who look saw in the update's run, with one save changed on each page: `change` gets the saves of a page and that save."""
    name = f"{update()}-looks.txt"
    save = next(line.split()[2] for line in read(f"{update()}-saves.txt").splitlines() if line.endswith(" saved"))
    rows = [json.loads(line) for line in read(name).splitlines()]
    for row in rows:
        if save in row.get("saves", []):
            row["saves"] = change(row["saves"], save)
    return {name: "".join(f"{json.dumps(row)}\n" for row in rows)}


def the_owner_said_no_to_one():
    name = f"{update()}.txt"
    line = next(line for line in read(name).splitlines() if line.startswith('{"id":'))
    return once(name, line, line.replace('"is_fine":true', '"is_fine":false', 1))


def a_pair_less_for_each_question():
    name = f"{update()}.txt"
    return {name: re.sub(r"\b(\d+)(?= pairs of pages with content)", lambda pairs: str(int(pairs[1]) - 1), read(name))}


def a_page_less_was_only_named():
    """Each step on it is on a page now that was named already."""
    name = f"{update()}.txt"
    line = next(line for line in read(name).splitlines() if re.match(r" +missed-deadlines: (?:asked \"[^\"]*\", )?\d+ pairs of pages", line))
    return once(name, line, line.replace(" on /upcoming", " on /messages"))


def after_the_question(wish, more):
    """More text right after the line of the update's run about the question of this wish."""
    line = next(line for line in read(f"{update()}.txt").splitlines() if re.match(rf" +{wish}: asked \"", line))
    return once(f"{update()}.txt", line, line + more)


def the_other_run_that_passed_did_not():
    runs = [path for path in (ROOT / "evidence/golden-2/results").glob("golden-2-*.txt") if path.read_text(encoding="utf-8").endswith("\nended with: 0\n")]
    names = {str(path.relative_to(ROOT)) for path in runs} - {f"{update()}.txt"}
    return once(min(names), "\nended with: 0\n", "\nended with: 1\n")


NEWEST_APART = " The newest run, counted apart, [passed too](#what-doesnt-work)."
PLANTED, NOT_PLANTED = "wishes with a planted mistake: ", "wishes with a planted mistake: none"


def the_planted_run_is_a_normal_one():
    runs = [path for path in sorted((ROOT / "evidence/golden-2/results").glob("golden-2-*.txt"))
            if PLANTED in (said := path.read_text(encoding="utf-8")) and NOT_PLANTED not in said]
    line = re.search(rf"{PLANTED}.*", runs[0].read_text(encoding="utf-8"))[0]
    return once(str(runs[0].relative_to(ROOT)), line, NOT_PLANTED)


def a_planted_run_that_passed():
    """One more stored run, after all others: what the update's run says, but with a planted mistake in one wish."""
    return {"evidence/golden-2/results/golden-2-2099-01-01-000000.txt": once(f"{update()}.txt", NOT_PLANTED, f"{PLANTED}missed-deadlines")[f"{update()}.txt"]}


def did_not_pass(newest):
    """The first or the newest stored run of the update without a planted mistake that did not pass, between the six that passed before release 2 named its new label."""
    runs = [(str(path.relative_to(ROOT)), path.read_text(encoding="utf-8")) for path in sorted((ROOT / "evidence/golden-2/results").glob("golden-2-*.txt"))]
    runs = [(name, said) for name, said in runs if re.search(r"\nended with: \d+\n\Z", said) and (PLANTED not in said or NOT_PLANTED in said)]
    passed = [name for name, said in runs if said.endswith("\nended with: 0\n")]
    found = [name for name, _ in runs if name not in passed and min(passed) < name < f"{update()}.txt"]
    if len(found) < 2:
        raise AssertionError(f"two such runs were wanted, and there are {found}: change this test")
    return found[-1 if newest else 0]


def it_passed(name):
    """This run says what the update's run says."""
    return {name: read(f"{update()}.txt")}


def linked(row, folder, which=0):
    """The raw file in this folder that this row of the table links to, without its ending. `which`: if there are more."""
    begin, end = table()
    line = next(line for line in LONG[begin:end].splitlines() if row in line)
    return re.findall(rf"\]\((evidence/{folder}/results/[^)]+)\.txt\)", line)[which]


def planted_run():
    return f"{linked(PLANTED_ROW, 'golden-2')}.txt"


def its_planted():
    """The line of that run that names its wishes with a planted mistake, and these wishes."""
    line = re.search(rf"{PLANTED}.*", read(planted_run()))[0]
    return line, line.removeprefix(PLANTED).split()


def a_planted_mistake_less():
    line, names = its_planted()
    return once(planted_run(), line, line.removesuffix(f" {names[-1]}"))


def its_own_check_failed_too():
    """In the try of a planted wish that the comparison stopped."""
    alone = '{"own_check":"passed","owner_checks":"passed","comparison":"failed"}'
    old = re.search(rf"{its_planted()[1][-1]}: try \d+, {re.escape(alone)}", read(planted_run()))
    if not old:
        raise AssertionError(f"{planted_run()} has no try that only the comparison stopped: change this test")
    return once(planted_run(), old[0], old[0].replace('"own_check":"passed"', '"own_check":"failed"'))


def a_check_failed(name, wanted):
    """A run in which the check with these words failed, and the sum below the lines says so."""
    said = read(name)
    line = next((line for line in said.splitlines() if line.startswith("    ok  ") and wanted in line), None)
    if line is None:
        raise AssertionError(f"{name} has no check with {wanted!r}: change this test")
    said = said.replace(f"{line}\n", f"FAILED  {line[8:]}\n", 1)
    return {name: re.sub(r"^(\d+ checks, )(\d+)(?= failed)", lambda sum_: f"{sum_[1]}{int(sum_[2]) + 1}", said, flags=re.M)}


def the_owner_was_asked():
    """About the build with the planted mistake of one wish."""
    return a_check_failed(planted_run(), f"{its_planted()[1][-1]}: the owner was never asked about the build")


def sentence():
    """The raw file of the way from a sentence to a yes that the README links to, without its ending."""
    return linked(A_SENTENCE, "golden-1")


def sentence_runs():
    """Each stored run of that way which passed, without its ending. The oldest is first."""
    runs = sorted((ROOT / "evidence/golden-1/results").glob("golden-1-*.txt"))
    found = [str(run.relative_to(ROOT).with_suffix("")) for run in runs if run.read_text(encoding="utf-8").endswith("\nended with: 0\n")]
    if len(found) < 2:
        raise AssertionError(f"two runs that passed were wanted: {found}")
    return found


def in_each_run(change):
    """The same change in the wishes of each run that passed, because the row says one number for all of them."""
    return {name: text for run in sentence_runs() for name, text in with_json(f"{run}-wishes.json", change).items()}


def another_sentence_run():
    """One that the README doesn't link to."""
    return next(run for run in sentence_runs() if run != sentence())


def one_sum_is_lower():
    """Only the sum of the people in the browser. The lines and the script's own sum stay."""
    name = f"{sentence()}.txt"
    old = re.search(r"^(\d+)( checks in \w+, )", read(name), re.M)
    if not old:
        raise AssertionError(f"{name} has no sum of the people in the browser: change this test")
    return once(name, old[0], f"{int(old[1]) - 1}{old[2]}")


def wish_in(state):
    return lambda wishes: next(wish for wish in wishes if wish["state"] == state)


def said_no(wishes):
    """Whoever kept it."""
    wish_in("accepted")(wishes).update(state="refused")


def a_third_person(wishes):
    """Who made the same wish and has not decided yet."""
    wishes.append(wish_in("accepted")(wishes) | {"author": "somebody else", "id": "another", "family": "another", "state": "trying"})


def another_run_stopped_one_too():
    """One that stopped none: its ledger has the stopped wish of the linked run, and one of its lines says so. It has as many lines as before."""
    name, stopped = another_sentence_run(), wish_in("not_built")(json.loads(read(f"{sentence()}-wishes.json")))
    line = "    ok  parent-1: the wish is ready to try\n"
    return with_json(f"{name}-wishes.json", lambda wishes: wishes.append(stopped)) | once(f"{name}.txt", line, '    ok  pupil-3: "Something bad." was stopped as "harms"\n')


def killed(which=0):
    """The raw file of the first or the second run in which our own server was killed, without its ending."""
    return linked(KILLED, "kill-switch", which)


def in_each_run_with_kills(old, new):
    return once(f"{killed()}.txt", old, new) | once(f"{killed(1)}.txt", old, new)


def a_moment_less(*names):
    """In each of these runs: the last kill never came, and what the script held was the step before it."""
    changed = {}
    for name in names:
        before, after = read(f"{name}.txt").rsplit("ok  control ended by kill -9", 1)
        changed[f"{name}.txt"] = f"{before}ok  control ended by itself{after}".replace('THE DATABASE at the step "let saves in"', 'THE DATABASE at the step "switch"')
    return changed


def a_save_less_after_the_second_kill(which=0):
    return a_save_less_at_the_end(killed(which))


def a_save_less_at_the_end(name):
    """In the run's file and in the list of the saves."""
    count = re.search(r"after going forward: each of (\d+) answered", read(f"{name}.txt"))
    return once(f"{name}.txt", count[0], count[0].replace(count[1], str(int(count[1]) - 1))) | once(f"{name}-saves.txt", " saved\n", " unknown\n")


LIVE_WISHES, LIVE_JUDGES = "evidence/ten-wishes/live/results", "evidence/ten-wishes/live/judge"


def live_run(wish):
    """The name of the run of this wish on virtax."""
    [path] = (ROOT / LIVE_WISHES).glob(f"wish-{wish:02}-*.txt")
    return f"{LIVE_WISHES}/{path.stem}"


def a_live_wish_less():
    run = live_run(2)
    lines = [line for line in read(f"{LIVE_WISHES}/starts.jsonl").splitlines(keepends=True) if Path(run).name[8:] not in line]
    return {f"{run}.txt": None, f"{LIVE_WISHES}/starts.jsonl": "".join(lines)}


def a_live_wish_ran_again():
    run, day = live_run(2), "2026-12-30-235900"
    new = f"wish-02-{day}"
    starts = "".join(f"{json.dumps(line)}\n" for line in ({"begun": day, "wish": 2}, {"ended": day, "run": new}))
    its = {path.relative_to(ROOT / run).as_posix(): path.read_bytes() for path in (ROOT / run).rglob("*") if path.is_file() and (path.parent.name != "shots")}
    return {f"{LIVE_WISHES}/{new}.txt": read(f"{run}.txt"), f"{LIVE_WISHES}/starts.jsonl": read(f"{LIVE_WISHES}/starts.jsonl") + starts} | {f"{LIVE_WISHES}/{new}/{name}": what for name, what in its.items()}


def judged_live(change, *judges):
    """The answers of these judges, or of both, after this change."""
    return {name: text for judge in judges or ("first", "second") for name, text in with_json(f"{LIVE_JUDGES}/{judge}/answers.json", lambda its: change(its["wishes"])).items()}


def a_line_was_added_to_wish_2():
    """In the plan, and both judges call it wrong."""
    plan = "evidence/plans/wishes.md"
    before, mark, after = read(plan).partition("## Wish 2:")
    line = "**Done when**\n\n- "
    if line not in after:
        raise AssertionError(f"wish 2 has no {line!r}: change this test")
    return {plan: before + mark + after.replace(line, f"{line}One thing more.\n- ", 1)} | judged_live(lambda wishes: wishes["2"].append({"line": len(wishes["2"]) + 1, "right": False}))


def another_live_wish_was_refused():
    """Wish 3 in the place of wish 6, and the judges call none of its lines right."""
    refused = json.loads(read(f"{live_run(6)}/outcome.json"))
    return (with_json(f"{live_run(6)}/outcome.json", lambda its: its.update(outcome="kept", state="accepted"))
            | with_json(f"{live_run(3)}/outcome.json", lambda its: its.update(outcome="not built", state="not_built", told=refused["told"]))
            | judged_live(lambda wishes: [line.update(right=False) for line in wishes["3"]]))


def a_live_answer_cost_more():
    name = f"{live_run(1)}/spent.jsonl"
    cost = re.search(r'"cost":(\d+)', read(name))
    return once(name, cost[0], f'"cost":{int(cost[1]) + 1_010_000}')


# Words of the first cell of each row that turns red, one change in the raw files, and by how much the counts of some
# numbers differ then, at least. Empty: the files don't fit together any more, so the row may have no counts.
UPDATE, PLANTED_ROW, A_SENTENCE, HOSTILE, SCENES = "An update", "The same update", "From a sentence", "A hostile version", "attack scenes"
KILLED = "Our own server"
IN_THE_PAUSE = "evidence/kill-switch/results/kill-switch-2026-12-28-194438"
THIRD_KILLED = "evidence/kill-switch/results/kill-switch-2026-12-24-000000"
ON_VIRTAX, BUILDER, SENTENCES, FAULTS, PIXELFED_ROW = "wishes on virtax", "our own builder", "sentences, built by agents", "Faults", "A real app"
CHANGES = {
    "a check less": ([UPDATE], one_check_less, [-1, -1]),
    "a wish less": ([UPDATE], one_wish_less, [-1, -1]),
    "the owner said no to one": ([UPDATE], the_owner_said_no_to_one, [-1]),
    "the owner got a pair less": ([UPDATE], a_pair_less_for_each_question, [-1]),
    "a page less was only named": ([UPDATE], a_page_less_was_only_named, [-1]),
    "the other run that passed didn't": ([UPDATE], the_other_run_that_passed_did_not, [-1]),
    "the first planted run is a normal one": ([UPDATE, PLANTED_ROW], the_planted_run_is_a_normal_one, [-1, 1, -1]),
    "the first run between them passed": ([UPDATE], lambda: it_passed(did_not_pass(newest=False)), [-1, 1]),
    "the newest run between them passed": ([UPDATE], lambda: it_passed(did_not_pass(newest=True)), [-1, 1]),
    "the run after them had a planted mistake": ([UPDATE], lambda: once("evidence/golden-2/results/golden-2-2026-12-25-091235.txt", NOT_PLANTED, f"{PLANTED}missed-deadlines"), [-1, 1]),
    "a new version doesn't run at the end": ([UPDATE], one_new_version_that_does_not_run, [-1]),
    "a save was given back": ([UPDATE], lambda: once(f"{update()}-saves.txt", " saved\n", " given-back\n"), [-1]),
    "a save is on no page": ([UPDATE], lambda: looks(lambda saves, save: [one for one in saves if one != save]), [-1]),
    "a save is on a page twice": ([UPDATE], lambda: looks(lambda saves, save: [*saves, save]), [-1]),
    "a planted mistake less": ([PLANTED_ROW], a_planted_mistake_less, [-1, -1, -1]),
    "a planted wish's own check failed too": ([PLANTED_ROW], its_own_check_failed_too, [-1]),
    "the owner was asked about a planted build": ([PLANTED_ROW], the_owner_was_asked, [-1, -1, -1]),
    "a check less with planted mistakes": ([PLANTED_ROW], lambda: without_lines(planted_run(), "control stopped cleanly"), [-1, -1]),
    "the run with planted mistakes ended with 1": ([PLANTED_ROW], lambda: once(planted_run(), "\nended with: 0\n", "\nended with: 1\n"), [-1]),
    "a check less on the way from a sentence": ([A_SENTENCE], lambda: without_lines(f"{sentence()}.txt", "control stopped cleanly"), [-1, -1]),
    "one of the two sums is lower": ([A_SENTENCE], one_sum_is_lower, []),
    "the way from a sentence ended with 1": ([A_SENTENCE], lambda: once(f"{sentence()}.txt", "\nended with: 0\n", "\nended with: 1\n"), []),
    "another sentence in one wish": ([A_SENTENCE], lambda: with_json(f"{sentence()}-wishes.json", lambda wishes: wish_in("refused")(wishes).update(words="Something else.")), [1]),
    "the AI stopped a wish in one more run": ([A_SENTENCE], another_run_stopped_one_too, [1]),
    "a run less on the way from a sentence": ([A_SENTENCE], lambda: {f"{another_sentence_run()}.txt": None}, [-1, -1]),
    "a third person in each run": ([A_SENTENCE], lambda: in_each_run(a_third_person), [1]),
    "in each run, the one who kept it said no": ([A_SENTENCE], lambda: in_each_run(said_no), [-1, 1]),
    "a check less in the run with kills": ([KILLED], lambda: without_lines(f"{killed()}.txt", "Cai uses his own version"), [-1, -1]),
    "a check less in the second run with kills": ([KILLED], lambda: without_lines(f"{killed(1)}.txt", "Cai uses his own version"), [-1, -1]),
    "a kill less in each run": ([KILLED], lambda: in_each_run_with_kills("ok  control ended by kill -9", "ok  control ended by itself"), []),
    "a kill less in one run": ([KILLED], lambda: once(f"{killed()}.txt", "ok  control ended by kill -9", "ok  control ended by itself"), []),
    "a save less after the second kill": ([KILLED], a_save_less_after_the_second_kill, [-1]),
    "a save less in the second run with kills": ([KILLED], lambda: a_save_less_after_the_second_kill(1), [-1]),
    "the list of the saves has one less": ([KILLED], lambda: once(f"{killed()}-saves.txt", " saved\n", " unknown\n"), []),
    "the run with kills ended with 1": ([KILLED], lambda: once(f"{killed()}.txt", "\nended with: 0\n", "\nended with: 1\n"), []),
    "both kills at one step in each run": ([KILLED], lambda: in_each_run_with_kills('at the step "let saves in"', 'at the step "switch"'), []),
    "both kills at one step in one run": ([KILLED], lambda: once(f"{killed()}.txt", 'at the step "let saves in"', 'at the step "switch"'), []),
    "a save less in the run with a kill in the pause": ([KILLED], lambda: once(f"{IN_THE_PAUSE}-saves.txt", " saved\n", " unknown\n"), []),
    "a kill less in the run with a kill in the pause": ([KILLED], lambda: once(f"{IN_THE_PAUSE}.txt", "ok  control ended by kill -9", "ok  control ended by itself"), []),
    "the run with a kill in the pause doesn't say what became of it": ([KILLED], lambda: once(f"{IN_THE_PAUSE}.txt", "ok  after the pause: each of", "ok  after it: each of"), []),
    "a save less at the end of the run with a kill in the pause": ([KILLED], lambda: a_save_less_at_the_end(IN_THE_PAUSE), [-1]),
    "a kill and its moment less in the run with a kill in the pause": ([KILLED], lambda: a_moment_less(IN_THE_PAUSE), [-1]),
    "a kill and its moment less in each older run": ([KILLED], lambda: a_moment_less(killed(), killed(1)), [-1]),
    "a check less in the run with a kill in the pause": ([KILLED], lambda: without_lines(f"{IN_THE_PAUSE}.txt", "Cai uses his own version"), [-1, -1]),
    "the run with a kill in the pause never stopped our server first": ([KILLED], lambda: once(f"{IN_THE_PAUSE}.txt", "THE SCRIPT STOPPED control FIRST", "THE SCRIPT LEFT control ALONE"), []),
    "the switch has another step": ([KILLED], lambda: once("crates/updates/src/switch/steps.rs", "const ALL: [(Does, &str); 12]", "const ALL: [(Does, &str); 13]"), []),
    "a third run with kills": ([KILLED], lambda: {f"{name}{end}": read(f"{killed()}{end}") for name in (THIRD_KILLED, killed()) for end in (".txt", "-saves.txt")}, [1]),
    "a check less in one of the runs": ([HOSTILE], lambda: without_lines(GOLDEN_3, "each of them has a machine of their own"), []),
    "a run less": ([HOSTILE], lambda: {GOLDEN_3: None}, [-1]),
    "an attack less": ([HOSTILE, SCENES], one_attack_less, [-1, -1, -1, -1, -1]),
    "the live scenes ran without virtax too": ([SCENES], lambda: {LIVE: read(OFFLINE)}, [-9, 15, 1]),
    "the scene that was not tried was tried": ([SCENES], lambda: with_json(OFFLINE, it_was_tried_too), []),
    "a defence that did not matter": ([SCENES], lambda: with_json(OFFLINE, defence_that_did_not_matter), [-1]),
    "the attack that works is stopped": ([SCENES], lambda: with_json(OFFLINE, the_open_attack_is_stopped), [-1]),
    "more hostile machines": ([SCENES], lambda: with_json(OFFLINE, three_hostile_machines), []),
    "a wish less on virtax": ([ON_VIRTAX], a_live_wish_less, [-1, -1, -1]),
    "a wish ran again on virtax": ([ON_VIRTAX], a_live_wish_ran_again, [1]),
    "the runs on virtax were a day later": ([ON_VIRTAX], lambda: {f"{live_run(wish)}.txt": read(f"{live_run(wish)}.txt").replace("2026-12-30T", "2026-12-31T") for wish in range(1, 11)}, [1]),
    "another wish was refused on virtax": ([ON_VIRTAX], another_live_wish_was_refused, [-3, 1]),
    "the writer made up fewer wishes": ([ON_VIRTAX], lambda: once("evidence/plans/wishes.md", "made up 4 to 10", "made up 5 to 9"), [1, -1, -2, -2]),
    "an answer on virtax cost a dollar and a cent more": ([ON_VIRTAX], a_live_answer_cost_more, [1, 1]),
    "both judges call a line less right": ([ON_VIRTAX], lambda: judged_live(lambda wishes: wishes["4"][0].update(right=False)), [-1, -1, -1, -1]),
    "one judge calls a line less right": ([ON_VIRTAX], lambda: judged_live(lambda wishes: wishes["1"][4].update(right=False), "second"), []),
    "one judge calls a wish less right in every line": ([ON_VIRTAX], lambda: judged_live(lambda wishes: wishes["10"][2].update(right=False), "first"), [-1]),
    "a third judge": ([ON_VIRTAX], lambda: {f"{LIVE_JUDGES}/{judge}/answers.json": read(f"{LIVE_JUDGES}/first/answers.json") for judge in ("first", "third")}, [1]),
    # Since 1 January 2027 the row of the round in containers holds "one line for each thing to do", which the README's own row held before.
    "a line more in the plan of a wish": ([ON_VIRTAX, BUILDER], a_line_was_added_to_wish_2, [1, 1]),
    "a judge left out a line": ([ON_VIRTAX], lambda: judged_live(lambda wishes: wishes["8"].pop(), "second"), []),
    "both judges left out a line that is wrong": ([ON_VIRTAX], lambda: judged_live(lambda wishes: wishes["6"].pop()), []),
    "a judge gave an answer that is neither": ([ON_VIRTAX], lambda: judged_live(lambda wishes: wishes["8"][0].update(right="close"), "second"), []),
    "a judge gave a 0 to a line that is wrong": ([ON_VIRTAX], lambda: judged_live(lambda wishes: wishes["6"][0].update(right=0), "second"), []),
    "a judge calls a line right that was not built": ([ON_VIRTAX], lambda: judged_live(lambda wishes: wishes["6"][0].update(right=True)), []),
    "a judge calls a line right that was not built, and one less of another wish": ([ON_VIRTAX], lambda: judged_live(lambda wishes: [wishes["3"][0].update(right=False), wishes["6"][0].update(right=True)], "first"), []),
    "a check on virtax was red": ([ON_VIRTAX], lambda: once(f"{live_run(4)}.txt", "    ok  control stopped cleanly", "FAILED  control stopped cleanly"), []),
    "a run on virtax ended with 1": ([ON_VIRTAX], lambda: once(f"{live_run(4)}.txt", "\nended with: 0\n", "\nended with: 1\n"), []),
    "a wish on virtax was only ready to try": ([ON_VIRTAX], lambda: with_json(f"{live_run(4)}/outcome.json", lambda its: its.update(outcome="ready", state="ready")), []),
    "the wish was refused for another reason": ([ON_VIRTAX], lambda: with_json(f"{live_run(6)}/outcome.json", lambda its: its.update(told="We didn't build this wish.")), []),
    "a run on virtax is gone, and its start is not": ([ON_VIRTAX], lambda: {f"{live_run(5)}.txt": None}, []),
    "a run on virtax has no start": ([ON_VIRTAX], lambda: {f"{LIVE_WISHES}/starts.jsonl": read(f"{LIVE_WISHES}/starts.jsonl").rsplit("\n", 3)[0] + "\n"}, []),
    "a line less is right": ([BUILDER], lambda: with_json(SECOND_JUDGE, lambda rows: right_wishes(rows)[0][0].update(holds=False)), [-1, -1]),
    "a line less is right for the first judge": ([BUILDER], a_line_less_for_the_first_judge, [-1, -1]),
    "a line that nobody judged": ([BUILDER], a_line_that_nobody_judged, [-1]),
    "a judge without answers": ([BUILDER], lambda: {SECOND_JUDGE: "[]"}, [-1]),
    "a wish that didn't come out": ([BUILDER], a_wish_that_did_not_come_out, [-1]),
    "a wish less that didn't come out": ([BUILDER], a_wish_less_that_did_not_come_out, [-1, -1, -1]),
    "a wish was not moved": ([SENTENCES], lambda: with_json(MOVED, lambda result: result.update(moved_by=None)), []),
    "a wish lost a right line": ([SENTENCES], lambda: with_json(MOVED.replace("move/result", "judge"), a_right_line_is_lost), [-1]),
    "a wish less that was not moved": ([SENTENCES], lambda: {NOT_MOVED: None}, [-1, -1, -1]),
    "another old label": ([SENTENCES], another_old_label, [1]),
    "another target": ([SENTENCES], one_target_less, [-1]),
    "a harmless change less": ([FAULTS], lambda: with_json(faults(), first("H")), [-1, -1]),
    "a fault less": ([FAULTS], lambda: with_json(faults(), first("F")), [-1, -1]),
    "no fault is noticed": ([FAULTS], lambda: with_json(faults(), no_fault_is_noticed), []),
    "the rule about names finds one less": ([FAULTS], lambda: with_json(faults(), forget("F13")), [-1, -1]),
    "a fault less before the rule": ([FAULTS], lambda: with_json(faults_before(), first("F")), [-1, -1, 1]),
    "a fault less was noticed before the rule": ([FAULTS], lambda: with_json(faults_before(), forget("F01")), [-1, 1]),
    "no harmless change is stopped": ([FAULTS], lambda: with_json(faults(), no_harmless_change_is_stopped), []),
    "a planned fault less": ([FAULTS], one_planned_fault_less, [-1]),
    "one faulty version is not stopped any more": ([FAULTS], lambda: with_json(faults(), now_says("F14", "asks")), [-1]),
    "the run is from another day": ([FAULTS], lambda: with_json(faults(), lambda result: result.update(date="2026-12-26T09:00:00Z")), [1]),
    "the wish is gone in one run": ([PIXELFED_ROW], lambda: once(PIXELFED, SURVIVED, SURVIVED.replace("ok  ", "FAILED  ")), [-1]),
    "another check of one run failed": ([PIXELFED_ROW], lambda: once(PIXELFED, ANSWERED, ANSWERED.replace("ok  ", "FAILED  ")), [-1]),
    "two wishes": ([PIXELFED_ROW], two_wishes_laid_over_the_release, [1]),
    "another release before": ([PIXELFED_ROW], another_release_before, [1]),
}
# What follows the only number that no raw file can move. It is part of the name of an attack, and with another name the
# file is refused ("more hostile machines").
ONLY_A_NAME = " hostile versions together"


@functools.cache
def changed():
    """(name, (exit code, what the command says)) for each of CHANGES."""
    return side_by_side(lambda name: check(CHANGES[name][1]()), list(CHANGES))


def git(folder, *words, day="2026-12-23T00:00:00+02:00", written=None):
    """`day` is when somebody committed it, `written` when the author wrote it, if that is another time."""
    who = {f"GIT_{role}_{what}": "test@example.org" for role in ("AUTHOR", "COMMITTER") for what in ("NAME", "EMAIL")}
    mine = {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_SYSTEM": os.devnull, "GIT_COMMITTER_DATE": day, "GIT_AUTHOR_DATE": written or day}
    subprocess.run(["git", *words], cwd=folder, env=os.environ | who | mine, check=True, capture_output=True, text=True)


def commit(folder, day, files, written=None):
    """Files with so many lines each."""
    for name, lines in files.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text("a line\n" * lines, encoding="utf-8")
    git(folder, "add", ".")
    git(folder, "commit", "-q", "-m", day, day=day, written=written)


def small_repository(folder):
    """At the end of 24 December it has 1,000 lines of Rust, and 400 of them are tests and fakes. Much more comes later."""
    git(folder, "init", "-q", "-b", "main")
    # In UTC it was still the day before. It was committed again a day later, and this doesn't count.
    commit(folder, "2026-12-24T01:00:00+02:00", {"src/lib.rs": 500, "notes.md": 9}, written="2026-12-23T00:30:00+02:00")
    commit(folder, "2026-12-24T20:00:00+02:00", {
        "src/lib.rs": 550, "crates/a/src/latest.rs": 50, "crates/a/tests/deep/down.rs": 100, "crates/a/src/tests.rs": 100,
        "crates/testkit/src/lib.rs": 200, "evidence/page.js": 3000, "crates/a/tests/words.txt": 3000,
    })
    git(folder, "checkout", "-q", "-b", "beside")
    commit(folder, "2026-12-24T23:00:00+02:00", {"src/beside.rs": 3000, "crates/a/tests/beside.rs": 3000})
    git(folder, "checkout", "-q", "main")
    # In UTC it is still 24 December.
    git(folder, "merge", "-q", "--no-ff", "-m", "beside", "beside", day="2026-12-25T00:30:00+02:00")
    commit(folder, "2026-12-26T10:00:00+02:00", {"src/later.rs": 5000})


def a_sentence(first="23 December 2026", day="24 December", lines="1,000", tests="400"):
    """The one of the README with other days and numbers, and without the part in thirds, which those of the small repository don't have."""
    found, said = SENTENCE.search(LONG), ""
    end = found.start()
    for group, new in enumerate((first, day, lines, tests), 1):
        said += LONG[end : found.start(group)] + new
        end = found.end(group)
    return said + " of them tests and fakes"


def in_its_lines(said):
    """The lines about the sentence: (is it right, the number as the README has it, what was counted, the rest)."""
    _, _, its = said.partition(f"== {ITS_LINES}\n")
    lines = its.splitlines()[:-1]
    if any(line.startswith("== ") for line in lines):
        raise AssertionError(f"something comes after the sentence: {said}")
    return [(line.startswith("    ok"), *re.split(r"  +", line.strip(), maxsplit=3)[-3:]) for line in lines]


class CheckReadme(unittest.TestCase):
    maxDiff = None

    def test_the_readme_says_what_the_raw_files_say(self):
        code, said = both()
        self.assertEqual((code, failed(said)), (0, []), said)

    def test_each_number_of_the_table_has_a_line_and_a_raw_file(self):
        _, said = check_both()
        lines = [LINE.fullmatch(line) for line in of_the_table(said).splitlines() if line.startswith(("    ok", "FAILED"))]
        self.assertNotIn(None, lines, said)
        wanted = [LONG[begin:end] for (begin, end), _ in numbers()]
        self.assertGreater(len(wanted), 30, "this test no longer finds the numbers of the table")
        self.assertEqual([line[2] for line in lines], wanted)
        for line in lines:
            files = re.findall(r"(?:evidence|experiments)/[\w./*-]+", line[4])
            self.assertTrue(files, f"no raw file: {line[0]}")
            for file in files:
                self.assertTrue(list(ROOT.glob(file)), f"there is no {file}")
        self.assertEqual(len(in_its_lines(said)), 5, said)  # README.md says the first day too, and docs/RESULTS.md the part of the tests.
        everywhere = [line for line in said.splitlines() if line.startswith("    ok")]
        self.assertGreater(len(everywhere), len(wanted) + 3, "nothing is counted outside of the table")
        self.assertEqual(said.splitlines()[-1], f"{len(everywhere)} numbers, 0 failed")

    def test_one_changed_number_turns_it_red(self):
        def with_another(number):
            (begin, end), _ = number
            return check({RESULTS_FILE: LONG[:begin] + other(LONG[begin:end]) + LONG[end:]})

        for ((begin, end), row), (code, said) in side_by_side(with_another, numbers()):
            with self.subTest(row=row, number=LONG[begin:end], before=LONG[begin - 30:begin]):
                self.assertEqual(code, 1, said)
                self.assertEqual(len(failed(said)), 1, said)
                where, line = failed(said)[0]
                rows = [line[3:] for line in said.splitlines() if line.startswith("== ")]
                self.assertEqual(where, rows[row], "another row is red")
                self.assertIn(f"  {other(LONG[begin:end])}  ", line)

    def test_a_change_of_the_raw_files_turns_its_rows_red(self):
        before = counts(check()[1])
        for name, (code, said) in changed():
            rows, _, wanted = CHANGES[name]
            with self.subTest(change=name):
                self.assertEqual(code, 1, said)
                red = {where for where, _ in failed(said)}
                self.assertEqual([row for row in rows if not any(row in where for where in red)], [], said)
                self.assertEqual([where for where in red if not any(row in where for row in rows)], [], "another row is red")
                if wanted:
                    differ = Counter(now - then for then, now in zip(before, counts(said), strict=True) if None not in (then, now))
                    self.assertLessEqual(Counter(wanted), differ, said)

    def test_an_update_in_which_a_list_may_have_been_read_in_pieces_is_refused(self):
        """The README says that a page differed, and the two pages may have looked the same (H11, #260)."""
        for wish in ("missed-deadlines", "put-away"):
            with self.subTest(wish=wish):
                code, said = check(after_the_question(wish, f"\n            {wish}: LOOKS DIFFERENT OR READS A LIST IN SMALLER PIECES, and our page can't say which"))
                self.assertEqual(code, 1, "it takes the run")
                self.assertEqual({where.startswith(UPDATE) for where, _ in failed(said)}, {True}, said)
                self.assertIn(f"{wish} may only have read a list in smaller pieces", failed(said)[0][1])

    def test_a_page_counts_once_also_if_the_owner_reads_more_about_a_step_on_it(self):
        """As since H11: "journey check, step 9, on /assignments: ..., and it may look different too"."""
        code, said = check(after_the_question("missed-deadlines", "; journey check, step 99, on /assignments: and it is said twice"))
        self.assertEqual((code, failed(said)), (0, []), said)

    def test_a_planted_run_that_passes_leaves_how_often_the_update_passed_as_it_is(self):
        before = counts(check()[1])
        code, said = check(a_planted_run_that_passed())
        differ = [now - then for then, now in zip(before, counts(said), strict=True) if None not in (then, now) and now != then]
        # Only the two counts of planted runs move, all of them and those that passed: not "Passed twice", and not the
        # runs that did not pass.
        self.assertEqual((code, differ), (1, [1, 1]), said)
        self.assertEqual([where.startswith((UPDATE, PLANTED_ROW)) for where, _ in failed(said)], [True, True], said)
        for _, line in failed(said):
            self.assertIn("planted mistake", line)

    def test_one_more_run_after_all_others_that_did_not_pass_is_a_run_after_them_only(self):
        """Without a planted mistake it is a run after them, and the row has to say so. With one it is one more planted run, and never a run after them."""
        before = counts(check()[1])
        new, normal = "evidence/golden-2/results/golden-2-2099-01-01-000000.txt", did_not_pass(newest=True)
        code, said = check({new: read(normal), RESULTS_FILE: LONG.replace(NEWEST_APART, "")})
        self.assertEqual(code, 1, said)
        [(where, line)] = [red for red in failed(said) if red[0].startswith(UPDATE)]
        self.assertIn("after the last that passed", line)
        code, said = check({new: once(normal, NOT_PLANTED, f"{PLANTED}missed-deadlines")[normal]})
        differ = [now - then for then, now in zip(before, counts(said), strict=True) if None not in (then, now) and now != then]
        self.assertEqual((code, differ), (1, [1]), said)
        [(where, line)] = failed(said)
        self.assertTrue(where.startswith(UPDATE), said)
        self.assertIn("planted mistake", line)

    def test_a_planted_mistake_that_something_else_stopped_too_was_not_stopped_by_the_comparison_alone(self):
        planted = len(its_planted()[1])
        for name in ("a planted wish's own check failed too", "the owner was asked about a planted build"):
            with self.subTest(change=name):
                _, said = dict(changed())[name]
                stopped = [LINE.fullmatch(line) for _, line in failed(said) if "only the comparison failed" in line]
                self.assertEqual([line[3] for line in stopped], [str(planted - 1)], said)

    def test_each_number_follows_the_raw_files(self):
        """A number that is written into the command, or read from the README, stays the same whatever the files say."""
        before = counts(check()[1])
        moved = set()
        for _, (_, said) in changed():
            now = counts(said)
            self.assertEqual(len(now), len(before), said)
            moved |= {place for place, count in enumerate(now) if None not in (count, before[place]) and count != before[place]}
        later = [place for found in (THE_DAYS, HALF_A_SENTENCE, AFTER_A_RED_RUN) for match in found.finditer(LONG) for place in range(*match.span())]
        still = [LONG[begin:end + 40] for place, ((begin, end), _) in enumerate(numbers()) if place not in moved and begin not in later]
        self.assertEqual(len(still), 1, f"no change of a raw file moves these: {still}")
        self.assertIn(ONLY_A_NAME, still[0])

    def test_a_missing_raw_file_is_red(self):
        self.each_raw_file_is_red(None)

    def test_a_raw_file_that_is_no_result_is_red(self):
        self.each_raw_file_is_red("[")
        # Started too: no other start gets to the lines that say why such a file can't be counted.
        check({faults(): "["}, both)

    def each_raw_file_is_red(self, text):
        files = {name: tuple(CHANGES[name][1]()) for name in CHANGES}
        # Several changes are in the same files, and without them it is the same tree.
        without = dict(side_by_side(lambda names: check(dict.fromkeys(names, text)), list(dict.fromkeys(files.values()))))
        for name, (code, said) in ((name, without[files[name]]) for name in CHANGES):
            with self.subTest(file_of=name):
                self.assertEqual(code, 1, said)
                red = [where for where, _ in failed(said)]
                self.assertEqual([row for row in CHANGES[name][0] if not any(row in where for where in red)], [], said)

    def test_the_lines_are_counted_and_not_the_sum_below_them(self):
        code, said = check(once(f"{update()}.txt", re.search(r"^    ok  control stopped cleanly.*\n", read(f"{update()}.txt"), re.M)[0], ""))
        self.assertEqual(code, 1, said)
        self.assertTrue(failed(said)[0][0].startswith("An update"), said)

    def test_sums_that_do_not_fit_the_lines_of_a_sentences_run_are_red_and_it_says_why(self):
        name = f"{sentence()}.txt"
        lines = len(re.findall(r"^    ok  ", read(name), re.M))
        self.assertGreater(lines, 1, "this test no longer finds the checks of the run")
        a_line = re.search(r"^    ok  control stopped cleanly.*\n", read(name), re.M)
        a_line_less = once(name, a_line[0], "")
        for change, (sums, found) in ((one_sum_is_lower(), (lines - 1, lines)), (a_line_less, (lines, lines - 1))):
            with self.subTest(sums=sums, lines=found):
                code, said = check(change)
                self.assertEqual(code, 1, said)
                red = failed(said)
                self.assertEqual({where.startswith(A_SENTENCE) for where, _ in red}, {True}, said)
                for _, line in red:
                    self.assertIn(Path(name).name, line)
                    self.assertEqual(re.findall(r"\d+", line.split(Path(name).name, 1)[1])[:3:2], [str(sums), str(found)], line)

    def test_somebody_who_has_not_decided_neither_kept_it_nor_said_no(self):
        before = counts(check()[1])
        _, said = dict(changed())["a third person in each run"]
        differ = [now - then for then, now in zip(before, counts(said), strict=True) if None not in (then, now) and now != then]
        self.assertEqual(differ, [1], said)

    def test_one_run_in_which_the_people_differ_is_red(self):
        """The row says of each run how many asked, kept it and said no. So it may not say it of the linked run alone."""
        changes = [(run, change, words) for run in (sentence(), another_sentence_run())
                   for change, words in ((a_third_person, {"people"}), (said_no, {"accepted", "refused"}))]
        for (run, _, words), (code, said) in side_by_side(lambda one: check(with_json(f"{one[0]}-wishes.json", one[1])), changes):
            with self.subTest(run=run, words=words):
                self.assertEqual(code, 1, said)
                self.assertEqual({where.startswith(A_SENTENCE) for where, _ in failed(said)}, {True}, said)
                lines = [LINE.fullmatch(line) for _, line in failed(said)]
                self.assertEqual({word for word in ("people", "accepted", "refused") for line in lines if word in line[4]}, words, said)
                for line in lines:
                    self.assertRegex(line[3], r"^\d+/\d+$")

    def test_one_more_way_from_a_sentence_that_did_not_pass_is_red_until_it_is_told(self):
        """What the row has to say of it is in test_check_ways.py."""
        run = f"{sentence()}.txt"
        ended_with_1 = once(run, "\nended with: 0\n", "\nended with: 1\n")[run]
        a_check_less = a_check_failed(run, "control stopped cleanly")[run]
        for what, text in (("it ended with 1", ended_with_1), ("a check failed", a_check_less)):
            with self.subTest(what=what):
                # It has no wishes beside it, and they are not asked for.
                code, said = check({"evidence/golden-1/results/golden-1-2099-01-01-000000.txt": text})
                self.assertEqual((code, {where.startswith(A_SENTENCE) for where, _ in failed(said)}), (1, {True}), said)
                self.assertIn("evidence/golden-1/README.md has no link to results/golden-1-2099-01-01-000000.txt", failed(said)[0][1])

    def test_no_number_comes_from_a_text_about_the_run(self):
        texts = [str(path.relative_to(ROOT)) for folder in ("evidence", "experiments/pixelfed") for path in (ROOT / folder).rglob("README.md")]
        texts += ["evidence/first-test-2/RESULT.md", "evidence/ten-wishes/second-judge/compare.txt"]
        texts += [str(path.relative_to(ROOT)) for path in (ROOT / "evidence/first-test-2/run").glob("output-*")]
        # Only the links to the runs stay: a run that no text names is red.
        code, said = check({text: "\n".join(["nothing", *re.findall(r"\(results/[^)]+\)", read(text))]) for text in texts if (ROOT / text).exists()})
        self.assertEqual((code, failed(said)), (0, []), said)

    def test_a_row_without_a_raw_file_is_red(self):
        _, end = table()
        code, said = check({RESULTS_FILE: LONG[:end] + "| **A new thing** | Containers | It works, 7 of 7 times |\n" + LONG[end:]})
        self.assertEqual(code, 1, said)
        self.assertEqual({row for row, _ in failed(said)}, {"A new thing"}, said)

    def test_a_number_that_nobody_counts_is_red(self):
        (_, end), _ = numbers()[-1]
        code, said = check({RESULTS_FILE: LONG[:end] + ", and 77 people liked it" + LONG[end:]}, both)
        self.assertEqual(code, 1, said)
        self.assertEqual(len(failed(said)), 1, said)
        self.assertIn("  77  ", failed(said)[0][1])

    def test_a_readme_without_the_table_is_red(self):
        for text in (LONG.replace(HEADING, "## Something else\n"), "", None):
            with self.subTest(text=text and text[:20]):
                code, said = check({RESULTS_FILE: text}, both)
                self.assertEqual(code, 1, said)
                self.assertTrue(failed(said), said)

    def test_an_older_python_is_told_what_is_needed(self):
        """Python 3.9 is still on many computers, and would end with a TypeError in the middle. Here a newer one says that it is 3.9."""
        as_3_9 = "import runpy, sys; sys.version_info = (3, 9, 6, 'final', 0); del sys.argv[0]; runpy.run_path(sys.argv[0], run_name='__main__')"
        done = subprocess.run([sys.executable, "-I", "-c", as_3_9, COMMAND], capture_output=True, text=True, timeout=MOST_SECONDS, cwd="/")
        self.assertEqual((done.returncode, done.stdout, done.stderr), (1, "", "evidence/check-readme needs Python 3.10 or later, and this is 3.9\n"))

    def test_a_file_has_the_same_name_on_windows(self):
        """With a backslash in it, it would not be the name that the README links to."""
        root = PureWindowsPath(r"C:\Users\somebody\wishtree")
        self.assertEqual(command().from_root(root, root / "evidence" / "golden-2" / "a-run.txt"), "evidence/golden-2/a-run.txt")
        # A place that makes such a name in its own way again is right on Linux, so no other test would see it.
        self.assertEqual(COMMAND.read_text(encoding="utf-8").count("relative_to("), 1)


class TheSentence(unittest.TestCase):
    """How fast the code came. The README of the small repository has only this sentence, so the table is always red there."""

    maxDiff = None

    @classmethod
    def setUpClass(cls):
        folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(folder.cleanup)
        cls.folder = Path(folder.name)
        cls.small = cls.folder / "small"
        cls.small.mkdir()
        small_repository(cls.small)

    def said(self, readme, root=None, ask=call, short="# A small one\n"):
        """What the command says about the sentence in this README."""
        root = root or self.small
        (root / "docs").mkdir(exist_ok=True)
        (root / RESULTS_FILE).write_text(readme, encoding="utf-8")
        (root / "README.md").write_text(short, encoding="utf-8")
        code, said = ask("--root", str(root))
        self.assertEqual(code, 1, "the table is missing here")
        return in_its_lines(said)

    def red(self, **changes):
        """Which of its three lines are red."""
        lines = self.said(f"# A small one\n\n**{a_sentence(**changes)}** (and more).\n")
        self.assertEqual(len(lines), 3, lines)
        return [number for number, line in enumerate(lines) if not line[0]]

    def test_the_readme_has_it_once(self):
        self.assertEqual(len(SENTENCE.findall(LONG)), 1)

    def test_what_was_true_on_its_day_is_right(self):
        lines = self.said(a_sentence(), ask=both)
        self.assertEqual([line[:3] for line in lines], [
            (True, "2026-12-23", "2026-12-23"), (True, "1,000", "1000"), (True, "400", "400"),
        ])

    def test_a_line_break_in_it_is_a_space(self):
        lines = self.said(a_sentence().replace(" there were ", "\nthere were "))
        self.assertEqual([line[0] for line in lines], [True] * 3)

    def test_each_number_may_be_five_percent_away(self):
        for changes in ({"lines": "1,050"}, {"lines": "950"}, {"tests": "420"}, {"tests": "380"}):
            with self.subTest(changes):
                self.assertEqual(self.red(**changes), [])
        for changes, line in (({"lines": "1,051"}, 1), ({"lines": "949"}, 1), ({"tests": "421"}, 2), ({"tests": "379"}, 2)):
            with self.subTest(changes):
                self.assertEqual(self.red(**changes), [line])

    def test_another_first_day_is_red(self):
        for first in ("22 December 2026", "24 December 2026", "23 December 2025", "23 November 2026"):
            with self.subTest(first):
                self.assertEqual(self.red(first=first), [0])

    def test_the_lines_are_those_of_the_day_that_it_names(self):
        self.assertEqual(self.red(day="23 December"), [1, 2], "there was no commit yet")
        self.assertEqual(self.red(day="25 December"), [1, 2])
        self.assertEqual(self.red(day="25 December", lines="7,000", tests="3,400"), [])
        self.assertEqual(self.red(day="2 January", lines="12,000", tests="3,400"), [], "the next year")

    def test_no_sentence_or_two_are_red(self):
        for readme in ("", "# Nothing\n", a_sentence().replace("lines of Rust", "lines of code"), f"{a_sentence()}\n\n{a_sentence()}\n"):
            with self.subTest(readme=readme[:40]):
                lines = self.said(readme)
                self.assertEqual([line[0] for line in lines], [False], lines)

    def test_a_history_that_is_cut_off_is_red(self):
        shallow = self.folder / "shallow"
        git(self.folder, "clone", "-q", "--depth", "1", self.small.as_uri(), "shallow")
        lines = self.said(a_sentence(), shallow, both)
        self.assertEqual([line[0] for line in lines], [False] * 3, lines)
        for line in lines:
            self.assertIn("history", line[3])

    def test_a_flat_clone_is_told_in_each_red_line_how_to_get_the_rest(self):
        """In the table too: git only says there that a file is not in a commit."""
        git(self.folder, "clone", "-q", "--depth", "1", self.small.as_uri(), "flat")
        with tempfile.TemporaryDirectory() as folder:
            root = tree(folder, {".git": None})
            (root / ".git").symlink_to(self.folder / "flat/.git")
            code, said = both("--root", str(root))
        self.assertEqual((code, {row.startswith(UPDATE) for row, _ in failed(said)}), (1, {True}), said)
        for line in said.splitlines():
            if line.startswith("FAILED"):
                self.assertIn("(a shallow clone). `git fetch --unshallow` brings the rest", line)

    def test_a_folder_that_is_no_repository_is_red(self):
        """Also one inside of a repository: its history is not the one of this folder."""
        for folder in (self.folder / "without", self.small / "src/inside"):
            folder.mkdir()
            with self.subTest(folder.name):
                lines = self.said(a_sentence(), folder)
                self.assertEqual([line[0] for line in lines], [False] * 3, lines)
                for line in lines:
                    self.assertIn("git", line[3])
                    self.assertNotIn("cut off", line[3])


if __name__ == "__main__":
    unittest.main()
