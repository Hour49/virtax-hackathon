"""The rules of EXPECTED.md, as all.py decides them: which wish runs next, what a result is, and when no run may start any more. Nothing is asked and no VM is used."""
import contextlib
import io
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import all as ten

SCHOOL_WAITS = "We tried three times and it didn't work."
OWNER = "We didn't build this wish We can't finish this wish. The owner of the app has to look at it."


BEGAN = "== build, the images, the doorman, and the first start of control (after 1 s)\n"
CLEAN = {True: "all checks passed, everything removed\n", False: "FAILED, see above\n"}


def made(folder, wish, outcome="kept", told="", cost=490_000, code=0, red=(), number=None, said=BEGAN, end=None, ours="", control=""):
    """A stored run. `outcome` None: it broke before the wish had an end. `cost` None: it has no ledger. `end`: what the cleanup said."""
    number = number if number is not None else len(list(folder.glob("*.txt")))
    name = f"wish-{wish:02}-2026-12-31-{number:06}"
    raw = folder / name
    raw.mkdir()
    ended = "" if code is None else f"\nended with: {code}\n"
    commit = f"commit:   {'c' * 40}\n"
    waited = "  70000 ms  teacher-1: Your wish is ready to try\n"
    end = CLEAN[code == 0] if end is None else end
    (folder / f"{name}.txt").write_text(commit + said + waited + "".join(f"FAILED  {one}\n" for one in red) + end + ended, encoding="utf-8")
    if ours:
        (raw / "ours.txt").write_text(ours, encoding="utf-8")
    if control:
        (raw / "control.said").write_text(control, encoding="utf-8")
    if cost is not None:
        lines = [{"spent_before_micro_dollars": 0}, {"call": 1, "reserved": 1_468_856, "prompt": "wish-check"}, {"call": 1, "cost": cost}]
        (raw / "spent.jsonl").write_text("".join(json.dumps(line) + "\n" for line in lines), encoding="utf-8")
    if outcome not in (None, "not built"):
        (raw / "files/pages").mkdir(parents=True)
        (raw / "files/pages/home.php").write_text("<?php")
    if outcome:
        saw = {"wish": wish, "outcome": outcome, "told": told, "files": {"pages/home.php": "a"} if outcome != "not built" else {}, "a_program_saw_it_on": None}
        (raw / "outcome.json").write_text(json.dumps(saw), encoding="utf-8")


class Rules(unittest.TestCase):
    def setUp(self):
        there = tempfile.TemporaryDirectory()
        self.addCleanup(there.cleanup)
        self.folder = Path(there.name)

    def next(self):
        return ten.what_next(ten.runs_in(self.folder))

    def goes(self, *ends):
        """Each start makes a run with the next of these ends. The wishes that were started, and what was said."""
        started, ends = [], iter(ends)

        def start(wish):
            started.append(wish)
            made(self.folder, wish, **next(ends, {}))

        with contextlib.redirect_stdout(io.StringIO()) as said:
            try:
                ten.goes_through(self.folder, start, self.folder / "nobody-holds-it", check=lambda runs: None)
            except SystemExit as stopped:
                print(stopped)
        return started, said.getvalue()

    def test_all_ten_once_in_their_order(self):
        started, said = self.goes()
        self.assertEqual(started, list(range(1, 11)))
        self.assertIn("every wish has a result", said)

    def test_a_wish_that_was_not_built_is_a_result_and_not_asked_again(self):
        started, _ = self.goes({"outcome": "not built", "told": SCHOOL_WAITS})
        self.assertEqual(started, list(range(1, 11)))

    def test_a_red_check_after_the_result_changes_nothing(self):
        started, _ = self.goes({"code": 1, "red": ["a check"]})
        self.assertEqual(started, list(range(1, 11)))

    def test_a_run_that_broke_gets_one_more_after_all_others(self):
        started, _ = self.goes({}, {"outcome": None, "code": 1})
        self.assertEqual(started, [*range(1, 11), 2])

    def test_there_is_no_third_run(self):
        ends = [{}, {"outcome": None, "code": 1}, *[{}] * 8, {"outcome": None, "code": 1}]
        started, said = self.goes(*ends)
        self.assertEqual(started, [*range(1, 11), 2])
        self.assertIn("has had its two runs", said)

    def test_a_reason_that_is_not_about_the_wish_is_no_result(self):
        started, _ = self.goes({"outcome": "not built", "told": OWNER})
        self.assertEqual(started, [*range(1, 11), 1])

    def test_these_reasons_are_the_ones_of_the_product(self):
        said = re.sub(r"\\\n\s*", "", (ten.ROOT / "crates/wishes/src/build/mod.rs").read_text(encoding="utf-8"))
        for text in ten.NOT_ABOUT_THE_WISH:
            self.assertIn(text, said)

    def test_two_broken_runs_in_a_row_stop_everything(self):
        started, said = self.goes({"outcome": None, "code": 1}, {"outcome": None, "code": 1})
        self.assertEqual(started, [1, 2])
        self.assertIn("somebody has to look first", said)

    def test_a_wish_that_was_ready_has_a_result_also_if_the_run_broke_after_that(self):
        started, _ = self.goes({"outcome": "ready", "code": 1, "red": ["the people in Chromium saw what they had to"]})
        self.assertEqual(started, list(range(1, 11)))

    def test_only_a_fault_that_was_shown_to_be_ours_gives_it_another_run_and_both_stand_in_the_table(self):
        started, _ = self.goes({"outcome": "ready", "code": 1, "ours": "The VM had no disk space left: doorman.log, line 3."})
        self.assertEqual(started, [*range(1, 11), 1])
        said = ten.table(ten.runs_in(self.folder))
        self.assertIn("**No result**, by our own fault: The VM had no disk space left", said)
        self.assertEqual(said.count("Show me who has missed two deadlines in a row."), 2)

    def test_a_wish_that_was_kept_or_not_built_is_never_asked_again(self):
        for outcome in ("kept", "not built"):
            with self.subTest(outcome), tempfile.TemporaryDirectory() as there:
                made(Path(there), 1, outcome=outcome, ours="It was our fault.")
                with self.assertRaisesRegex(ValueError, "Only one that was ready"):
                    ten.runs_in(Path(there))

    def test_the_first_start_makes_its_folder(self):
        folder = self.folder / "not/there"
        with contextlib.redirect_stdout(io.StringIO()):
            ten.goes_through(folder, lambda wish: made(folder, wish), self.folder / "nobody-holds-it", check=lambda runs: None)
        self.assertEqual(len(ten.runs_in(folder)), 10)

    def test_the_table_says_when_the_files_are_not_from_a_machine(self):
        made(self.folder, 1)
        [output] = self.folder.glob("*.txt")
        self.assertNotIn("not stored from", ten.table(ten.runs_in(self.folder)))
        (output.with_suffix("") / "files/pages/home.php").unlink()
        self.assertIn("pages/home.php (not stored from a machine)", ten.table(ten.runs_in(self.folder)))

    def test_a_run_that_asked_nothing_is_no_try_and_stops_everything(self):
        started, said = self.goes({"outcome": None, "code": 1, "cost": None, "said": "", "end": ""})
        self.assertEqual(started, [1])
        self.assertIn("before the AI was asked anything", said)
        self.assertEqual(self.next(), (1, None))

    def test_no_run_starts_that_could_pass_the_sum(self):
        started, said = self.goes(*[{"cost": 1_000_001}] * 10)
        self.assertEqual(started, [1, 2, 3, 4, 5])
        self.assertIn("could pass $8.00. These wishes have no result: 6, 7, 8, 9, 10", said)

    def test_a_run_starts_with_exactly_enough_left(self):
        for wish in range(1, 6):
            made(self.folder, wish, cost=1_000_000)
        self.assertEqual(self.next(), (6, None))

    def test_broken_runs_count_for_the_sum(self):
        for wish in range(1, 6):
            made(self.folder, wish, outcome=None, cost=1_000_001, code=1)
        self.assertIsNone(self.next()[0])

    def test_a_question_without_an_answer_counts_with_all_that_was_set_aside(self):
        asked = ['{"spent_before_micro_dollars":0}', '{"call":1,"reserved":1468856}', '{"call":1,"cost":11392}', '{"call":2,"reserved":1981968}']
        self.assertEqual(ten.spent(asked), 11392 + 1981968)
        self.assertEqual(ten.spent([*asked, '{"call":2,"cost":0}']), 11392)

    def test_a_run_whose_cleanup_did_not_end_counts_with_its_whole_cap_and_is_a_try(self):
        unknown = {
            "killed with force, and the outer script wrote its end": {"cost": None, "code": 137, "end": ""},
            "a raw file could not be stored": {"cost": None, "code": 1, "end": "not all raw files could be stored\nFAILED, see above\n"},
            "the same with a part of the ledger": {"cost": 10, "code": 1, "end": "not all raw files could be stored\nFAILED, see above\n"},
            "started by hand, and the computer went down: an empty file": {"cost": None, "code": None, "end": "", "said": ""},
            "cut off after the ledger was copied": {"cost": 10, "code": None, "end": ""},
        }
        for number, (why, how) in enumerate(unknown.items()):
            made(self.folder, number + 1, outcome=None, **how)
            with self.subTest(why):
                run = ten.runs_in(self.folder)[-1]
                self.assertEqual((run.spent, run.is_a_try), (ten.ONE_RUN, True))
        self.assertIsNone(self.next()[0])

    def test_a_start_whose_end_nobody_saw_counts_with_its_whole_cap_whatever_is_left_of_it(self):
        """The computer or all.py itself dies in the middle of a run. `os._exit` lets nothing be written any more, as a power cut does."""
        left = {
            "nothing at all": "",
            "an empty file": "made(folder, wish, outcome=None, cost=None, code=None, said='', end='')",
            "a file that looks finished, with a small ledger": "made(folder, wish, outcome=None, cost=10, code=1)",
        }
        for why, leaves in left.items():
            with self.subTest(why), tempfile.TemporaryDirectory() as there:
                program = f"""
import os, sys
from pathlib import Path
sys.path.insert(0, {str(Path(ten.__file__).parent)!r})
import all as ten
from test_all import made
folder = Path({there!r})
def start(wish):
    {leaves or "pass"}
    os._exit(9)
ten.goes_through(folder, start, folder / "nobody-holds-it", check=lambda runs: None, clock=lambda: "2026-12-30-000000")
"""
                died = subprocess.run([sys.executable, "-B", "-c", program], capture_output=True, text=True, check=False)
                self.assertEqual(died.returncode, 9, died.stderr)
                [run] = ten.runs_in(Path(there))
                self.assertEqual((run.wish, run.spent, run.is_a_try, run.has_a_result), (1, ten.ONE_RUN, True, False))
                # It goes on with the next wish, and this one may still have its second run at the end.
                self.assertEqual(ten.what_next([run]), (2, None))
                self.assertIn("**broke**. **No result**", ten.table([run]))
                # Two of them, and no third run could be paid.
                self.assertIsNone(ten.what_next([run, run])[0])

    def test_an_earlier_run_is_not_taken_for_the_one_that_died(self):
        made(self.folder, 1, outcome=None, code=1, cost=10, number=1)
        ten.writes_down(self.folder, {"begun": "2026-12-31-000002", "wish": 1})
        self.assertEqual([run.spent for run in ten.runs_in(self.folder)], [10, ten.ONE_RUN])

    def test_a_start_is_on_the_disk_before_the_run_begins_and_its_end_after_it(self):
        def start(wish):
            [line] = (self.folder / ten.STARTS).read_text(encoding="utf-8").splitlines()[-1:]
            self.assertEqual(json.loads(line)["wish"], wish)
            made(self.folder, wish)

        with contextlib.redirect_stdout(io.StringIO()):
            ten.goes_through(self.folder, start, self.folder / "nobody-holds-it", check=lambda runs: None)
        lines = [json.loads(line) for line in (self.folder / ten.STARTS).read_text(encoding="utf-8").splitlines()]
        self.assertEqual(["begun" in line for line in lines], [True, False] * 10)
        self.assertEqual(sum(run.spent for run in ten.runs_in(self.folder)), 4_900_000)

    def test_a_clean_run_counts_with_its_ledger_and_without_one_with_nothing(self):
        made(self.folder, 1, code=1, outcome=None, cost=10)
        made(self.folder, 2, code=1, outcome=None, cost=None)
        self.assertEqual([run.spent for run in ten.runs_in(self.folder)], [10, 0])

    def test_these_lines_are_the_ones_of_the_script(self):
        script = (ten.ROOT / "evidence/golden-1/live.sh").read_text(encoding="utf-8")
        for line in (BEGAN[3:].split(" (after")[0], *(line.strip() for line in CLEAN.values()), ten.NOT_ALL_STORED):
            self.assertIn(f'"{line}', script)
        # Nothing before that line starts what can ask the AI.
        self.assertLess(script.index(BEGAN[3:30]), script.index('start_program "$program"'))

    def test_it_starts_nothing_with_changes_that_are_not_committed_or_with_another_product(self):
        made(self.folder, 1)
        runs = ten.runs_in(self.folder)

        def git(status="", other=0):
            def runs_it(*words):
                if words[0] == "diff":
                    self.assertEqual(words[2], "c" * 40)
                    self.assertIn("crates", words)
                return subprocess.CompletedProcess(words, other if words[0] == "diff" else 0, status if words[0] == "status" else "", "")
            return runs_it

        self.assertIsNone(ten.why_not_now(runs, git()))
        self.assertIn("not committed:  M live.sh", ten.why_not_now(runs, git(" M live.sh\n")))
        self.assertIn("not the one of the first run (cccccccc)", ten.why_not_now(runs, git(other=1)))
        self.assertIsNone(ten.why_not_now([], git(other=1)))
        with contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SystemExit) as stopped:
            ten.goes_through(self.folder, self.fail, self.folder / "nobody-holds-it", check=lambda runs: "a reason")
        self.assertIn("a reason", str(stopped.exception))

    def test_the_cap_of_a_run_is_the_one_of_the_script(self):
        self.assertIn(f"\nCAP={ten.ONE_RUN} ", (ten.ROOT / "evidence/golden-1/live.sh").read_text(encoding="utf-8"))

    def test_it_waits_while_somebody_else_has_the_computer(self):
        hold = self.folder / "hold"
        hold.touch()
        waited, started = [], []

        def wait(seconds):
            waited.append(seconds)
            self.assertEqual(started, [])
            if len(waited) == 3:
                hold.unlink()

        def start(wish):
            started.append(wish)
            made(self.folder, wish)

        with contextlib.redirect_stdout(io.StringIO()):
            ten.goes_through(self.folder, start, hold, wait, lambda runs: None)
        self.assertEqual((len(waited), len(started)), (3, 10))

    def test_a_start_that_leaves_no_run_stops_everything(self):
        with contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SystemExit) as stopped:
            ten.goes_through(self.folder, lambda wish: None, self.folder / "nobody-holds-it", check=lambda runs: None)
        self.assertIn("wanted one new run of wish 1", str(stopped.exception))
        # We saw that it ended, and it made no file, so it asked nothing.
        self.assertEqual(ten.runs_in(self.folder), [])

    def test_an_outcome_of_another_wish_is_refused(self):
        made(self.folder, 1)
        [output] = self.folder.glob("*.txt")
        (output.with_suffix("") / "outcome.json").write_text('{"wish": 2, "outcome": "kept", "told": ""}')
        with self.assertRaises(ValueError):
            ten.runs_in(self.folder)

    def test_the_table_has_every_run_and_hides_no_red_one(self):
        made(self.folder, 1, code=1, red=["everybody else has the normal app"])
        made(self.folder, 4)
        made(self.folder, 5, outcome=None, code=1, control="kind=\"AI: the spend cap is reached\"")
        made(self.folder, 6, outcome="not built", told="We only build what we can test")
        said = ten.table(ten.runs_in(self.folder))
        self.assertIn("**red:** everybody else has the normal app", said)
        self.assertIn("**broke**, at our own cap of $3.00 for a run. **No result**", said)
        self.assertIn("| cccccccc | 1 |", said)
        self.assertIn("not built: We only build what we can test", said)
        self.assertIn("**2 of 10 wishes came out,** 1 of 7 among wishes 4 to 10. Kept: 2. Without a result: 2, 3, 5, 7, 8, 9, 10. "
                      "4 runs, 1 of them without a result, 2 red. Together $1.96", said)


if __name__ == "__main__":
    unittest.main()
