"""Self-checks of count.py: python -m unittest test_count"""
import json
import tempfile
import unittest
from pathlib import Path

import count

ANSWERS = """# Wish 1

## First version
1. yes: I looked.
2. yes, but read this: it is long.
3. can't tell: the app has no such case.

Wrong-answer cases:
- One: right (line 1).

## Second version
(One more page.)

1. no: it is gone.
2. yes: I looked.
3. yes: I looked.

## Correction, added at the end
1. yes: this is no answer any more.
"""


class Judges(unittest.TestCase):
    def test_a_line_is_right_only_if_every_judge_who_looked_says_yes(self):
        self.assertEqual(count.right(["yes", "yes", "no", "yes"], ["yes", "no", "no", "can't tell"]), [True, False, False, False])
        self.assertEqual(count.right(["yes", "can't tell", "no"], None), [True, False, False])

    def test_answers_are_read_for_each_version_and_nothing_after_them(self):
        self.assertEqual(count.answers(ANSWERS), {"release-1": ["yes", "yes", "can't tell"], "release-2": ["no", "yes", "yes"]})

    def test_an_answer_that_is_none_of_the_three_or_a_missing_line_stops_the_count(self):
        for wrong in ("1. yes: a\n2. partly: b", "1. yes: a\n2. gone: b", "1. yes: a\n3. yes: b", "nothing"):
            with self.subTest(wrong), self.assertRaises(ValueError):
                count.answers("## First version\n" + wrong)

    def test_a_judge_json_that_says_something_else_stops_the_count(self):
        with tempfile.TemporaryDirectory() as folder:
            run = Path(folder)
            for place in ("judges/first", "judges/second", "wish-01"):
                (run / place).mkdir(parents=True)
            (run / "judges/first/wish-01-answers.md").write_text(ANSWERS, encoding="utf-8")
            (run / "judges/second/wish-01-answers.md").write_text(ANSWERS.replace("2. yes, but", "2. no, and"), encoding="utf-8")
            stored = {"release-1": [True, False, False], "release-2": [False, True, True]}
            (run / "wish-01/judge.json").write_text(json.dumps(stored), encoding="utf-8")
            self.assertEqual(count.judged(run)[1]["release-1"], (["yes", "yes", "can't tell"], ["yes", "no", "can't tell"], [True, False, False]))
            (run / "wish-01/judge.json").write_text(json.dumps(stored | {"release-1": [True, True, False]}), encoding="utf-8")
            with self.assertRaises(ValueError):
                count.judged(run)

    def test_a_wish_that_nobody_judged_stops_the_count(self):
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, "judges/first").mkdir(parents=True)
            Path(folder, "wish-01").mkdir()
            with self.assertRaises(FileNotFoundError):
                count.judged(Path(folder))


if __name__ == "__main__":
    unittest.main()
