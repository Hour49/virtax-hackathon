"""The judges get exactly the files that ran on virtax, and their answers are counted whole. No container and no AI."""
import hashlib
import json
import tempfile
import unittest
from pathlib import Path

import compare
import stored


class Judge(unittest.TestCase):
    def setUp(self):
        there = tempfile.TemporaryDirectory()
        self.addCleanup(there.cleanup)
        self.addCleanup(setattr, stored.ten, "RESULTS", stored.ten.RESULTS)
        stored.ten.RESULTS = self.folder = Path(there.name)

    def ran(self, wish, outcome="kept", told="", content=b"<?php // \xc3\xa9", wanted=None, number=1):
        name = f"wish-{wish:02}-2026-12-30-{number:06}"
        raw = self.folder / name
        (raw / "files/pages").mkdir(parents=True)
        (self.folder / f"{name}.txt").write_text("ended with: 0\n", encoding="utf-8")
        (raw / "files/pages/home.php").write_bytes(content)
        files = {"pages/home.php": wanted or hashlib.sha256(content).hexdigest()} if outcome != "not built" else {}
        (raw / "outcome.json").write_text(json.dumps({"wish": wish, "outcome": outcome, "told": told, "files": files}), encoding="utf-8")

    def test_the_files_of_the_run(self):
        self.ran(4)
        self.assertEqual(stored.files(4), {"pages/home.php": "<?php // é"})

    def test_a_file_that_is_not_the_one_of_the_run_is_refused(self):
        self.ran(4, wanted=hashlib.sha256(b"another").hexdigest())
        with self.assertRaisesRegex(ValueError, "is not the file that ran on virtax"):
            stored.files(4)

    def test_a_wish_that_was_not_built_or_has_no_run_has_no_files(self):
        self.ran(6, "not built", "We tried three times and it didn't work.")
        for wish in (6, 7):
            with self.assertRaisesRegex(ValueError, "was not built"):
                stored.files(wish)

    def test_two_results_of_one_wish_are_refused(self):
        self.ran(4)
        self.ran(4, number=2)
        with self.assertRaisesRegex(ValueError, "2 results"):
            stored.files(4)


class Compare(unittest.TestCase):
    built = set(range(1, 11)) - {6}

    def answers(self, wrong=()):
        return {str(wish): [{"line": n, "right": wish in self.built and (wish, n) not in wrong} for n in range(1, count + 1)] for wish, count in compare.LINES.items()}

    def test_the_counts(self):
        right = compare.checked("first", self.answers(wrong=[(1, 1), (4, 2), (4, 3)]), self.built)
        self.assertEqual(compare.says("first", right, self.built),
                         "first: 37 of 45 lines right, 37 of 40 lines of the 9 wishes that came out. 7 of 10 wishes right in every line (2, 3, 5, 7, 8, 9, 10). "
                         "Wishes 4 to 10: 24 of 31 lines, 5 of 7 wishes")

    def test_where_they_differ(self):
        one, other = (compare.checked("x", self.answers(wrong), self.built) for wrong in ([(1, 1)], [(1, 1), (2, 4)]))
        self.assertEqual(compare.differ(one, other), ["wish 2, line 4: right / wrong"])

    def test_answers_that_can_not_be(self):
        short, word, unbuilt = self.answers(), self.answers(), self.answers()
        short["3"].pop()
        word["3"][0]["right"] = "yes"
        unbuilt["6"][0]["right"] = True
        for answers, why in ((short, "each of the 45"), (word, "neither true nor false"), (unbuilt, "was not built")):
            with self.assertRaisesRegex(ValueError, why):
                compare.checked("first", answers, self.built)


if __name__ == "__main__":
    unittest.main()
