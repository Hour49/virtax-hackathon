"""Tests what evidence/check-readme wants of a normal update run that comes after the last ones we have:
`python3 evidence/test_check_counted.py`. Decided on 28 December 2026, before there was such a run. See docs/specs/09-evidence.md,
"The numbers in the README".

The runs in here are made up. Each has the files of the newest stored run, with its one error taken out where it passes."""
import re
import tempfile
import unittest
from pathlib import Path

from test_check_beside import AFTER_THEM, red
from test_check_readme import call, check, counts, failed, LONG, NEWEST_APART, NOT_PLANTED, of_results, OUTSIDE, PLANTED, read, RESULTS_FILE, ROOT, side_by_side, tree, update

RESULTS = "evidence/golden-2/results"
TABLE_ROW = "An update from beginning to end"
NEW = f"{RESULTS}/golden-2-2099-12-30-100000"
RUNS = "evidence/golden-2/README.md"
IN_PIECES = "            put-away: LOOKS DIFFERENT OR READS A LIST IN SMALLER PIECES, and our page can't say which\n"
FOLDERS = ("-answers", "-shown")
FILES = ("-got.txt", "-history.txt", "-load.txt", "-looks.txt", "-memory.txt", "-owner.txt", "-pages.txt", "-reads.txt", "-saves.txt", "-steps.txt", "-waits.txt", ".ledger")
PASSED = ("After release 2 had named its new label, the update passed on 30 December: [all 48 checks]({}.txt) were ok, all four wishes came along, "
          "and each of 33 confirmed saves was there once.")
FAILED = "On 30 December the update [failed again]({}.txt): 47 of 48 checks were ok."
DOUBT = f", though [a version may only have read a list in smaller pieces]({RUNS})"
SAID = "It counts as a pass, and in the main README only the result at the top and the command that hides one save are about it: a version may only have read a list in smaller pieces."


def replaced(words, *pairs):
    for old, new in pairs:
        if words.count(old) != 1:
            raise AssertionError(f"{old!r} is there {words.count(old)} times: change this test")
        words = words.replace(old, new)
    return words


def a_run(passed=True, more=""):
    """The new run's own file."""
    said = read(f"{AFTER_THEM}.txt")
    if passed:
        [error] = re.findall(r"(?m)^FAILED  nobody saw a broken page.*\n", said)
        said = replaced(said, (error, "    ok  nobody saw a broken page: of those who look, and of those who save: wanted and got '0 0'\n"),
                        ("\n48 checks, 1 failed, ", "\n48 checks, 0 failed, "), ("\nended with: 1\n", "\nended with: 0\n"))
    return replaced(said, ("== what became of the four versions", f"{more}== what became of the four versions"))


def the_readme(sentence, newest=True, doubt=""):
    """The README as it has to be after the run. `newest`: it passed, so the result at the top and the command are about it. `doubt`, or a run that
    did not pass: the row says nothing of the newest run."""
    words = replaced(LONG, ("each of 31 confirmed saves was there once.\n", f"each of 31 confirmed saves was there once. {sentence}\n"))
    if newest:
        old = "golden-2-2026-12-28-150806"
        words = replaced(words, (f"[4 of 4 came along]({RESULTS}/{old}.txt), and each of 31 confirmed", f"[4 of 4 came along]({NEW}.txt), and each of 33 confirmed"),
                         ("confirmed saves was there once. One such run", f"confirmed saves was there once{doubt}. One such run"),
                         (f"run={RESULTS}/{old}\n", f"run={NEW}\n"), ("one of the 31 saves 1,493 times, 276 of them", "one of the 33 saves 1,931 times, 290 of them"))
    return words if newest and not doubt else replaced(words, (NEWEST_APART, ""))


def asks(run, readme, without=(), files=FILES, folders=FOLDERS, more=None):
    """(exit code, what it says) of a tree with this run in it. `without`: the ends of the names of what is missing."""
    changes = {RESULTS_FILE: readme} | (more or {})
    if run:
        changes[f"{NEW}.txt"] = run
    with tempfile.TemporaryDirectory() as folder:
        # Something in the folder of the results has to be another, or the whole folder is a link.
        root = tree(folder, changes | {f"{RESULTS}/of-no-run": ""})
        for end in (*files, *folders):
            if end not in without:
                (root / f"{NEW}{end}").symlink_to(ROOT / f"{AFTER_THEM}{end}")
        return of_results(call("--root", str(root)))


def why(said):
    return " ".join(line[4] for line in red(said, OUTSIDE))


class ARunThatPassed(unittest.TestCase):
    maxDiff = None

    def test_the_six_stay_and_it_has_a_sentence_of_its_own(self):
        code, said = asks(a_run(), the_readme(PASSED.format(NEW)))
        self.assertEqual((code, failed(said), red(said, OUTSIDE)), (0, [], []), said)
        self.assertEqual(counts(said), counts(check()[1]), "the table counts something else now")

    def test_seven_for_six_is_red(self):
        for old, new in (("Passed six times", "Passed seven times"), ("between the six passes", "between the seven passes")):
            with self.subTest(new):
                code, said = asks(a_run(), replaced(the_readme(PASSED.format(NEW)), (old, new)))
                self.assertEqual(code, 1, said)
                self.assertIn("  seven  6  ", said)

    def test_the_row_points_to_the_newest_run_in_these_words_only(self):
        right = the_readme(PASSED.format(NEW))
        for words in ("", " The newest run passed too.", " The newest run, counted apart, passed too.", NEWEST_APART * 2, NEWEST_APART.replace("counted apart", "the seventh"),
                      NEWEST_APART.replace("#what-doesnt-work", RUNS), f"{NEWEST_APART[:-1]}, so seven times.",
                      f"{NEWEST_APART} It passed a seventh time.", f"{NEWEST_APART} That is one more pass."):
            with self.subTest(words):
                code, said = asks(a_run(), replaced(right, (NEWEST_APART, words)))
                self.assertEqual(code, 1, said)
                self.assertTrue(failed(said)[0][0].startswith(TABLE_ROW), said)

    def test_each_number_of_its_sentence_is_counted(self):
        sentence = PASSED.format(NEW)
        for old, new in (("all 48 checks", "all 49 checks"), ("all four wishes", "all three wishes"), ("each of 33", "each of 34"), ("30 December", "29 December")):
            with self.subTest(new):
                code, said = asks(a_run(), the_readme(replaced(sentence, (old, new))))
                self.assertEqual((code, bool(red(said, OUTSIDE))), (1, True), said)

    def test_a_readme_that_says_nothing_of_it_is_red(self):
        code, said = asks(a_run(), the_readme(""))
        self.assertEqual(code, 1, said)
        self.assertIn(f"...]({NEW}.txt)", why(said))
        code, said = asks(a_run(), LONG)
        self.assertEqual(code, 1, said)
        self.assertIn("the result at the top links to", why(said))

    def test_a_link_without_the_sentence_or_the_other_way_round_is_red(self):
        for sentence in (f"See [the run]({NEW}.txt).", PASSED.format(NEW).replace(f"]({NEW}.txt)", "]"), PASSED.format(AFTER_THEM)):
            with self.subTest(sentence):
                code, said = asks(a_run(), the_readme(sentence))
                self.assertEqual(code, 1, said)
                self.assertIn(f"...]({NEW}.txt)", why(said))

    def test_a_run_to_the_release_of_the_six_is_red(self):
        """The sentence says that the new label was named."""
        [before], [now] = (re.findall(r"(?m)^commit: +([0-9a-f]{40})$", read(f"{name}.txt")) for name in (update(), AFTER_THEM))
        code, said = asks(replaced(a_run(), (now, before)), the_readme(PASSED.format(NEW)))
        self.assertEqual(code, 1, said)
        self.assertIn("nothing but its new label named", failed(said)[0][1])

    def test_each_raw_file_has_to_be_there(self):
        for end, (code, said) in side_by_side(lambda end: asks(a_run(), the_readme(PASSED.format(NEW)), without=(end,)), [*FILES, *FOLDERS]):
            with self.subTest(end):
                self.assertEqual(code, 1, said)
                self.assertIn(f"{NEW}{end}", why(said))

    def test_a_sentence_without_a_run_is_red(self):
        code, said = asks(None, the_readme(PASSED.format(NEW)), files=(), folders=())
        self.assertEqual((code, bool(red(said, OUTSIDE))), (1, True), said)

    def test_a_wish_that_stayed_behind_is_red(self):
        """The script wants all four, so such a run can't have passed."""
        [line] = [line for line in a_run().splitlines(keepends=True) if '"live" {"app":{"kind":"private"' in line and '"parent-2"' in line]
        code, said = asks(replaced(a_run(), (line, "")), the_readme(PASSED.format(NEW)))
        self.assertEqual(code, 1, said)
        self.assertIn("3 of 4 wishes came along, and the README says all", why(said))


class ARunThatDidNotPass(unittest.TestCase):
    maxDiff = None

    def its_readme(self, sentence=FAILED.format(NEW)):
        return replaced(the_readme(sentence, newest=False), ("and one after them [did not pass]", "and two after them [did not pass]"))

    def test_it_counts_with_the_failures_and_has_a_sentence_of_its_own(self):
        code, said = asks(a_run(passed=False), self.its_readme())
        self.assertEqual((code, failed(said), red(said, OUTSIDE)), (0, [], []), said)

    def test_the_row_may_not_say_that_the_newest_run_passed(self):
        code, said = asks(a_run(passed=False), replaced(self.its_readme(), (" Not counted: two runs", f"{NEWEST_APART} Not counted: two runs")))
        self.assertEqual(code, 1, said)
        self.assertIn("the row may not say", failed(said)[0][1])

    def test_a_readme_that_leaves_it_out_is_red(self):
        code, said = asks(a_run(passed=False), replaced(LONG, (NEWEST_APART, "")))
        self.assertEqual(code, 1, said)
        [(row, line)] = failed(said)
        self.assertTrue(row.startswith(TABLE_ROW), said)
        self.assertIn("one  2  stored runs without a planted mistake after the last that passed", line)
        code, said = asks(a_run(passed=False), self.its_readme(""))
        self.assertEqual(code, 1, said)
        self.assertIn(f"...]({NEW}.txt)", why(said))

    def test_a_run_without_its_own_file_or_its_end_is_red(self):
        for name, run in (("no file", None), ("no end", re.sub(r"\nended with: \d+\n\Z", "\n", a_run(passed=False)))):
            with self.subTest(name):
                code, said = asks(run, LONG)
                self.assertEqual(code, 1, said)
                self.assertIn(f"no {Path(NEW).name}.txt says how it ended", why(said))

    def test_each_raw_file_has_to_be_there_if_it_got_to_the_switch(self):
        for end, (code, said) in side_by_side(lambda end: asks(a_run(passed=False), self.its_readme(), without=(end,)), [*FILES, *FOLDERS]):
            with self.subTest(end):
                self.assertEqual(code, 1, said)
                self.assertIn(f"{NEW}{end}", why(said))

    def test_one_that_broke_off_early_has_only_its_own_file_and_the_load(self):
        head, _ = a_run(passed=False).split("== the owner begins the update")
        run = f"{head}FAILED  one of them: wanted '1', got '0'\nFAILED, see above\n\nended with: 1\n"
        checks = len(re.findall(r"(?m)^    ok  ", run))
        its = replaced(FAILED.format(NEW), ("47 of 48 checks were ok", f"it broke off after {checks} of {checks + 1} checks were ok"))
        readme = self.its_readme(its)
        code, said = asks(run, readme, files=("-load.txt",), folders=())
        self.assertEqual((code, failed(said), red(said, OUTSIDE)), (0, [], []), said)
        # Nobody may hide the check that failed before it broke off.
        code, said = asks(run, replaced(readme, (f" of {checks + 1} checks", f" of {checks} checks")), files=("-load.txt",), folders=())
        self.assertEqual((code, bool(red(said, OUTSIDE))), (1, True), said)
        code, said = asks(run, readme, files=(), folders=())
        self.assertEqual(code, 1, said)
        self.assertIn(f"{NEW}-load.txt", why(said))

    def test_with_a_planted_mistake_it_is_none_of_these(self):
        code, said = asks(replaced(a_run(passed=False), (NOT_PLANTED, f"{PLANTED}missed-deadlines")), LONG)
        self.assertEqual((code, len(failed(said)), red(said, OUTSIDE)), (1, 1, []), said)
        self.assertIn("planted mistake", failed(said)[0][1])


class ARunThatMayHaveReadInPieces(unittest.TestCase):
    """It counts as a pass. The README of the runs says so, and the top of the main one is about it, because that speaks of the last run that passed."""

    def test_the_readme_of_the_runs_says_it(self):
        there = {RUNS: f"{read(RUNS)}\n`results/{Path(NEW).name}*`: {SAID}\n"}
        code, said = asks(a_run(more=IN_PIECES), the_readme("", doubt=DOUBT), more=there)
        self.assertEqual((code, failed(said), red(said, OUTSIDE)), (0, [], []), said)

    def test_the_top_says_the_doubt_and_only_then(self):
        there = {RUNS: f"{read(RUNS)}\n`results/{Path(NEW).name}*`: {SAID}\n"}
        for name, doubt in (("nothing", ""), ("no link", DOUBT.replace(f"]({RUNS})", "").replace("[", "")), ("a link to another file", DOUBT.replace(RUNS, "docs/KNOWN.md"))):
            with self.subTest(name):
                code, said = asks(a_run(more=IN_PIECES), the_readme("", doubt=doubt), more=there)
                self.assertEqual(code, 1, said)
                self.assertIn("the result at the top does not say", why(said))
        code, said = asks(a_run(), the_readme(PASSED.format(NEW), doubt=DOUBT))
        self.assertEqual(code, 1, said)
        self.assertIn("the result at the top says", why(said))

    def test_the_top_and_the_command_can_not_stay_at_the_run_before(self):
        there = {RUNS: f"{read(RUNS)}\n`results/{Path(NEW).name}*`: {SAID}\n"}
        code, said = asks(a_run(more=IN_PIECES), the_readme("", newest=False), more=there)
        self.assertEqual(code, 1, said)
        for words in ("the result at the top links to", "the command that hides one save is not about the newest run that passed"):
            self.assertIn(words, why(said))

    def test_it_is_red_if_nobody_says_it_or_the_main_readme_does(self):
        there = {RUNS: f"{read(RUNS)}\n`results/{Path(NEW).name}*`: {SAID}\n"}
        for name, sentence, more, words in (("nobody", "", None, "README.md does not say of"), ("the main README", PASSED.format(NEW), there, "has no sentence in the README")):
            with self.subTest(name):
                code, said = asks(a_run(more=IN_PIECES), the_readme(sentence, doubt=DOUBT), more=more)
                self.assertEqual(code, 1, said)
                self.assertIn(words, why(said))


if __name__ == "__main__":
    unittest.main()
