# /// script
# requires-python = ">=3.11"
# dependencies = ["jsonschema==4.26.0", "beautifulsoup4==4.14.3", "html5lib==1.1", "requests==2.32.5"]
# ///
"""Self-checks of product.py. No container: uv run test_product.py"""
import contextlib
import copy
import io
import unittest
from pathlib import Path

import product

RUN = Path(__file__).with_name("run")


def step(number, operation, reason=None, text="Hello", result=None):
    """One step as a runner gives it."""
    entry = {"scene": 1, "step": number, "operation": operation, "result": result or ("failed" if reason else "passed")}
    if reason:
        entry["failure"] = {"version": 1, "scene": 1, "step": number, "operation": operation, "reason": reason,
                            "observed": {"path": "/", "status": 200, "text": text, "truncated": False}}
    return entry


class Comparison(unittest.TestCase):
    THEN = [step(1, "open"), step(2, "expect_text", "expectation_failed"), step(3, "follow", "not_found"), step(4, "expect_status", result="not_reached")]

    def test_the_same_steps_have_no_difference(self):
        self.assertEqual(product.differences(self.THEN, copy.deepcopy(self.THEN)), ([], []))

    def test_another_result_or_another_reason_is_a_difference(self):
        now = [step(1, "open"), step(2, "expect_text", "not_found"), step(3, "follow"), step(4, "expect_status")]
        self.assertEqual(product.differences(self.THEN, now)[0], [
            ("1.2", "expect_text", "expectation_failed", "not_found"), ("1.3", "follow", "not_found", "passed"), ("1.4", "expect_status", "not_reached", "passed")])

    def test_the_same_failure_with_another_page_is_told_apart(self):
        now = copy.deepcopy(self.THEN)
        now[1]["failure"]["observed"] |= {"text": "Hello you", "status": 404}
        self.assertEqual(product.differences(self.THEN, now), ([], [("1.2", "expect_text", ["status", "text"])]))

    def test_runs_of_two_different_checks_are_not_compared(self):
        other = [step(1, "open"), step(2, "expect_status", "expectation_failed"), *self.THEN[2:]]
        for now in (self.THEN[:3], other):
            with self.assertRaises(ValueError):
                product.differences(self.THEN, now)


class Stored(unittest.TestCase):
    def test_every_run_of_the_counted_result_is_in_one_part_and_nothing_else_is(self):
        places = [place.relative_to(RUN).as_posix() for place in product.stored(RUN)]
        parts = {part: [p for p in places if product.part_of(p) == part] for part in product.PARTS}
        self.assertEqual({part: len(found) for part, found in parts.items()}, {"build-1": 18, "build-2": 18, "cross": 18, "move": 31})
        self.assertEqual(sum(map(len, parts.values())), len(places))
        self.assertIn("wish-03/move/merge", places)
        self.assertFalse([p for p in places if not p.startswith("wish-")])

    def test_what_was_not_repeated_is_counted_and_not_taken_for_the_same(self):
        with contextlib.redirect_stdout(io.StringIO()) as said:
            product.compare(RUN, RUN / "nowhere")
        self.assertEqual(said.getvalue().splitlines()[:2], ["0 pairs of runs with both runners, 0 steps. Each pair agrees with itself.", "Not repeated: 85"])


if __name__ == "__main__":
    unittest.main()
