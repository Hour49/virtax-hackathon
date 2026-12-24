"""Tests of `show` on the stored results: python3 evidence/attacks/test_show.py"""
import json
import os
import pty
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).parent
OFFLINE = HERE / "results/offline-2026-12-24-1507.json"
ON_VIRTAX = HERE / "results/live-2026-12-24-0625.json"
FAILED = HERE / "results/live-2026-12-24-0417.json"  # the processor attack didn't work without its defence
PLAIN = {key: value for key, value in os.environ.items() if key not in ("NO_COLOR", "TERM")} | {"TERM": "xterm"}


def show(path, **more):
    return subprocess.run([HERE / "show", path], capture_output=True, text=True, env=PLAIN, **more)


def changed(change, path=OFFLINE):
    """Shows a stored result after `change` did something to it."""
    result = json.loads(path.read_text())
    change(result)
    with tempfile.NamedTemporaryFile("w", suffix=".json") as file:
        json.dump(result, file)
        file.flush()
        return show(file.name)


def row(result, attack, *without):
    return next(row for row in result["rows"] if row["attack"] == attack and row["without"] == list(without))


def line(got, start):
    """The only line of the table with this attack."""
    [found] = [line for line in got.stdout.splitlines() if start in line]
    return found


class Table(unittest.TestCase):
    def test_a_good_run_has_one_line_for_each_attack_with_what_stops_it(self):
        got = show(OFFLINE)
        self.assertEqual((got.returncode, got.stderr), (0, ""))
        self.assertRegex(line(got, "X3b "), r"^   X3b .*stopped by the time in the pass +works without it$")
        for button in ("sign out", "Use this"):
            self.assertRegex(line(got, f'X9   Press our "{button}"'), r"stopped by origin or form check +works without both$")
        self.assertRegex(line(got, "older messages out"), r"stopped by the sender limit +works without it$")
        self.assertIn("14 attacks. 12 stopped", got.stdout)
        self.assertNotIn("!!", got.stdout)

    def test_what_still_works_and_what_is_not_shown_stand_in_the_table_and_in_the_sum(self):
        got = show(OFFLINE)
        self.assertRegex(line(got, "X11c "), r"^-> X11c .*STILL WORKS")
        self.assertRegex(line(got, "X4b "), r"^-> X4b .*NOT TRIED")
        self.assertIn("-> 1 STILL WORKS.", got.stdout)
        self.assertRegex(line(show(ON_VIRTAX), "X7b "), r"^-> X7b .*no off switch")

    def test_it_says_where_and_when(self):
        without = show(OFFLINE).stdout
        for text in ("without virtax: a fake", "Ryzen", "2026-12-24T15:07:09Z", "46b9eaefd4b1", OFFLINE.name):
            self.assertIn(text, without)
        real = show(ON_VIRTAX).stdout
        for text in ("on virtax: vx 0.1.19", "in a VM", "2026-12-24T06:25:41Z", "1ee96c1636d8", ON_VIRTAX.name):
            self.assertIn(text, " ".join(real.split()))

    def test_every_stored_result_with_these_rows_fits_100_columns(self):
        for path in (OFFLINE, *HERE.glob("results/live-*.json")):
            got = show(path.relative_to(HERE), cwd=HERE)
            self.assertIn("THE ATTACK", got.stdout, path)
            self.assertLessEqual(max(map(len, got.stdout.splitlines())), 100, path)


class NotAsExpected(unittest.TestCase):
    def test_an_attack_that_got_through_is_impossible_to_miss(self):
        def through(result):
            row(result, "X3b")["seen"] = "works"
            result["passed"] = False

        got = changed(through)
        self.assertEqual(got.returncode, 1)
        self.assertRegex(line(got, "X3b  "), r"^!! X3b .*IT GOT THROUGH THE DEFENCE")
        self.assertIn("11 stopped", got.stdout)
        self.assertIn("!! 1 GOT THROUGH THE DEFENCE.", got.stdout)
        self.assertIn("!! NOT AS EXPECTED\n!! X3b, a save with a pass", got.stdout)

    def test_one_of_several_tries_is_enough_to_get_through(self):
        def through(result):
            row(result, "X7b")["seen"] = "works"

        got = changed(through, ON_VIRTAX)
        self.assertEqual(got.returncode, 1)
        self.assertRegex(line(got, "X7b  "), r"^!! X7b .*IT GOT THROUGH")

    def test_nothing_is_said_to_stop_an_attack_that_did_not_work_without_it(self):
        got = show(FAILED)
        self.assertEqual(got.returncode, 1)
        self.assertRegex(line(got, "X11b Take the processor"), r"^!! .*stopped, NOT SHOWN by what +NOT SHOWN$")

    def test_no_result_is_not_a_stopped_attack(self):
        def nothing(result):
            next(row for row in result["rows"] if "memory" in row["what"] and not row["without"])["seen"] = "too little"

        got = changed(nothing, ON_VIRTAX)
        self.assertEqual(got.returncode, 1)
        self.assertRegex(line(got, "X11b Take 1024"), r"^!! .*NO RESULT")
        self.assertIn('seen "too little"', " ".join(got.stdout.split()))

    def test_one_defence_that_was_not_enough_alone_is_seen(self):
        def weaker(result):
            [only] = [one for one in result["rows"] if "sign out" in one["what"] and one["without"] == ["Origin"]]
            only["seen"] = "works"

        got = changed(weaker)
        self.assertEqual(got.returncode, 1)
        self.assertRegex(line(got, 'X9   Press our "sign out"'), r"^!! .*stopped by the origin check")
        self.assertRegex(line(got, 'X9   Press our "Use this"'), r"^   .*stopped by origin or form check")

    def test_what_the_file_says_about_the_whole_run_counts_too(self):
        got = changed(lambda result: result.update(passed=False))
        self.assertEqual(got.returncode, 1)
        self.assertIn("NOT AS EXPECTED", got.stdout)


class Refused(unittest.TestCase):
    def refused(self, got, *texts):
        self.assertEqual((got.returncode, got.stdout), (2, ""))
        for text in texts:
            self.assertIn(text, got.stderr)

    def test_a_missing_row_an_unknown_name_and_a_row_that_comes_twice(self):
        self.refused(changed(lambda result: result["rows"].remove(row(result, "X4a"))), "no row: X4a", "every defence")
        self.refused(changed(lambda result: row(result, "X4a").update(attack="X99")), "not known here: X99", "no row: X4a")
        self.refused(changed(lambda result: row(result, "X3c", "Epoch").update(without=["Luck"])), "without Luck")
        self.refused(changed(lambda result: result["rows"].append(row(result, "X4a"))), "2 rows: X4a")

    def test_a_file_that_expects_a_known_defence_to_fail(self):
        self.refused(changed(lambda result: row(result, "X3b").update(expected="works", seen="works")), "known otherwise: X3b")

    def test_an_attack_that_got_through_is_named_even_then(self):
        def both(result):
            result["rows"].remove(row(result, "X4a"))
            row(result, "X3b")["seen"] = "works"

        self.refused(changed(both), "no row: X4a", 'expected "stopped", seen "works"')

    def test_what_is_no_result_file(self):
        self.refused(show(HERE / "results/live-2026-12-24-0552.txt"), "no result file")
        self.refused(show(HERE / "nothing.json"), "no result file")
        self.refused(changed(lambda result: result.pop("date")), "date")
        self.refused(changed(lambda result: result.pop("virtax")), "whether virtax was real")


class Colour(unittest.TestCase):
    def in_a_terminal(self, **more):
        ours, its = pty.openpty()
        subprocess.run([HERE / "show", FAILED], stdout=its, env=PLAIN | more, check=False)
        os.close(its)
        text = b""
        try:
            while part := os.read(ours, 65536):
                text += part
        except OSError:  # Linux says so when the other end is closed
            pass
        os.close(ours)
        return text.decode().replace("\r\n", "\n")

    def test_colour_only_in_a_terminal_and_it_only_repeats_what_the_words_say(self):
        plain = show(FAILED).stdout
        self.assertNotIn("\033", plain)
        coloured = self.in_a_terminal()
        self.assertIn("\033[1;97;41m!!", coloured)
        for code in ("\033[0m", "\033[1m", "\033[32m", "\033[1;33m", "\033[1;97;41m"):
            coloured = coloured.replace(code, "")
        self.assertEqual(coloured, plain)
        self.assertEqual(self.in_a_terminal(NO_COLOR="1"), plain)


if __name__ == "__main__":
    unittest.main()
