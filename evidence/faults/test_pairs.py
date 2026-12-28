"""Tests pairs.py on made-up results: python3 evidence/faults/test_pairs.py"""
import copy
import unittest

import pairs

PASSES = [{"passes": True}]


def line(name, steps=(), groups=(), left_out=()):
    """`steps`: (number, address, place). `groups`: the numbers of each pair, the shown one first."""
    place = "journey check, step {}, on /a".format
    kept = {"pairs": [{"place": place(first), "same_on": [place(one) for one in more]} for first, *more in groups],
            "left_out": [place(one) for one in left_out]}
    asks = [{"step": f"check {number} pupil-1", "address": address, "verdict": {"says": "asks", "place": place}} for number, address, place in steps]
    found = {"overall": {"says": "asks" if steps else "same"}, "not_the_same": asks, "kept": kept if steps else None}
    return {"id": name, "check_of_the_wish": PASSES, "checks_of_the_app": PASSES, pairs.WITH: found}


TWO = [(1, "/a?of=1", "node 1"), (2, "/a?of=2", "node 1")]


def good():
    """Eight harmless changes with two pairs each, and F13 with a pair for each pupil."""
    lines = {f"{kind}{number:02}": line(f"{kind}{number:02}") for kind in "FH" for number in range(1, 21)}
    for number in range(1, 9):
        steps = [*TWO, (3, "/b", "nav, node 7")]
        lines[f"H{number:02}"] = line(f"H{number:02}", steps, [(1, 2), (3,)])
    lines["F13"] = line("F13", TWO, [(1,), (2,)])
    lines["W08"] = line("W08", TWO, [(1, 2)])
    return lines


def says(lines):
    return list(pairs.judge({"lines": list(lines.values())}).values())


class TheBar(unittest.TestCase):
    def test_all_three_hold(self):
        self.assertEqual(says(good()), [True, True, True])

    def test_a_place_that_was_left_out_is_seen(self):
        lines = good()
        lines["H01"] = line("H01", [*TWO, (3, "/b", "nav, node 7")], [(1, 2)], [3])
        self.assertEqual(says(lines), [False, True, True])

    def test_a_place_behind_the_same_difference_is_seen_too(self):
        lines = good()
        lines["H01"] = line("H01", [(1, "/a", "node 1"), (2, "/a", "node 9")], [(1, 2)])
        self.assertEqual(says(lines), [False, True, True])

    def test_the_same_groups_as_the_right_version_are_too_few(self):
        lines = good()
        lines["F13"] = line("F13", TWO, [(2, 1)])
        self.assertEqual(says(lines), [True, False, True])

    def test_twenty_pairs_are_fine_and_one_more_is_not(self):
        lines = good()
        many = [(number, f"/{number}", "node 1") for number in range(1, 7)]
        lines["H01"] = line("H01", many, [(number,) for number in range(1, 7)])
        self.assertEqual(says(lines), [True, True, True])
        many.append((7, "/7", "node 1"))
        lines["H01"] = line("H01", many, [(number,) for number in range(1, 8)])
        self.assertEqual(says(lines), [True, True, False])

    def test_what_another_test_has_stopped_is_no_question(self):
        lines = good()
        stopped = line("H09", [*TWO], [(1,)], [2])
        stopped["checks_of_the_app"] = [{"passes": False}]
        lines["H09"] = stopped
        self.assertEqual(says(lines), [True, True, True])

    def test_a_file_that_can_not_show_it_is_no_yes(self):
        for change in (lambda lines: lines.pop("F20"), lambda lines: lines.update(F13=line("F13")), lambda lines: lines.update(H01=line("H01"))):
            lines = copy.deepcopy(good())
            change(lines)
            with self.assertRaises(SystemExit):
                says(lines)

    def test_the_two_forms_of_a_place(self):
        self.assertEqual(pairs.step_of("journey day-of-pupil-1, step 9, on /upcoming"), ("day-of-pupil-1", 9))
        self.assertEqual(pairs.step_of("journey check, step 12"), ("check", 12))
        self.assertEqual(pairs.step_of("page 3 of the check as the wish's author sees it, on /messages"), ("check-pages", 3))
        self.assertEqual(pairs.step_of("journey check, step 12, on /a, seen by pupil-2"), ("check", 12))
        self.assertEqual(pairs.step_of("page 3 of the check as the wish's author sees it, on /messages, seen by pupil-3"), ("check-pages", 3))
        with self.assertRaises(SystemExit):
            pairs.step_of("somewhere")


if __name__ == "__main__":
    unittest.main()
