"""The numbers on the drawings come from the raw files, and files that say something else give no drawing."""
import importlib.util
import json
import shutil
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path
from unittest import mock

SPEC = importlib.util.spec_from_file_location("draw", Path(__file__).with_name("draw.py"))
draw = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(draw)
FILES = ("postgres-free.json", "postgres-single.json", "postgres-gate.json", "again/g1-run2.json")


class Draw(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.repo = Path(folder.name)
        for name in FILES:
            to = self.repo / draw.RAW / name
            to.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(draw.REPO / draw.RAW / name, to)

    def change(self, name, how):
        file = self.repo / draw.RAW / name
        said = json.loads(file.read_text())
        how(said)
        file.write_text(json.dumps(said))

    def words(self, name):
        return draw.page(draw.DRAWINGS[name], 3, draw.numbers(self.repo))

    def refused(self, why):
        """The whole command, with a browser that would make every picture."""
        out = self.repo / "out"
        with mock.patch.object(draw, "REPO", self.repo), mock.patch.object(draw, "browser", return_value="true"), mock.patch.object(draw.subprocess, "run") as run:
            with self.assertRaisesRegex(SystemExit, why):
                draw.main(out)
        run.assert_not_called()
        self.assertFalse(out.exists())

    def test_the_stored_files_give_the_numbers_of_the_film(self):
        self.assertIn("sent up to 127 ms", self.words("1-snapshot"))
        self.assertIn("Locked: 60 of 60 copies.", self.words("2-lock"))
        self.assertIn("Told apart: 20 of 20 times.", self.words("3-address"))

    def test_another_number_in_the_file_is_another_number_on_the_drawing(self):
        self.change("postgres-single.json", lambda said: said["result"]["newest save in a copy, ms after the capture call returned"].update(highest=140.2))
        self.assertIn("sent up to 140 ms", self.words("1-snapshot"))

    def test_one_wrong_verdict_makes_nothing(self):
        self.change("again/g1-run2.json", lambda said: said["address used again"][3].update(verdict="wrong"))
        self.refused("not told apart")

    def test_a_copy_that_was_not_locked_makes_nothing(self):
        self.change("postgres-gate.json", lambda said: said["result"].update({"copies: the gate can be closed a second later": {"False": 19, "True": 1}}))
        self.refused("not locked")

    def test_a_save_from_after_ready_makes_nothing(self):
        self.change("postgres-single.json", lambda said: said["result"].update({"saves sent after the point was ready, in the copies": {"0": 9, "1": 1}}))
        self.refused("after 'ready'")

    def test_each_step_says_that_it_is_a_drawing_and_where_it_comes_from(self):
        count = draw.numbers(self.repo)
        for name, drawing in draw.DRAWINGS.items():
            for step in (1, 2, 3):
                with self.subTest(name=name, step=step):
                    said = draw.page(drawing, step, count)
                    for words in (">drawing</text>", draw.RAW, "virtax 0.1.19, stand-in app, in a VM on a desktop PC"):
                        self.assertIn(words, said)
        self.assertIn("not to scale", self.words("1-snapshot"))
        self.assertIn("We held a lock on purpose", self.words("2-lock"))
        for step in (2, 3):
            said = " ".join(ET.fromstring(draw.page(draw.DRAWINGS["3-address"], step, count).partition("<body>")[2].partition("</body>")[0]).itertext())
            self.assertIn("our test asked for the same address each time", said)

    def lowest(self, element, down=0):
        """The lowest line that a text, a box or a circle in it reaches."""
        down += int((element.get("transform") or "translate(0 0)").split()[1].rstrip(")"))
        number = lambda name: float(element.get(name) or 0)
        own = {"text": number("y"), "rect": number("y") + number("height"), "circle": number("cy") + number("r")}.get(element.tag, 0)
        return max([own + down, *(self.lowest(child, down) for child in element)])

    def test_the_lower_130_lines_stay_empty_for_the_subtitles(self):
        count = draw.numbers(self.repo)
        for name, drawing in draw.DRAWINGS.items():
            with self.subTest(name=name):
                said = draw.page(drawing, 3, count)
                self.assertLess(self.lowest(ET.fromstring(said[said.index("<svg"):said.index("</body>")])), 940)


if __name__ == "__main__":
    unittest.main()
