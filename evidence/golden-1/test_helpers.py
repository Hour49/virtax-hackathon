"""What own_test and red_without in helpers.sh make of what the builder writes into the log and into the ledger."""
import json
import sqlite3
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


FROZEN = {"name": "check-1", "state": {"done": {"frozen": {"check": {}, "look_at": "Still to hand in", "says": "It looks."}}}}
UNUSABLE = {"name": "check-1", "state": {"done": {"unusable": {"answer": None, "why": "the test proves nothing"}}}}
SKIPPED = {"name": "check-2", "state": {"done": "skipped"}}
BEGUN = {"name": "check-1", "state": "begun"}


def red_without(*steps, person="parent-1", kind="build-wish"):
    """What it says of the wish of parent-1, when the ledger has a wish of `person` with these steps."""
    with tempfile.TemporaryDirectory() as work:
        ledger = Path(work, "live.ledger")
        with sqlite3.connect(ledger) as base:
            base.execute("CREATE TABLE operations (place INTEGER PRIMARY KEY, id TEXT, kind TEXT, state TEXT, rest TEXT)")
            for number, (who, its) in enumerate((("parent-2", [FROZEN]), (person, steps)) if person != "parent-2" else ((person, steps),)):
                rest = {"input": {"wish": {"author": who, "version": OTHER if who == "parent-2" else WISH}}, "steps": list(its)}
                base.execute("INSERT INTO operations (id, kind, state, rest) VALUES (?, ?, 'done', ?)",
                             (str(number), "build-wish" if who == "parent-2" else kind, json.dumps(rest)))
        base.close()
        command = ["bash", "-euc", '. "$0"; work=$1; red_without "$2" "$3"', str(HERE / "helpers.sh"), work, str(ledger), WISH]
        return subprocess.run(command, check=True, capture_output=True, text=True).stdout.strip()


class RedWithout(unittest.TestCase):
    def test_the_ledger_keeps_the_test_as_one_that_failed(self):
        said = 'red, and there was no link "Still to hand in"'
        self.assertEqual(red_without({"name": "app", "state": {"done": {"app": {}}}}, FROZEN, SKIPPED), said)

    def test_the_new_thing_is_no_link_on_the_first_page(self):
        frozen = {"name": "check-2", "state": {"done": {"frozen": {"check": {}, "look_at": None, "says": "It looks."}}}}
        self.assertEqual(red_without(UNUSABLE, frozen), "red")

    def test_nobody_has_seen_it_fail(self):
        for steps in ((), (UNUSABLE,), (BEGUN,), (SKIPPED,)):
            with self.subTest(steps):
                self.assertEqual(red_without(*steps), "nobody knows")

    def test_it_is_the_test_of_somebody_else_or_of_another_kind_of_work(self):
        self.assertEqual(red_without(FROZEN, person="parent-2"), "nobody knows")
        self.assertEqual(red_without(FROZEN, kind="try-wish"), "nobody knows")

    def test_there_is_no_ledger(self):
        command = ["bash", "-euc", '. "$0"; red_without /nowhere/live.ledger a', str(HERE / "helpers.sh")]
        self.assertEqual(subprocess.run(command, capture_output=True, text=True).stdout.strip(), "nobody knows")


if __name__ == "__main__":
    unittest.main()
