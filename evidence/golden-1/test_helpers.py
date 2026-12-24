"""What own_test in helpers.sh makes of the lines that the builder writes into the log."""
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
WISH, OTHER = "a" * 32, "b" * 32


def line(passed, try_number=1, wish=WISH, own="true", steps=5):
    return (
        f" INFO yours_wishes::build::code: a test ran with the change wish={wish} "
        f"try_number={try_number} own={own} steps={steps} passed={passed}\n"
    )


TROUBLE = f" WARN yours_wishes::build::steps: our own side is in trouble wish={WISH} step=code kind=fleet\n"


def own_test(*lines):
    with tempfile.TemporaryDirectory() as work:
        versions = [{"author": "parent-1", "id": WISH}, {"author": "parent-2", "id": OTHER}]
        Path(work, "ledger.json").write_text(json.dumps({"versions": versions}))
        Path(work, "control.said").write_text("".join(lines))
        command = ["bash", "-euc", '. "$0"; work=$1; own_test parent-1', str(HERE / "helpers.sh"), work]
        return subprocess.run(command, check=True, capture_output=True, text=True).stdout.strip()


class OwnTest(unittest.TestCase):
    def test_two_passes(self):
        self.assertEqual(own_test(line("true"), line("true")), "true true")

    def test_trouble_of_ours_repeats_the_step_with_the_same_number(self):
        said = own_test(line("true"), TROUBLE, line("true"), line("true"))
        self.assertEqual(said, "true true")

    def test_an_earlier_try_that_failed_does_not_count(self):
        said = own_test(line("false"), line("true", 2), line("true", 2))
        self.assertEqual(said, "true true")

    def test_the_last_run_did_not_pass(self):
        self.assertEqual(own_test(line("true"), line("false")), "true false")

    def test_passes_of_an_earlier_try_do_not_count(self):
        said = own_test(line("true"), line("true"), line("false", 2))
        self.assertEqual(said, "false")

    def test_it_ran_once(self):
        self.assertEqual(own_test(line("true")), "true")

    def test_nothing_of_this_wish(self):
        others = line("true", wish=OTHER), line("true", own="false"), line("true", steps=0)
        self.assertEqual(own_test(*others, *others), "")


if __name__ == "__main__":
    unittest.main()
