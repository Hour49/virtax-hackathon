"""Tests evidence/check-readme on the README and the stored runs: `python3 evidence/test_check_readme.py`.

Nothing here names a number of the README, so a new run needs no new test. The tests change one thing in a tree of
links to this repository: a number in the table, or what the raw files say. See docs/specs/09-evidence.md."""
import functools
import json
import os
import re
import subprocess
import tempfile
import unittest
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
COMMAND = ROOT / "evidence/check-readme"
README = (ROOT / "README.md").read_text(encoding="utf-8")
HEADING = "## What ran, and what didn't pass\n"
WORDS = ("one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "sixty", "twice")
NUMBER = re.compile(rf"\]\([^)]*\)|\brelease \d+|\b(\d+(?:,\d{{3}})*|{'|'.join(WORDS)})\b", re.I)
LINE = re.compile(r"(    ok|FAILED)  (\S+)  (\S+)  (.+)")


def table():
    """Where the rows of the table begin and end in the README."""
    begin = README.index("\n|---", README.index(HEADING))
    begin = README.index("\n", begin + 1) + 1
    return begin, README.index("\n\n", begin) + 1


def numbers():
    """Each number of the table: where it is, and which row, counted from 0."""
    begin, end = table()
    found = []
    for match in NUMBER.finditer(README, begin, end):
        if match[1]:
            found.append((match.span(1), README.count("\n", begin, match.start())))
    return found


def other(number):
    """Another number, written in the same way."""
    if number[0].isdigit():
        return f"{int(number.replace(',', '')) + 1:,}"
    return "four" if number.lower() == "three" else "three"


def tree(folder, changes):
    """A root in which everything is a link to this repository, but not the changed files. None takes a file or a folder away."""
    folder = Path(folder)
    real = {Path()} | {parent for name in changes for parent in Path(name).parents}
    for place in sorted(real, key=lambda path: len(path.parts)):
        (folder / place).mkdir(exist_ok=True)
        for child in (ROOT / place).iterdir():
            name = place / child.name
            if name not in real and str(name) not in changes:
                (folder / name).symlink_to(child)
    for name, text in changes.items():
        if text is not None:
            (folder / name).write_text(text, encoding="utf-8")
    return folder


def check(changes=None):
    """(exit code, what it says) with these files changed."""
    if not COMMAND.exists():
        raise AssertionError("evidence/check-readme is not built yet")
    with tempfile.TemporaryDirectory() as folder:
        root = ["--root", str(tree(folder, changes))] if changes else []
        done = subprocess.run([COMMAND, *root], capture_output=True, text=True, timeout=60, cwd="/")
    if "Traceback" in done.stderr:
        raise AssertionError(done.stderr)
    return done.returncode, done.stdout


def side_by_side(work, things):
    with ThreadPoolExecutor(min(8, os.cpu_count() or 1)) as pool:
        return list(zip(things, pool.map(work, things), strict=True))


def failed(said):
    """The rows with a FAILED line, and these lines."""
    row, found = "", []
    for line in said.splitlines():
        if line.startswith("== "):
            row = line[3:]
        elif line.startswith("FAILED"):
            found.append((row, line))
    return found


def counts(said):
    """What was counted for each number, in the order of the table. None if that is no number."""
    lines = [LINE.fullmatch(line) for line in said.splitlines() if line.startswith(("    ok", "FAILED"))]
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
    return re.search(r"\]\((evidence/golden-2/results/[^)]+)\.txt\)", README[begin:end])[1]


def faults():
    """The one result file that the command uses."""
    _, said = check()
    found = set(re.findall(r"evidence/faults/results/[\w.-]+\.json", said))
    if len(found) != 1:
        raise AssertionError(f"one result file of the faults was wanted: {sorted(found)}")
    return found.pop()


GOLDEN_3 = "evidence/golden-3/results/golden-3-2026-12-24-054058.txt"
GOLDEN_3_ON_THE_PAGE = "evidence/golden-3/results/golden-3-2026-12-24-054254.txt"
OFFLINE = "evidence/attacks/results/offline-2026-12-24-1507.json"
TEN_WISHES = "evidence/ten-wishes/run"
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
    """The one that never worked, in both runs. The page "Try to break it" shows one of these runs."""
    return without_lines(GOLDEN_3, "MadeUpPassForItself, ") | without_lines(GOLDEN_3_ON_THE_PAGE, "MadeUpPassForItself, ")


def the_open_attack_is_stopped(result):
    next(row for row in result["rows"] if row["attack"] == "X11c")["seen"] = "stopped"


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


def the_other_run_that_passed_did_not():
    runs = [path for path in (ROOT / "evidence/golden-2/results").glob("golden-2-*.txt") if path.read_text(encoding="utf-8").endswith("\nended with: 0\n")]
    names = {str(path.relative_to(ROOT)) for path in runs} - {f"{update()}.txt"}
    return once(min(names), "\nended with: 0\n", "\nended with: 1\n")


# Words of the first cell of each row that turns red, one change in the raw files, and by how much the counts of some
# numbers differ then, at least. Empty: the files don't fit together any more, so the row may have no counts.
UPDATE, HOSTILE, SCENES = "An update", "A hostile version", "attack scenes"
BUILDER, SENTENCES, FAULTS, PIXELFED_ROW = "our own builder", "The same", "Faults", "A real app"
CHANGES = {
    "a check less": ([UPDATE], one_check_less, [-1, -1]),
    "a wish less": ([UPDATE], one_wish_less, [-1, -1]),
    "the other run that passed didn't": ([UPDATE], the_other_run_that_passed_did_not, [-1]),
    "a new version doesn't run at the end": ([UPDATE], one_new_version_that_does_not_run, [-1]),
    "a save was given back": ([UPDATE], lambda: once(f"{update()}-saves.txt", " saved\n", " given-back\n"), [-1]),
    "a check less in one of the runs": ([HOSTILE], lambda: without_lines(GOLDEN_3, "each of them has a machine of their own"), []),
    "a run less": ([HOSTILE], lambda: {GOLDEN_3: None}, [-1]),
    "an attack less": ([HOSTILE, SCENES], one_attack_less, [-1, -1, -1, -1, -1]),
    "a defence that did not matter": ([SCENES], lambda: with_json(OFFLINE, defence_that_did_not_matter), [-1]),
    "the attack that works is stopped": ([SCENES], lambda: with_json(OFFLINE, the_open_attack_is_stopped), [-1]),
    "more hostile machines": ([SCENES], lambda: with_json(OFFLINE, three_hostile_machines), []),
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
    "no harmless change is stopped": ([FAULTS], lambda: with_json(faults(), no_harmless_change_is_stopped), []),
    "a planned fault less": ([FAULTS], one_planned_fault_less, [-1]),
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


class CheckReadme(unittest.TestCase):
    maxDiff = None

    def test_the_readme_says_what_the_raw_files_say(self):
        code, said = check()
        self.assertEqual((code, failed(said)), (0, []), said)

    def test_each_number_of_the_table_has_a_line_and_a_raw_file(self):
        _, said = check()
        lines = [LINE.fullmatch(line) for line in said.splitlines() if line.startswith(("    ok", "FAILED"))]
        self.assertNotIn(None, lines, said)
        wanted = [README[begin:end] for (begin, end), _ in numbers()]
        self.assertGreater(len(wanted), 30, "this test no longer finds the numbers of the table")
        self.assertEqual([line[2] for line in lines], wanted)
        for line in lines:
            files = re.findall(r"(?:evidence|experiments)/[\w./*-]+", line[4])
            self.assertTrue(files, f"no raw file: {line[0]}")
            for file in files:
                self.assertTrue(list(ROOT.glob(file)), f"there is no {file}")
        self.assertEqual(said.splitlines()[-1], f"{len(wanted)} numbers, 0 failed")

    def test_one_changed_number_turns_it_red(self):
        def with_another(number):
            (begin, end), _ = number
            return check({"README.md": README[:begin] + other(README[begin:end]) + README[end:]})

        for ((begin, end), row), (code, said) in side_by_side(with_another, numbers()):
            with self.subTest(row=row, number=README[begin:end], before=README[begin - 30:begin]):
                self.assertEqual(code, 1, said)
                self.assertEqual(len(failed(said)), 1, said)
                where, line = failed(said)[0]
                rows = [line[3:] for line in said.splitlines() if line.startswith("== ")]
                self.assertEqual(where, rows[row], "another row is red")
                self.assertIn(f"  {other(README[begin:end])}  ", line)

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

    def test_each_number_follows_the_raw_files(self):
        """A number that is written into the command, or read from the README, stays the same whatever the files say."""
        before = counts(check()[1])
        moved = set()
        for _, (_, said) in changed():
            now = counts(said)
            self.assertEqual(len(now), len(before), said)
            moved |= {place for place, count in enumerate(now) if None not in (count, before[place]) and count != before[place]}
        still = [README[begin:end + 40] for place, ((begin, end), _) in enumerate(numbers()) if place not in moved]
        self.assertEqual(len(still), 1, f"no change of a raw file moves these: {still}")
        self.assertIn(ONLY_A_NAME, still[0])

    def test_a_missing_raw_file_is_red(self):
        self.each_raw_file_is_red(None)

    def test_a_raw_file_that_is_no_result_is_red(self):
        self.each_raw_file_is_red("[")

    def each_raw_file_is_red(self, text):
        for name, (code, said) in side_by_side(lambda name: check(dict.fromkeys(CHANGES[name][1](), text)), list(CHANGES)):
            with self.subTest(file_of=name):
                self.assertEqual(code, 1, said)
                red = [where for where, _ in failed(said)]
                self.assertEqual([row for row in CHANGES[name][0] if not any(row in where for where in red)], [], said)

    def test_the_lines_are_counted_and_not_the_sum_below_them(self):
        code, said = check(once(f"{update()}.txt", "    ok  control stopped cleanly\n", ""))
        self.assertEqual(code, 1, said)
        self.assertTrue(failed(said)[0][0].startswith("An update"), said)

    def test_no_number_comes_from_a_text_about_the_run(self):
        texts = [str(path.relative_to(ROOT)) for folder in ("evidence", "experiments/pixelfed") for path in (ROOT / folder).rglob("README.md")]
        texts += ["evidence/first-test-2/RESULT.md", "evidence/ten-wishes/second-judge/compare.txt"]
        texts += [str(path.relative_to(ROOT)) for path in (ROOT / "evidence/first-test-2/run").glob("output-*")]
        code, said = check(dict.fromkeys([text for text in texts if (ROOT / text).exists()], "nothing\n"))
        self.assertEqual((code, failed(said)), (0, []), said)

    def test_a_row_without_a_raw_file_is_red(self):
        _, end = table()
        code, said = check({"README.md": README[:end] + "| **A new thing** | Containers | It works, 7 of 7 times |\n" + README[end:]})
        self.assertEqual(code, 1, said)
        self.assertEqual({row for row, _ in failed(said)}, {"A new thing"}, said)

    def test_a_number_that_nobody_counts_is_red(self):
        (_, end), _ = numbers()[-1]
        code, said = check({"README.md": README[:end] + ", and 77 people liked it" + README[end:]})
        self.assertEqual(code, 1, said)
        self.assertEqual(len(failed(said)), 1, said)
        self.assertIn("  77  ", failed(said)[0][1])

    def test_a_readme_without_the_table_is_red(self):
        for text in (README.replace(HEADING, "## Something else\n"), "", None):
            with self.subTest(text=text and text[:20]):
                code, said = check({"README.md": text})
                self.assertEqual(code, 1, said)
                self.assertTrue(failed(said), said)


if __name__ == "__main__":
    unittest.main()
