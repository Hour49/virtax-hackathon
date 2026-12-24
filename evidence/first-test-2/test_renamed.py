# /// script
# requires-python = ">=3.11"
# dependencies = ["jsonschema==4.26.0", "beautifulsoup4==4.14.3", "html5lib==1.1", "requests==2.32.5"]
# ///
"""Self-checks of renamed.py. No container: uv run test_renamed.py"""
import copy
import unittest
from pathlib import Path

import ft2
import renamed

RUN = Path(__file__).with_name("run")
CHECK = {
    "version": 1,
    "names": {"links": [], "headings": ["Another Deadline"], "labels": ["Deadline for parents"], "records": []},
    "scenes": [{"as": "teacher-1", "steps": [
        {"open": "/new-assignment"},
        {"expect_field": {"label": "Deadline", "value": "Deadline"}},
        {"submit": {"form": {"label": "Set assignment"}, "fields": [
            {"label": "Title", "value": "Deadline"}, {"label": "Deadline", "value": "2026-12-25T16:00"}, {"label": "Deadline for parents", "value": "x"}]}},
        {"expect_text": {"target": {"heading": "Another Deadline"}, "contains": "Deadline"}}]}],
}


def results(*steps):
    """Steps as stand_in.run gives them, from (operation, result, reason)."""
    return [{"scene": 1, "step": n, "operation": operation, "result": result} | ({"failure": {"reason": reason}} if reason else {})
            for n, (operation, result, reason) in enumerate(steps, 1)]


class Rule(unittest.TestCase):
    def test_only_a_label_that_is_exactly_the_old_one_gets_the_new_one(self):
        wanted, before = copy.deepcopy(CHECK), copy.deepcopy(CHECK)
        wanted["scenes"][0]["steps"][1]["expect_field"]["label"] = "Due date and time"
        wanted["scenes"][0]["steps"][2]["submit"]["fields"][1]["label"] = "Due date and time"
        self.assertEqual(renamed.with_new_label(CHECK), (wanted, 2))
        self.assertEqual(CHECK, before)  # the frozen check itself stays

    def test_it_stands_in_16_places_of_six_frozen_checks(self):
        places = {n: renamed.with_new_label(ft2.load(RUN / f"wish-{n:02}/build-1/check.json"))[1] for n in range(1, 11)}
        self.assertEqual(places, {1: 0, 2: 1, 3: 1, 4: 2, 5: 4, 6: 0, 7: 3, 8: 0, 9: 0, 10: 5})


class Runs(unittest.TestCase):
    def test_every_stored_answer_of_these_six_runs_and_each_check_once_without_the_wish(self):
        names = {}
        for wish, name, files, _ in renamed.jobs(RUN, {"a": "the update"}, lambda answer, files: "changed"):
            names.setdefault(wish, []).append((name, files))
        three, two = [[("without", None)] + [(f"try-{n}", "changed") for n in range(1, last + 1)] for last in (3, 2)]
        self.assertEqual(names, {2: three, 3: three, 4: three, 5: three, 7: two, 10: two})

    def test_an_answer_passes_only_if_no_step_fails(self):
        self.assertEqual(renamed.told(results(("open", "passed", None), ("expect_text", "passed", None))), "passes")
        self.assertEqual(renamed.told(results(("open", "passed", None), ("submit", "failed", "not_found"), ("expect_text", "not_reached", None))),
                         "fails at 1.2, submit: not_found")


if __name__ == "__main__":
    unittest.main()
