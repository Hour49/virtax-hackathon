"""Tests of count.py and draw.py: python3 evidence/every-machine/test_count.py

Each one changes a copy of the stored run, as if a file were damaged or virtax and our ledger disagreed."""
import contextlib
import io
import json
import re
import shutil
import tempfile
import unittest
from pathlib import Path

import count
import draw

NAME = count.RUN.name
FILES = (f"{NAME}.txt", f"{NAME}-ledger.json", f"{NAME}/events.json", f"{NAME}/owner.said")


class ACopy(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.run_ = Path(folder.name, NAME)
        self.run_.mkdir()
        for name in FILES:
            shutil.copy(count.RUN.parent / name, Path(folder.name, name))
        self.events = self.run_ / "events.json"
        self.ledger = Path(f"{self.run_}-ledger.json")
        self.output = Path(f"{self.run_}.txt")
        self.lines = self.events.read_text().splitlines(keepends=True)

    def says(self):
        with contextlib.redirect_stdout(io.StringIO()) as said:
            code = count.main([str(self.run_)])
        return code, said.getvalue()

    def red(self, words):
        code, said = self.says()
        self.assertEqual(code, 1, said)
        self.assertIn(words, said)

    def write(self, lines):
        self.events.write_text("".join(lines))

    def without(self, *numbers):
        self.write(line for number, line in enumerate(self.lines) if number not in numbers)

    def of(self, what):
        return [number for number, line in enumerate(self.lines) if json.loads(line)["what"] == what]

    def change_ledger(self, change):
        ledger = json.loads(self.ledger.read_text())
        change(ledger["machines"])
        self.ledger.write_text(json.dumps(ledger))

    def replace(self, path, old, new):
        said = path.read_text()
        self.assertEqual(said.count(old), 1, old)
        path.write_text(said.replace(old, new))


class TheStoredRun(ACopy):
    def test_what_it_says(self):
        code, said = self.says()
        self.assertEqual(code, 0, said)
        self.assertIn('made      101 machines, 29 before "Begin" and 72 after it, at most 16 running at once\n', said)
        self.assertIn("removed   98\n", said)
        self.assertIn("left      3: the database; the app of everyone, release-2; the version of parent-1\n", said)
        self.assertTrue(said.endswith("every count closes\n"))

    def test_the_stored_run_is_the_one_that_it_counts_by_itself(self):
        with contextlib.redirect_stdout(io.StringIO()) as said:
            self.assertEqual(count.main([]), 0)
        self.assertEqual(said.getvalue(), self.says()[1])


class TheNumbers(ACopy):
    """What the front page imports."""

    def test_they_are_those_of_the_stored_run(self):
        self.assertEqual(count.numbers(self.run_)._asdict(), {
            "made": 101, "before_begin": 29, "after_begin": 72, "most_running": 16, "removed": 98, "left": 3,
            "names": ("the database", "the app of everyone, release-2", "the version of parent-1"),
            "points": 10, "points_of_the_database": 2})

    def test_there_are_none_if_something_does_not_fit(self):
        self.change_ledger(lambda machines: machines.pop())
        with self.assertRaisesRegex(count.DoesNotFit, "our ledger doesn't"):
            count.numbers(self.run_)
        self.events.write_text("{")
        with self.assertRaises(count.CantRead):
            count.numbers(self.run_)


class TheEvents(ACopy):
    def test_each_removed_that_is_missing_is_noticed(self):
        for what in count.REMOVED:
            numbers = self.of(what)
            self.assertTrue(numbers)
            for number in numbers:
                self.without(number)
                self.assertEqual(self.says()[0], 1, f"{what}, line {number + 1}")

    def test_each_made_that_is_missing_is_noticed(self):
        for what in count.MADE:
            for number in self.of(what):
                self.without(number)
                self.assertEqual(self.says()[0], 1, f"{what}, line {number + 1}")

    def test_a_file_that_ends_early_is_noticed_wherever_it_ends(self):
        for number in range(len(self.lines)):
            self.write(self.lines[:number])
            self.assertNotEqual(self.says()[0], 0, f"only {number} lines")

    def test_a_file_that_ends_in_the_middle_of_a_line_is_not_counted(self):
        for end in (1, 2, 40):
            self.events.write_text("".join(self.lines)[:-end])
            code, said = self.says()
            self.assertEqual(code, 2, said)
            self.assertTrue(said.startswith("nothing is counted. events.json is cut off"), said)

    def test_what_happens_twice_or_out_of_order(self):
        made, removed = self.of("machine-created")[0], self.of("machine-removed")[0]
        self.write([*self.lines[:made], self.lines[made], *self.lines[made:]])
        self.red("is made a second time")
        self.write([*self.lines[:removed], self.lines[removed], *self.lines[removed:]])
        self.red("which isn't there")
        self.write([self.lines[1], self.lines[0], *self.lines[2:]])
        self.red("comes after")

    def test_a_machine_that_is_removed_while_it_runs(self):
        machine = json.loads(self.lines[self.of("machine-removed")[0]])["machine"]
        stops = [number for number in self.of("machine-phase") if json.loads(self.lines[number])["machine"] == machine]
        self.without(stops[-1])
        self.red("is removed while it runs")

    def test_a_start_that_is_missing(self):
        self.without(self.of("machine-phase")[0])
        self.assertEqual(self.says()[0], 1)
        machine = json.loads(self.lines[self.of("machine-removed")[0]])["machine"]
        self.without(next(number for number in self.of("machine-phase") if json.loads(self.lines[number])["machine"] == machine))
        self.red("was stopped, and now it comes from running")

    def test_a_machine_that_never_ran(self):
        self.without(len(self.lines) - 1)
        self.red("nothing says that it ever ran")

    def test_a_machine_that_is_left_and_does_not_run(self):
        last = json.loads(self.lines[-1])
        stops = {**last, "at": last["at"] + 1, "from": "running", "to": "stopped"}
        self.write([*self.lines, json.dumps(stops) + "\n"])
        self.red("at the end 3 machines are there, and 2 run")

    def test_an_event_that_it_does_not_know(self):
        self.write([*self.lines, '{"at":99999,"time":"2026-12-25T00:57:36.000000000Z","what":"machine-moved"}\n'])
        code, said = self.says()
        self.assertEqual(code, 2, said)
        self.assertIn("doesn't know: machine-moved", said)

    def a_test_world(self):
        """A machine that was made and removed between the two lists of the run, and that no point was taken of."""
        found = count.count(self.run_)
        lives = found.lives["machine"].items()
        return next((life.made, name) for name, life in lives
                    if life.made >= found.begin and life.removed and name not in found.point_of.values())

    def test_a_point_with_two_disks_under_one_number_is_not_guessed(self):
        """One look of virtax can take in a point and somebody else's disk. Then nobody can say which is the point's."""
        point = json.loads(self.lines[self.of("point-captured")[0]])
        other = next(number for number in self.of("disk-created") if json.loads(self.lines[number])["at"] > point["at"])
        line = {**json.loads(self.lines[other]), "at": point["at"]}
        self.without(other)
        lines = self.events.read_text().splitlines(keepends=True)
        self.write([*lines[: self.of("point-captured")[0] + 1], json.dumps(line) + "\n", *lines[self.of("point-captured")[0] + 1 :]])
        code, said = self.says()
        self.assertEqual(code, 2, said)
        self.assertIn(f"number {point['at']} has 1 points and 2 disks", said)

    def test_a_machine_that_is_missing_with_all_its_lines(self):
        _, machine = self.a_test_world()
        self.write(line for line in self.lines if machine not in line)
        self.red("100 machines were made and 101 disks for them")

    def test_a_machine_that_is_missing_with_its_disk_too_is_not_noticed(self):
        """Not a rule, but the limit that README.md names: then it counts one machine less, and all else closes."""
        made, machine = self.a_test_world()
        disks = [json.loads(self.lines[number])["disk"] for number in self.of("disk-created") if number < made]
        self.write(line for line in self.lines if machine not in line and disks[-1] not in line)
        code, said = self.says()
        self.assertEqual(code, 0, said)
        self.assertIn("made      100 machines", said)


class TheLedger(ACopy):
    def test_a_machine_that_only_virtax_has(self):
        self.change_ledger(lambda machines: machines.pop())
        self.red("virtax still has this machine, and our ledger doesn't")

    def test_a_machine_that_only_the_ledger_has(self):
        self.change_ledger(lambda machines: machines.append({**machines[0], "id": "mch_other"}))
        self.red("mch_other: our ledger has this machine, and virtax made none or removed it")

    def test_the_disk_and_the_network_of_a_machine(self):
        for kind in ("disk", "network"):
            with self.subTest(kind):
                self.setUp()
                self.change_ledger(lambda machines, kind=kind: machines[0].update({kind: "other"}))
                self.red(f"other: our ledger has this {kind}")

    def test_a_ledger_that_is_cut_off(self):
        self.ledger.write_text(self.ledger.read_text()[:-20])
        code, said = self.says()
        self.assertEqual(code, 2, said)
        self.assertIn("ledger.json", said)


class TheListsOfTheRun(ACopy):
    """The run asked virtax for its lists at two moments. They don't come from the events."""

    def test_another_count_before_the_update(self):
        self.replace(self.output, "networks, points: 4 4 4 3\n", "networks, points: 5 4 4 3\n")
        self.red('at "Begin" the events leave (4, 4, 4, 3)')

    def test_another_count_at_the_end(self):
        self.replace(self.output, "somebody needs: wanted and got '3 3 3 3'", "somebody needs: wanted and got '3 3 3 4'")
        self.red("at the end the events leave (3, 3, 3, 3)")

    def test_a_begin_that_a_wrong_clock_moves(self):
        """The click has the time of another clock than the events. Whatever it says, no other split is counted as right."""
        said = self.run_ / "owner.said"
        before = said.read_text()
        pressed = count.BEGIN.search(before)[1]
        codes = set()
        for tenths in range(-450, 151, 5):
            said.write_text(before.replace(f"{pressed} ", f"{int(pressed) + tenths * 100} "))
            found = count.count(self.run_)
            codes.add(bool(found.wrong))
            if not found.wrong:
                self.assertEqual(count.in_numbers(found).before_begin, 29, f"{tenths / 10} s")
        self.assertEqual(codes, {True, False})

    def test_no_point_of_the_live_database(self):
        database = json.loads(self.ledger.read_text())["machines"][0]["id"]
        points = [json.loads(line) for line in self.lines if '"point-captured"' in line and database in line]
        self.assertEqual(len(points), 2)
        disks = [event["disk"] for event in map(json.loads, self.lines) if event["at"] in {p["at"] for p in points} and "disk" in event]
        gone = {point["point"] for point in points} | set(disks)
        self.write(line for line in self.lines if not any(name in line for name in gone))
        self.red("there is no point of the live database, so no update began")

    def test_no_count_and_no_begin(self):
        self.replace(self.run_ / "owner.said", "POST /updates/begin:", "POST /updates:")
        self.assertEqual(self.says()[0], 2)
        self.setUp()
        self.replace(self.output, "rule 4: virtax has the machines", "rule 4: somebody has the machines")
        self.assertEqual(self.says()[0], 2)


class ThePictures(ACopy):
    def test_the_stored_ones_are_what_the_script_draws(self):
        """Red? Run draw.py, and look at both pictures before you commit them."""
        for name, drawn in draw.pictures().items():
            self.assertEqual(Path(draw.__file__).with_name(name).read_text(encoding="utf-8"), drawn, name)

    def test_each_machine_is_one_line(self):
        for name, drawn in draw.pictures(self.run_).items():
            gone = re.search(r'class="gone" [^>]* d="([^"]*)"', drawn)[1]
            self.assertEqual(gone.count("M"), 98, name)
            self.assertEqual(drawn.count('<path class="left"'), 3, name)
            self.assertEqual(re.findall(r">([^<>]+)</text>", drawn), ["Begin", "the database", "the new main app", "one person's version"], name)

    def test_nothing_is_drawn_if_something_does_not_fit(self):
        self.without(self.of("machine-removed")[0])
        with self.assertRaises(count.DoesNotFit):
            draw.pictures(self.run_)


if __name__ == "__main__":
    unittest.main()
