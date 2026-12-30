"""Tests what evidence/check-readme reads in README.md, the short text before docs/RESULTS.md: `python3 evidence/test_check_short.py`. See
docs/specs/09-evidence.md, "The numbers in the README".

Nothing here names a number of the README. The tests change one thing in one of the two texts, or in the raw files."""
import re
import unittest

from test_check_beside import red
from test_check_readme import (
    LINE, LONG, NOT_PLANTED, NUMBER, OUTSIDE, PLANTED, RESULTS_FILE, SHORT, a_sentence, check_both, did_not_pass, other, read, side_by_side,
)

SHORT_FILE = "README.md"
THE_REST = f"{SHORT_FILE}: outside of the table"


def short_table():
    """Where its rows begin and end."""
    begin = SHORT.index("\n|---", SHORT.index("\n## What ran\n"))
    begin = SHORT.index("\n", begin + 1) + 1
    return begin, SHORT.index("\n\n", begin) + 1


def its_numbers():
    """Each number of its table, as the reader sees it: not in the address of a link."""
    begin, end = short_table()
    return [match.span(1) for match in NUMBER.finditer(SHORT, begin, end) if match[1]]


def with_other(text, place):
    begin, end = place
    return text[:begin] + other(text[begin:end]) + text[end:]


def parts(said):
    """The titles of the parts that have a FAILED line."""
    title, found = "", []
    for line in said.splitlines():
        if line.startswith("== "):
            title = line[3:]
        elif line.startswith("FAILED") and title not in found:
            found.append(title)
    return found


def replaced(old, new, text=SHORT):
    if text.count(old) != 1:
        raise AssertionError(f"{old!r} is there {text.count(old)} times: change this test")
    return text.replace(old, new)


class BothTexts(unittest.TestCase):
    maxDiff = None

    def test_a_number_that_stands_in_one_of_them_only_and_that_nobody_counts_is_red_there(self):
        for file, text, where in ((SHORT_FILE, SHORT, THE_REST), (RESULTS_FILE, LONG, OUTSIDE)):
            for words in ("It took 77 tries.", "77 of 78 checks passed."):
                with self.subTest(file=file, words=words):
                    code, said = check_both({file: f"{text}\n{words}\n"})
                    self.assertEqual((code, parts(said)), (1, [where]), said)
                    self.assertEqual([line[2] for line in red(said, where)], re.findall(r"\d+", words), said)

    def test_a_result_that_moves_to_the_other_text_is_still_counted_there(self):
        """One sentence that docs/RESULTS.md has, in the README alone, and in both."""
        sentence = "A container needs less (14 MiB)"
        self.assertIn(sentence, LONG)
        with_it, without = f"{SHORT}\n{sentence}.\n", LONG.replace(sentence, "A container needs less")
        for name, long, where in (("in the README alone", without, [THE_REST]), ("in both", LONG, [THE_REST])):
            with self.subTest(name):
                code, said = check_both({SHORT_FILE: with_it, RESULTS_FILE: long})
                self.assertEqual((code, parts(said)), (0, []), said)
                code, said = check_both({SHORT_FILE: with_it.replace("14 MiB", "15 MiB"), RESULTS_FILE: long})
                self.assertEqual((code, parts(said)), (1, where), said)
                self.assertIn("one more container", " ".join(line[4] for line in red(said, THE_REST)), said)
        code, said = check_both({RESULTS_FILE: without})
        self.assertEqual((code, parts(said)), (1, [OUTSIDE]), said)

    def test_one_text_that_is_missing_is_red(self):
        for file in (SHORT_FILE, RESULTS_FILE):
            with self.subTest(file):
                code, said = check_both({file: None})
                self.assertEqual(code, 1, said)
                self.assertIn(file, said)

    def test_the_command_that_hides_a_save_is_about_the_newest_run_in_both(self):
        code, said = check_both({SHORT_FILE: f"{SHORT}\n```bash\nrun=evidence/golden-2/results/golden-2-2026-12-24-232151\n```\n"})
        self.assertEqual(code, 1, said)
        self.assertIn("the command that hides one save is not about the newest run", said)

    def test_the_result_at_the_top_is_about_the_newest_run_in_both(self):
        code, said = check_both({SHORT_FILE: f"{SHORT}\n[Some came along](evidence/golden-2/results/golden-2-2026-12-24-232151.txt).\n"})
        self.assertEqual(code, 1, said)
        self.assertIn("the result at the top links to evidence/golden-2/results/golden-2-2026-12-24-232151.txt", said)

    def test_the_first_day_is_right_each_time_that_it_is_said(self):
        code, said = check_both({SHORT_FILE: replaced("The first commit is from 23 December 2026", "The first commit is from 22 December 2026")})
        self.assertEqual((code, parts(said)), (1, ["Written by AI agents"]), said)

    def test_the_sentence_about_the_lines_of_rust_stands_in_one_of_them(self):
        code, said = check_both({SHORT_FILE: f"{SHORT}\n{a_sentence(lines='191,000', tests='126,000')}.\n"})
        self.assertEqual((code, parts(said)), (1, ["Written by AI agents"]), said)
        self.assertIn("2 times, and once was wanted", said)


class TheShortTable(unittest.TestCase):
    maxDiff = None

    def test_each_of_its_numbers_turns_its_own_row_red(self):
        places = its_numbers()
        self.assertGreater(len(places), 12, "this test no longer finds the numbers of the table")
        _, said = check_both()
        titles = [line[3:] for line in said.splitlines() if line.startswith(f"== {SHORT_FILE}: ")]
        counted = [line[2] for title in titles if title != THE_REST for line in lines_of(said, title)]
        self.assertEqual(counted, [SHORT[begin:end] for begin, end in places])
        begin, _ = short_table()
        for place, (code, said) in side_by_side(lambda one: check_both({SHORT_FILE: with_other(SHORT, one)}), places):
            row = SHORT.count("\n", begin, place[0])
            with self.subTest(row=titles[row], number=SHORT[slice(*place)]):
                # The number may stand in the first cell, which is the title.
                now = [line[3:] for line in said.splitlines() if line.startswith(f"== {SHORT_FILE}: ")]
                self.assertEqual((code, parts(said)), (1, [now[row]]), said)

    def test_a_row_that_is_new_or_gone_is_red(self):
        begin, end = short_table()
        rows = SHORT[begin:end].splitlines(keepends=True)
        code, said = check_both({SHORT_FILE: SHORT[:end] + "| **A new thing** | Containers | It works, seven of seven times |\n" + SHORT[end:]})
        self.assertEqual((code, parts(said)), (1, [f"{SHORT_FILE}: A new thing"]), said)
        for gone, (code, said) in side_by_side(lambda row: check_both({SHORT_FILE: SHORT.replace(row, "")}), rows):
            with self.subTest(gone=gone[:40]):
                self.assertEqual(code, 1, said)
                self.assertIn("the table has no such row any more", said)

    def test_without_the_table_it_is_red(self):
        code, said = check_both({SHORT_FILE: replaced("\n## What ran\n", "\n## Something else\n")})
        self.assertEqual(code, 1, said)
        self.assertIn(f'{SHORT_FILE} has no table below "## What ran"', said)

    def test_its_numbers_come_from_the_raw_files(self):
        """One more stored run, and what docs/RESULTS.md says of it doesn't matter here."""
        a_way = read("evidence/golden-1/results/golden-1-2026-12-28-175758.txt").replace("\nended with: 0\n", "\nended with: 1\n")
        a_kill = "evidence/kill-switch/results/kill-switch-2026-12-25-043751"
        for files, row in (({"evidence/golden-1/results/golden-1-2099-01-01-000000.txt": a_way}, "A wish,"),
                           ({f"{a_kill[:-17]}2026-12-25-060000{end}": read(f"{a_kill}{end}") for end in (".txt", "-saves.txt")}, "Our own server, killed")):
            with self.subTest(row):
                code, said = check_both(files)
                self.assertEqual(code, 1, said)
                self.assertTrue(any(title.startswith(f"{SHORT_FILE}: {row}") for title in parts(said)), said)

    def test_after_a_red_run_it_may_not_say_that_the_hostile_version_gets_nothing(self):
        name = max(re.findall(r"results/(golden-3-[\d-]+\.txt)", read("evidence/golden-3/README.md")))
        run = read(f"evidence/golden-3/results/{name}")
        line = re.search(r"(?m)^    ok  (PassOfAnother, all defences on: gets nothing)\n", run)
        leaked = run.replace(line[0], f"FAILED  {line[1]}\n            got 200, with a row of another person\n").replace("\n51 checks, 0 failed\n", "\n51 checks, 1 failed\n").replace("\nended with: 0\n", "\nended with: 1\n")
        new = "golden-3-2099-01-01-000000.txt"
        code, said = check_both({f"evidence/golden-3/results/{new}": leaked, "evidence/golden-3/README.md": f"{read('evidence/golden-3/README.md')}\n[file](results/{new})\n"})
        self.assertEqual(code, 1, said)
        self.assertIn(f"{SHORT_FILE}: A hostile version asks for another person's data in six ways", parts(said))

    def test_it_says_that_other_runs_did_not_pass(self):
        code, said = check_both({SHORT_FILE: replaced(" Other runs did not pass, see below", "")})
        self.assertEqual((code, len(parts(said))), (1, 1), said)
        self.assertIn('the row does not say "Other runs did not pass, see below"', said)

    def test_it_says_once_how_often_the_update_passed(self):
        for words in (" The newest run passed too.", " It passed once more.", " The newest run is another one."):
            with self.subTest(words):
                code, said = check_both({SHORT_FILE: replaced("Other runs did not pass, see below", f"Other runs did not pass, see below.{words}")})
                self.assertEqual((code, len(parts(said))), (1, 1), said)
                self.assertIn("the row says once how often it passed", said)


class BesideTheShortTable(unittest.TestCase):
    maxDiff = None

    def test_each_number_that_it_counts_turns_it_red(self):
        _, said = check_both()
        counted = sorted(line[2].lower() for line in lines_of(said, THE_REST))
        self.assertGreater(len(counted), 12, said)
        begin, end = short_table()
        hidden = SHORT[:begin] + re.sub(r"[^\n]", " ", SHORT[begin:end]) + SHORT[end:]
        for hide in (r"(?s)```.*?```|<!--.*?-->", r"`[^`\n]*`|\]\([^)]*\)|(?m:^\d+\. )|\b\d+ December(?: \d{4})?"):
            hidden = re.sub(hide, lambda found: " " * len(found[0]), hidden)
        places = [found.span() for found in re.finditer(rf"\b(?:{'|'.join(sorted(set(counted), key=len, reverse=True))})\b", hidden, re.I)]
        turned = []
        for place, (_, said) in side_by_side(lambda one: check_both({SHORT_FILE: with_other(SHORT, one)}), places):
            found = [line for line in red(said, THE_REST)]
            if len(found) == 1 and found[0][2] == other(SHORT[slice(*place)]):
                turned.append(SHORT[slice(*place)].lower())
        self.assertEqual(sorted(turned), counted)

    def test_a_sentence_that_is_gone_is_red(self):
        for old, new in (("three of the four wishes came along", "most of the wishes came along"), ("Two attacks still work: two", "Attacks still work: two"),
                         ("one page was an error page", "there was an error page"), ("were stopped by mistake when we tested", "were stopped when we tested"),
                         ("That ran once, with the machines", "That ran, with the machines"), ("3 were stopped or not tried", "Some were stopped or not tried")):
            with self.subTest(new):
                code, said = check_both({SHORT_FILE: replaced(old, new)})
                self.assertEqual((code, parts(said)), (1, [THE_REST]), said)

    def test_the_line_about_the_update_points_to_the_newest_run_in_these_words_only(self):
        words = "The newest run, counted apart, [passed too](docs/RESULTS.md#what-doesnt-work)."
        for others in ("", "The newest run passed too.", f"{words} It passed a seventh time.", words.replace("docs/RESULTS.md", "")):
            with self.subTest(others):
                code, said = check_both({SHORT_FILE: replaced(words, others)})
                self.assertEqual((code, parts(said)), (1, [THE_REST]), said)

    def test_one_more_run_that_did_not_pass_turns_its_count_red(self):
        normal = did_not_pass(newest=True)
        code, said = check_both({"evidence/golden-2/results/golden-2-2099-01-01-000000.txt": read(normal)})
        self.assertEqual(code, 1, said)
        self.assertIn(THE_REST, parts(said))
        code, said = check_both({"evidence/golden-2/results/golden-2-2099-01-01-000000.txt": replaced(NOT_PLANTED, f"{PLANTED}missed-deadlines", read(normal))})
        self.assertNotIn(THE_REST, parts(said), "a planted run is none of them")


def lines_of(said, part):
    _, _, below = said.partition(f"== {part}\n")
    return [LINE.fullmatch(line) for line in re.split(r"(?m)^== |^\d+ numbers, ", below)[0].splitlines()]


if __name__ == "__main__":
    unittest.main()
