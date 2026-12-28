"""python3 -m unittest evidence/team-app-many/test_waiting.py"""
import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("waiting", Path(__file__).with_name("waiting.py"))
waiting = importlib.util.module_from_spec(spec)
spec.loader.exec_module(waiting)

# Two saves at once: ada has the lock for 10 ms, and ben waits for it. A look without the lock is there too.
LOG = """\
1000.001 7 LOG:  duration: 0.100 ms  statement: BEGIN ISOLATION LEVEL READ COMMITTED READ WRITE
1000.001 8 LOG:  duration: 0.100 ms  statement: BEGIN ISOLATION LEVEL READ COMMITTED READ WRITE
1000.002 7 LOG:  duration: 0.010 ms  parse s1: SELECT person, version, epoch,
1000.002 7 LOG:  duration: 0.200 ms  execute s1: SELECT person, version, epoch,
\t             FROM access WHERE person = $1 FOR SHARE
1000.002 7 DETAIL:  Parameters: $1 = 'ada'
1000.002 8 LOG:  duration: 0.200 ms  execute s1: SELECT pg_advisory_xact_lock_shared(1)
1000.002 9 LOG:  duration: 0.200 ms  statement: BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY
1000.003 8 LOG:  duration: 0.200 ms  execute s2: SELECT person, version, epoch,
\t             FROM access WHERE person = $1 FOR SHARE
1000.003 8 DETAIL:  Parameters: $1 = 'ben'
1000.003 7 LOG:  duration: 0.050 ms  execute s3: SELECT pg_advisory_xact_lock(hashtext('app'), hashtext('saves'))
1000.004 9 LOG:  duration: 0.100 ms  statement: COMMIT
1000.013 7 LOG:  duration: 6.000 ms  statement: COMMIT
1000.013 8 LOG:  duration: 9.500 ms  execute s3: SELECT pg_advisory_xact_lock(hashtext('app'), hashtext('saves'))
1000.018 8 LOG:  duration: 0.100 ms  statement: ROLLBACK
1000.019 7 LOG:  duration: 0.100 ms  statement: BEGIN ISOLATION LEVEL READ COMMITTED READ WRITE
1000.019 7 LOG:  duration: 0.003 ms  execute s4: SELECT pg_advisory_xact_lock_shared(1)
1000.019 7 LOG:  duration: 0.200 ms  execute s1: SELECT person, version, epoch,
\t             FROM access WHERE person = $1 FOR SHARE
1000.019 7 DETAIL:  Parameters: $1 = 'cleo'
1000.029 7 LOG:  duration: 0.100 ms  statement: COMMIT
""".splitlines()


def press(person, ms, kind="task", at=1_000_000, round=1):
    return {"person": person, "kind": kind, "at": at, "ms": ms, "round": round, "status": 200}


class Waiting(unittest.TestCase):
    def test_who_waited_and_who_had_the_lock(self):
        done = waiting.transactions(LOG)
        self.assertEqual([one["person"] for one in done], [None, "ada", "ben", "cleo"])
        _, ada, ben, tick = done
        # The gate has a shared lock with nearly the same name, and a tick takes only that one.
        self.assertIsNone(tick["got"])
        self.assertAlmostEqual(ada["end"] - ada["got"], 10, places=3)
        self.assertEqual((ada["waited"], ada["commit"]), (0.05, 6.0))
        self.assertAlmostEqual(ben["end"] - ben["got"], 5, places=3)
        self.assertEqual((ben["waited"], ben["commit"]), (9.5, 0.0))

    def test_the_lock_is_the_queue_only_if_it_is_taken_nearly_all_the_time(self):
        for ms, part, says in ((18, 15 / 18, "the lock"), (30, 0.5, "partly the lock"), (100, 0.15, "not the lock")):
            presses = [press("ada", ms), press("ben", ms)]
            parts, lost = waiting.look(presses, waiting.transactions(LOG))
            self.assertEqual(lost, 0)
            self.assertAlmostEqual(parts[(1, "work")]["lock_taken"], part, places=3)
            self.assertEqual(waiting.verdict(parts), says)

    def test_how_long_the_saves_waited(self):
        presses = [press("ada", 20), press("ben", 20)]
        waiting.to_presses(presses, waiting.transactions(LOG))
        self.assertEqual(waiting.waited(presses), "a save waited for the lock 4.8 ms in the median, 9.5 ms at most, and 1 of 2 at least 1 ms")
        self.assertEqual(waiting.waited([{"saves": []}]), "no save with the lock")

    def test_too_many_saves_without_a_press_say_nothing(self):
        parts = {(1, "work"): {"lock_taken": 0.9, "ms": 10, "open": 5}}
        self.assertEqual(waiting.says(parts, 100, 5), "verdict: the lock")
        for saves, lost in ((100, 6), (954, 954), (0, 0)):
            self.assertIn("says nothing", waiting.says(parts, saves, lost))
            self.assertNotIn("verdict:", waiting.says(parts, saves, lost))

    def test_a_run_whose_saves_did_not_meet_says_nothing(self):
        def run(*most):
            return {(number, "work"): {"lock_taken": 0.1, "ms": 10, "open": one} for number, one in enumerate(most)}
        self.assertEqual(waiting.says(run(*[5] * 12, 4, 4, 1), 100, 0), "verdict: not the lock")
        self.assertEqual(waiting.says(run(*[5] * 11, 4, 4, 4, 4), 100, 0),
                         "no verdict, because only 11 of 15 moments had 5 saves with the lock open at once: this run says nothing")

    def test_how_many_saves_were_open_at_once(self):
        # One that begins when another one ends is not together with it.
        self.assertEqual(waiting.most_at_once([(0, 10), (2, 5), (4, 6), (6, 9), (10, 12)]), 3)
        self.assertEqual(waiting.most_at_once([]), 0)
        parts, _ = waiting.look([press("ada", 30), press("ben", 30)], waiting.transactions(LOG))
        self.assertEqual(parts[(1, "work")]["open"], 2)

    def test_of_how_many_double_presses_both_saves_were_open_at_once(self):
        def pair(person, one, other):
            return [press(person, 30, "comment, pressed twice") | {"saves": [{"begin": begin, "end": end}]} for begin, end in (one, other)]
        self.assertEqual(waiting.pairs(pair("ada", (0, 5), (4, 9)) + pair("ben", (0, 5), (5, 9))), (1, 2))

    def test_each_save_goes_to_its_own_press(self):
        presses = [press("ada", 20), press("ben", 20), press("ben", 20, at=2_000_000, round=2)]
        waiting.to_presses(presses, waiting.transactions(LOG))
        self.assertEqual([len(one["saves"]) for one in presses], [1, 1, 0])
        self.assertEqual(waiting.to_presses([press("ada", 20)], waiting.transactions(LOG)), 1)

    def test_two_presses_at_once_have_one_save_each(self):
        two = [press("ada", 30, "comment, pressed twice"), press("ada", 20, "comment, pressed twice")]
        done = [{"person": "ada", "begin": 1_000_001, "got": 1_000_000 + got, "end": 1_000_000 + end} for got, end in ((2, 9), (9, 15))]
        waiting.to_presses(two, done)
        self.assertEqual([[one["got"] - 1_000_000 for one in press["saves"]] for press in two], [[9], [2]])

    def test_the_time_that_two_spans_share_counts_once(self):
        self.assertEqual(waiting.taken([(0, 6), (4, 8), (20, 30)], 0, 10), 0.8)

    def test_only_the_load_while_everybody_saved_counts(self):
        load = [{"at": at, "others": others} for at, others in ((0, None), (10, 9), (20, 1), (30, 3), (40, 9))]
        self.assertEqual(waiting.others(load, 15, 35), 2)
        self.assertIsNone(waiting.others(load, 50, 60))

    def test_on_a_busy_computer_it_says_nothing_about_the_busy_computer(self):
        self.assertEqual("the computer was quiet", waiting.counts_for(4.0, 4.0))
        for before, during in ((4.01, 1.0), (1.0, 4.01), (1.0, None)):
            self.assertIn("says nothing about the busy computer", waiting.counts_for(before, during))

    def test_how_much_of_the_other_programs_has_no_name(self):
        load = [{"at": 10, "others": 9, "most": {"node": 9}}, {"at": 20, "others": 6, "most": {"node": 1, "python": 3, "another program": 1}},
                {"at": 30, "others": 2, "most": {"python": 1}}, {"at": 31, "others": 5}]
        self.assertEqual(waiting.by_name(load, 15, 30), "python 2.0, node 0.5, without a name here 1.5")
        self.assertEqual(waiting.by_name(load, 50, 60), "")


if __name__ == "__main__":
    unittest.main()
