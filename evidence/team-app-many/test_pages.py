"""python3 -m unittest evidence/team-app-many/test_pages.py"""
import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("pages", Path(__file__).with_name("pages.py"))
pages = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pages)

LOOK = "SELECT person, version, epoch, last_epoch"
ME = ["SELECT release, last_switch FROM release", 'SELECT to_jsonb(r) AS row FROM app."people" r WHERE id = ANY($1)', 'SELECT x FROM app."members" r']
LIST = ["SELECT release, last_switch FROM release", 'SELECT x FROM app."members" r', 'SELECT x FROM app."people" r']


def asks(process, person, begin, end, sql=()):
    """One transaction in the words of Postgres's log. The times are milliseconds after 1,000 s."""
    at = lambda ms: f"{(1_000_000 + ms) / 1000:.3f} {process}"
    return [f"{at(begin)} LOG:  duration: 0.000 ms  statement: BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY",
            f"{at(begin)} LOG:  duration: 0.010 ms  parse s1: {LOOK}",
            f"{at(begin)} LOG:  duration: 0.010 ms  execute s1: {LOOK}",
            f"{at(begin)} DETAIL:  Parameters: $1 = '{person}'",
            *(f"{at(begin)} LOG:  duration: 0.010 ms  execute s2: {one}" for one in sql),
            f"{at(end)} LOG:  duration: 0.010 ms  statement: ROLLBACK"]


def press(person, ms, kind="task", app="normal"):
    return {"person": person, "kind": kind, "app": app, "at": 1_000_000, "ms": ms, "round": 1, "status": 200}


# Ada saves and gets the page after it. Her second page begins when she has waited for 40 ms.
ADA = asks(1, "ada", 5, 6) + asks(2, "ada", 26, 27, ME) + asks(1, "ada", 28, 32, LIST) + asks(1, "ada", 33, 34) + asks(3, "ada", 74, 75, ME) + asks(3, "ada", 76, 80, LIST)


def of(presses, log):
    return pages.pages(presses, pages.transactions(log))


class Pages(unittest.TestCase):
    def test_a_page_waits_from_the_look_at_the_person_to_its_first_question(self):
        found = [(page["admitted"], page["first"], page["last"]) for page in of([press("ada", 82)], ADA)]
        self.assertEqual(found, [(1_000_006, 1_000_026, 1_000_032), (1_000_034, 1_000_074, 1_000_080)])
        ((_, _, people, ms, waits, runs, part),) = pages.table(of([press("ada", 82)], ADA))
        self.assertEqual((people, ms, waits, runs), (1, 82, 60, 12))
        self.assertAlmostEqual(part, 60 / 82)

    def test_the_questions_of_somebody_else_are_not_hers(self):
        log = ADA + asks(9, "ben", 7, 8, ME) + asks(9, "ben", 9, 50, LIST)
        self.assertEqual(of([press("ada", 82)], log), of([press("ada", 82)], ADA))

    def test_what_comes_after_the_press_does_not_count(self):
        log = ADA + asks(4, "ada", 200, 201) + asks(4, "ada", 300, 301, ME)
        self.assertEqual(len(of([press("ada", 82)], log)), 2)

    def test_the_next_look_at_the_person_is_no_question_of_the_page_before(self):
        self.assertEqual(of([press("ada", 82)], ADA + asks(4, "ada", 83, 84)), of([press("ada", 82)], ADA))

    def test_pages_that_overlap_run_at_the_same_time(self):
        one = lambda first, last: {"round": 1, "kind": "task", "first": first, "last": last}
        self.assertEqual(pages.most_at_once([one(0, 10), one(5, 15), one(11, 20)]), {(1, "task"): 2})

    def test_of_two_presses_at_once_only_the_waits_are_known(self):
        log = asks(1, "ada", 1, 2) + asks(2, "ada", 1, 2) + asks(1, "ada", 12, 13, ME) + asks(2, "ada", 32, 33, ME)
        twice = [press("ada", 20, pages.TWICE), press("ada", 40, pages.TWICE)]
        ((_, _, people, ms, waits, runs, _),) = pages.table(of(twice, log))
        self.assertEqual((people, ms, waits, runs), (1, 30, 20, None))

    def test_the_wait_for_the_lock_is_a_part_of_the_time_in_which_the_pages_of_this_app_ran(self):
        press_of = lambda app, *waits: {"kind": "task", "app": app, "saves": [{"waited": wait} for wait in waits]}
        found = pages.in_the_lock(of([press("ada", 82)], ADA), [press_of("normal", 1, 2), press_of("busy", 50), press_of("normal")])
        self.assertEqual(found, {("task", "normal"): (12, 3)})

    def test_a_page_without_its_look_at_the_person_ends_the_count(self):
        with self.assertRaises(SystemExit):
            of([press("ada", 82)], ADA[len(asks(1, "ada", 5, 6)):])


if __name__ == "__main__":
    unittest.main()
