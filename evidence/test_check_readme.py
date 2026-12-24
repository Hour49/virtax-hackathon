"""Tests evidence/check-readme on the README and the stored runs: `python3 evidence/test_check_readme.py`.

Nothing here names a number of the README, so a new run needs no new test. The tests change one thing in a tree of
links to this repository: a number in the table, or one line of a raw file. See docs/specs/09-evidence.md."""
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
    """A root in which everything is a link to this repository, but not the changed files. None takes a file away."""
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


def one_harmless_change_less(result):
    result["lines"].remove(next(line for line in result["lines"] if line["id"].startswith("H")))


def one_broken_page_more():
    return once(f"{update()}-pages.txt", " page ", " broken 500 ")


GOLDEN_3 = "evidence/golden-3/results/golden-3-2026-12-24-054058.txt"
OFFLINE = "evidence/attacks/results/offline-2026-12-24-1507.json"
SECOND_JUDGE = "evidence/ten-wishes/second-judge/answers.json"
MOVED = "evidence/first-test-2/run/wish-06/move/result.json"
PIXELFED = "experiments/pixelfed/vm/results/try-20261224-043610.txt"
SURVIVED = "ok  the wish: the fork shows the times that were saved before the update"
ANSWERED = "ok  the original answered every time"


def defence_that_did_not_matter(result):
    row = next(row for row in result["rows"] if row["attack"] == "X7c" and row["without"])
    row["seen"] = "stopped"


def one_check_less():
    """And the sum below the lines fits again."""
    name = f"{update()}.txt"
    text = once(name, "    ok  control stopped cleanly\n", "")[name]
    return {name: re.sub(r"^\d+(?= checks, )", lambda sum_: str(int(sum_[0]) - 1), text, flags=re.M)}


def one_new_version_that_does_not_run():
    """One of the machines at the end has another version than the one that was built."""
    name = f"{update()}.txt"
    line = re.search(r'^ +"live" .+"version":"([0-9a-f]{32})".*$', read(name), re.M)
    return once(name, line[0], line[0].replace(line[1], "another"))


# The first words of a row, one change in one of its raw files, and by how much the counts of some of its numbers differ
# then, at least. Empty: the files don't fit together any more, so the row may have no counts.
CHANGES = {
    "a page more is broken": ("An update", one_broken_page_more, [1]),
    "a check less": ("An update", one_check_less, [-1, -1]),
    "the AI built a wish again that git had moved": ("An update", lambda: once(f"{update()}.txt", '"how":"carried_over"', '"how":"rebuilt"'), [-1, 1]),
    "a new version doesn't run at the end": ("An update", one_new_version_that_does_not_run, [-1, -1]),
    "the owner was not asked about a wish": ("An update", lambda: once(f"{update()}.txt", '"owner":{', '"nobody":{'), [-1]),
    "nobody was told of the update": ("An update", lambda: once(f"{update()}-pages.txt", " told-of-the-update ", " page "), [-1]),
    "a save was given back": ("An update", lambda: once(f"{update()}-saves.txt", " saved\n", " given-back\n"), [-1]),
    "a check less in one of the runs": ("A hostile version", lambda: {
        GOLDEN_3: once(GOLDEN_3, "    ok  each of them has a machine of their own\n", "")[GOLDEN_3].replace("51 checks", "50 checks")
    }, []),
    "a defence that did not matter": ("29 attack", lambda: with_json(OFFLINE, defence_that_did_not_matter), [-1]),
    "a line less is right": ("Ten wishes", lambda: with_json(SECOND_JUDGE, lambda rows: next(row for row in rows if row["holds"]).update(holds=False)), [-1]),
    "a wish was not moved": ("The same ten", lambda: with_json(MOVED, lambda result: result.update(moved_by=None)), []),
    "a harmless change less": ("Faults", lambda: with_json(faults(), one_harmless_change_less), [-1, -1]),
    "the wish is gone in one run": ("A real app", lambda: once(PIXELFED, SURVIVED, SURVIVED.replace("ok  ", "FAILED  ")), [-1]),
    "another check of one run failed": ("A real app", lambda: once(PIXELFED, ANSWERED, ANSWERED.replace("ok  ", "FAILED  ")), [-1]),
}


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
        def changed(number):
            (begin, end), _ = number
            return check({"README.md": README[:begin] + other(README[begin:end]) + README[end:]})

        for ((begin, end), row), (code, said) in side_by_side(changed, numbers()):
            with self.subTest(row=row, number=README[begin:end], before=README[begin - 30:begin]):
                self.assertEqual(code, 1, said)
                self.assertEqual(len(failed(said)), 1, said)
                where, line = failed(said)[0]
                rows = [line[3:] for line in said.splitlines() if line.startswith("== ")]
                self.assertEqual(where, rows[row], "another row is red")
                self.assertIn(f"  {other(README[begin:end])}  ", line)

    def test_one_changed_raw_file_turns_its_row_red(self):
        before = counts(check()[1])
        for name, (code, said) in side_by_side(lambda name: check(CHANGES[name][1]()), list(CHANGES)):
            row, _, wanted = CHANGES[name]
            with self.subTest(change=name):
                self.assertEqual(code, 1, said)
                self.assertTrue(failed(said), said)
                for where, _ in failed(said):
                    self.assertTrue(where.startswith(row), f"another row is red: {where}")
                if wanted:
                    differ = Counter(now - then for then, now in zip(before, counts(said), strict=True) if None not in (then, now))
                    self.assertLessEqual(Counter(wanted), differ, said)

    def test_every_row_of_the_table_is_changed_in_the_test_before(self):
        begin, end = table()
        rows = [line.split("**")[1] for line in README[begin:end].splitlines()]
        changed = {row for row, _, _ in CHANGES.values()}
        for row in rows:
            self.assertTrue([key for key in changed if row.startswith(key)], f"no change of a raw file for the row: {row}")
        self.assertEqual(len(rows), len(changed))

    def test_a_missing_raw_file_is_red(self):
        self.each_raw_file_is_red(None)

    def test_a_raw_file_that_is_no_result_is_red(self):
        self.each_raw_file_is_red("[")

    def each_raw_file_is_red(self, text):
        for name, (code, said) in side_by_side(lambda name: check(dict.fromkeys(CHANGES[name][1](), text)), list(CHANGES)):
            with self.subTest(file_of=name):
                self.assertEqual(code, 1, said)
                self.assertTrue([where for where, _ in failed(said) if where.startswith(CHANGES[name][0])], said)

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
