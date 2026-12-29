"""Tests the counting of show.py on made-up results: python3 evidence/faults/test_show.py"""
import subprocess
import sys
import unittest

import show


def line(name, check=(True, True), steps=(), overall="same"):
    """`steps`: (step, says, place)."""
    compared = {"steps": 9, "overall": {"says": overall}, "not_the_same": [
        {"step": step, "verdict": {"says": says, "why": "x", "place": place}} for step, says, place in steps]}
    run = lambda passes: {"passes": passes, "failed": None if passes else {"step": 1}}
    return {"id": name, "wish": 1, "checks_of_the_app": [run(True)], "check_of_the_wish": [run(one) for one in check],
            "comparison": compared, "comparison_with_the_owners_journeys": compared}


def seen(right, fault):
    (row,) = show.rows({"lines": [right, fault]})
    return row["seen"]


ASKS = [("check 1 pupil-1", "asks", "node 1")]


class Counting(unittest.TestCase):
    def test_what_is_said_without_the_fault_too_is_not_seeing_it(self):
        self.assertEqual(seen(line("W01", steps=ASKS, overall="asks"), line("F01", steps=ASKS, overall="asks")), [False] * 4)
        elsewhere = [("check 1 pupil-1", "asks", "node 7")]
        self.assertEqual(seen(line("W01", steps=ASKS, overall="asks"), line("F01", steps=elsewhere, overall="asks")), [False] * 4)

    def test_another_verdict_or_another_step_is_seeing_it(self):
        for steps in ([], [("check 1 pupil-1", "failed", "node 1")], [*ASKS, ("check 2 pupil-1", "asks", "node 1")]):
            self.assertEqual(seen(line("W01", steps=ASKS, overall="asks"), line("F01", steps=steps, overall="asks")), [False, False, True, True])
        self.assertEqual(seen(line("W01"), line("F01", check=(False, False))), [False, True, False, False])

    def test_a_check_that_says_two_things_counts_for_nothing(self):
        with self.assertRaises(SystemExit):
            seen(line("W01"), line("F01", check=(True, False)))

    def test_a_version_is_stopped_by_any_test_and_by_no_question(self):
        for fault, wanted in ((line("F01", check=(False, False)), True), (line("F01", overall="failed"), True), (line("F01", steps=ASKS, overall="asks"), False), (line("F01"), False)):
            (row,) = show.rows({"lines": [line("W01"), fault]})
            self.assertEqual(show.is_stopped(row), wanted, row)

    def test_harmless_changes_are_counted_by_what_is_said(self):
        said = show.table({"lines": [line("W01"), line("H01"), line("H02", steps=ASKS, overall="asks"), line("H03", overall="failed"), line("F01")]})
        self.assertIn("with journeys: sees 0 of 1 faults. Stops 1 of 3 harmless changes, asks about 1.", said)
        self.assertIn("No detector sees: F01.", said)

    def test_without_a_file_it_says_what_it_needs(self):
        ran = subprocess.run([sys.executable, show.__file__], capture_output=True, text=True)
        self.assertEqual(ran.returncode, 1)
        self.assertIn("evidence/faults/show.py FILE", ran.stderr)
        self.assertNotIn("Traceback", ran.stderr)


if __name__ == "__main__":
    unittest.main()
