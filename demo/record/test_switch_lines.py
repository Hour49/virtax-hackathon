"""Tests switch-lines: `python3 demo/record/test_switch_lines.py`. The stored run is the real file, and `sleep` is a
stand-in that writes down what it was asked and returns, so no pause is waited for."""
import os
import pathlib
import subprocess
import tempfile
import time
import unittest

HERE = pathlib.Path(__file__).resolve().parent
RUN = HERE.parents[1] / "evidence/copy-switch/results/live-switch-2026-12-24-231213.txt"
LINES = [
    "== kill -9 before the switch, with the database changed already",
    "== the same, and kill -9 again in the middle of going back",
    "    ok  control had not got ready: wanted and got '0'",
    "            control has gone back at the second try",
    "    ok  after two kills: each of 39 answered saves is there once: wanted and got '0'",
    "    ok  at the end: each of 61 answered saves is there once: wanted and got '0'",
    "51 checks, 0 failed",
]


class Lines(unittest.TestCase):
    def setUp(self):
        self.folder = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory(prefix="switch-lines-")))
        (self.folder / "bin").mkdir()
        (self.folder / "bin/sleep").write_text('#!/bin/sh\necho "$1" >>"$PAUSES"\n')
        (self.folder / "bin/sleep").chmod(0o755)
        self.pauses = self.folder / "pauses"
        self.pauses.touch()

    def run_it(self, file=RUN, **env):
        began = time.monotonic()
        done = subprocess.run(["bash", HERE / "switch-lines", file], capture_output=True, text=True, stdin=subprocess.DEVNULL,
                              env=os.environ | {"PATH": f"{self.folder / 'bin'}:{os.environ['PATH']}", "PAUSES": str(self.pauses)} | env)
        self.took = int((time.monotonic() - began) * 1000) + 1
        return done

    def changed(self, old, new, count=1):
        text = RUN.read_text()
        self.assertEqual(text.count(old), count)
        (self.folder / "run.txt").write_text(text.replace(old, new))
        return self.folder / "run.txt"

    def test_the_seven_lines_of_the_stored_run_as_the_file_has_them_without_their_times(self):
        done = self.run_it()
        self.assertEqual((done.returncode, done.stderr), (0, ""))
        self.assertEqual(done.stdout.splitlines(), LINES)
        # Each is a line of the file, once, and what was taken out of it is a time and nothing else.
        stored = RUN.read_text().splitlines()
        with_times = [LINES[0] + " (after 288 s)", LINES[1] + " (after 308 s)", LINES[2], "   1552 ms  control has gone back at the second try",
                      LINES[4], LINES[5], LINES[6] + ", 382 s"]
        self.assertEqual([stored.count(line) for line in with_times], [1] * 7)
        self.assertEqual(len(LINES[3]), len(with_times[3]), "the blanks are as long as the time was")
        self.assertEqual(self.pauses.read_text(), "", "without MOMENTS nothing waits")

    def test_a_run_with_a_failed_check_is_not_shown(self):
        done = self.run_it(self.changed("51 checks, 0 failed, 382 s", "51 checks, 1 failed, 382 s"))
        self.assertEqual((done.returncode, done.stdout), (2, ""))
        self.assertIn("has this line 0 times", done.stderr)

    def test_a_line_that_is_missing_or_there_twice_shows_nothing(self):
        once = "    ok  after two kills: each of 39 answered saves is there once: wanted and got '0'\n"
        for name, file in (("missing", self.changed(once, "")), ("twice", self.changed(once, once + once))):
            with self.subTest(name):
                done = self.run_it(file)
                self.assertEqual((done.returncode, done.stdout), (2, ""))
                self.assertIn("it has to be there once", done.stderr)

    def test_a_check_that_did_not_pass_in_one_of_the_lines_shows_nothing(self):
        done = self.run_it(self.changed("each of 39 answered saves is there once: wanted and got '0'", "each of 39 answered saves is there once: wanted '0' and got '2'"))
        self.assertEqual((done.returncode, done.stdout), (2, ""))

    def test_with_moments_each_line_waits_for_its_own_second(self):
        moments = [5.7, 9, 10, 10.9, 12.3, 13.5, 15]
        done = self.run_it(MOMENTS=" ".join(f"{one:g}" for one in moments))
        self.assertEqual((done.returncode, done.stdout.splitlines()), (0, LINES), done.stderr)
        asked = [round(float(one) * 1000) for one in self.pauses.read_text().split()]
        # Nothing was waited for, so each pause is what was left until the line's moment, and the whole run took `took`.
        self.assertEqual(len(asked), 7)
        for pause, moment in zip(asked, moments):
            with self.subTest(moment=moment):
                self.assertLessEqual(pause, moment * 1000)
                self.assertGreaterEqual(pause, moment * 1000 - self.took)

    def test_moments_that_are_not_seven_numbers_are_refused(self):
        for moments in ("1 2 3", "1 2 3 4 5 6 soon", "1 2 3 4 5 6 7 8"):
            with self.subTest(moments):
                done = self.run_it(MOMENTS=moments)
                self.assertEqual((done.returncode, done.stdout), (2, ""))


if __name__ == "__main__":
    unittest.main()
