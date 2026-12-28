"""Tests story.py on changed copies of the two stored runs: `python3 site/test_story.py` (no virtax, no browser, no package)."""
import contextlib
import io
import json
import shutil
import sqlite3
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import story  # noqa: E402


class Copies(unittest.TestCase):
    """Each test has its own copy of the files that story.py reads."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.at = Path(folder.name)
        wish, update = self.at / story.WISH.name, self.at / story.UPDATE.name
        wish.mkdir()
        for end in (".txt", "-wishes.json"):
            shutil.copy(f"{story.WISH}{end}", f"{wish}{end}")
        for name in ("live.ledger", "control.said"):
            shutil.copy(story.WISH / name, wish / name)
        for end in (".txt", ".ledger", "-owner.txt", "-steps.txt", "-pages.txt"):
            shutil.copy(f"{story.UPDATE}{end}", f"{update}{end}")
        for name, value in (("WISH", wish), ("UPDATE", update)):
            patch = mock.patch.object(story, name, value)
            patch.start()
            self.addCleanup(patch.stop)

    def change(self, path, old, new, times=None):
        text = Path(path).read_text(encoding="utf-8")
        self.assertGreaterEqual(text.count(old), 1, old)
        if times is not None:
            self.assertEqual(text.count(old), times, old)
        Path(path).write_text(text.replace(old, new), encoding="utf-8")

    def ledger(self, path, *statements):
        with contextlib.closing(sqlite3.connect(path)) as base:
            for statement, values in statements:
                self.assertGreaterEqual(base.execute(statement, values).rowcount, 1, statement)
            base.commit()

    def record(self, change):
        """Changes the row of the update."""
        with contextlib.closing(sqlite3.connect(f"{story.UPDATE}.ledger")) as base:
            row = json.loads(base.execute("select rest from updates").fetchone()[0])
            change(row)
            base.execute("update updates set rest = ?", (json.dumps(row),))
            base.commit()

    def refused(self, make, words):
        with self.assertRaisesRegex(story.Missing, words):
            make()


class TheFile(Copies):
    def test_it_is_what_the_runs_give(self):
        made = {"wish": story.the_wish(), "update": story.the_update()}
        self.assertEqual(json.loads(story.OUT.read_text(encoding="utf-8")), json.loads(json.dumps(made)))

    def test_a_missing_line_writes_nothing_and_ends_with_2(self):
        self.change(f"{story.UPDATE}.txt", "ended with: 0", "ended with: 1", 1)
        out = self.at / "story.json"
        with mock.patch.object(story, "OUT", out), mock.patch.object(sys, "argv", ["story.py"]), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(story.main(), 2)
        self.assertFalse(out.exists())

    def test_check_says_when_the_file_is_an_old_one(self):
        out = self.at / "story.json"
        out.write_text("{}\n", encoding="utf-8")
        with mock.patch.object(story, "OUT", out), mock.patch.object(sys, "argv", ["story.py", "--check"]), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(story.main(), 1)
        self.assertEqual(out.read_text(encoding="utf-8"), "{}\n")


class TheWish(Copies):
    def test_a_run_that_has_not_passed(self):
        self.change(f"{story.WISH}.txt", "ended with: 0", "ended with: 1", 1)
        self.refused(story.the_wish, "has not passed")

    def test_nobody_kept_a_wish(self):
        self.change(f"{story.WISH}-wishes.json", '"accepted"', '"ready"')
        self.refused(story.the_wish, "no wish that somebody kept")

    def test_the_test_of_the_wish_failed_once(self):
        self.change(story.WISH / "control.said", "passed=true", "passed=false")
        self.refused(story.the_wish, "didn't pass both times")

    def test_nothing_says_that_the_test_failed_without_the_wish(self):
        self.change(f"{story.WISH}.txt", "without the change: red", "without the change: green")
        self.refused(story.the_wish, "the test without the change")

    def test_not_two_wishes_that_were_built_and_tried(self):
        self.ledger(story.WISH / "live.ledger", ("update operations set kind = 'other' where place = 34", ()))
        self.refused(story.the_wish, "isn't two wishes")


class TheUpdate(Copies):
    def test_an_update_that_was_stopped(self):
        self.record(lambda row: row.update(why_stopped="the owner"))
        self.refused(story.the_update, "it was stopped")

    def test_a_machine_that_no_operation_made(self):
        self.ledger(f"{story.UPDATE}.ledger", ("update machines set operation = 'another' where place = 40", ()))
        self.refused(story.the_update, "1 machines of the ledger were made by no operation")

    def test_a_machine_that_is_gone_and_that_nothing_removed(self):
        self.ledger(f"{story.UPDATE}.ledger", ("update machines set state = 'gone' where place = (select max(place) from machines)", ()))
        self.refused(story.the_update, "aren't those that an operation removed")

    def test_a_wish_that_looks_different_and_nobody_said_yes(self):
        def change(row):
            row["versions"]["missed-deadlines"]["tries"]["last"]["built"]["owner"] = None
        self.record(change)
        self.refused(story.the_update, "missed-deadlines looks different, came along, and nobody said yes")

    def test_a_wish_that_looks_different_and_the_owner_said_no(self):
        def change(row):
            row["versions"]["put-away"]["tries"]["last"]["built"]["owner"]["is_fine"] = False
        self.record(change)
        self.refused(story.the_update, "put-away looks different, came along, and nobody said yes")

    def test_the_question_to_the_owner_is_not_in_the_output(self):
        self.change(f"{story.UPDATE}.txt", 'put-away: asked "Is', 'put-away: heard "Is', 1)
        self.refused(story.the_update, "the question about put-away")

    def test_nothing_says_whether_a_wish_came_along(self):
        self.change(f"{story.UPDATE}.txt", "this-week: did it come along", "this-week: did it move", 1)
        self.refused(story.the_update, "this-week: did it come along")

    def test_a_save_that_was_refused(self):
        self.change(f"{story.UPDATE}.txt", "saved 4, given back 0, refused 0", "saved 3, given back 0, refused 1", 1)
        self.refused(story.the_update, "the saves during the copy")

    def test_a_person_that_the_page_does_not_have(self):
        people = dict(story.WHO, **{"pupil-9": "somebody"})
        with mock.patch.object(story, "WHO", people):
            self.refused(story.the_update, "the four people of the page")

    def test_times_and_ledger_in_another_order(self):
        # The new release is seen before the update has begun.
        text = Path(f"{story.UPDATE}-pages.txt").read_text(encoding="utf-8").splitlines()
        first = next(i for i, line in enumerate(text) if " page " in line)
        text[first] = text[first].replace(" page old-", " page new-")
        Path(f"{story.UPDATE}-pages.txt").write_text("\n".join(text) + "\n", encoding="utf-8")
        self.refused(story.the_update, "don't agree")


class ARule(unittest.TestCase):
    def test_a_world_that_is_for_no_known_test(self):
        with self.assertRaisesRegex(story.Missing, "the world of line 7 is for no test"):
            story.tests_of([{"at": 7, "points": []}], {7: ("old",)}, [], {}, "pnt_1")

    def test_a_line_that_is_there_twice(self):
        with self.assertRaisesRegex(story.Missing, "wanted one line .*, found 2"):
            story.one("a 1\na 2\n", r"^a (\d)$", "a")


if __name__ == "__main__":
    unittest.main()
