"""Tests the README's pictures: `python3 docs/pictures/test_draw.py`. It needs only Python.

It says that the stored pictures are what draw.py draws from the stored run, that what they say about that run is in
the run's own files, and that GitHub can show them. It says nothing about how they look: somebody has to look."""
import json
import pathlib
import re
import shutil
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import draw  # noqa: E402


class ThePictures(unittest.TestCase):
    def test_each_stored_picture_is_what_draw_writes_now(self):
        for name, make in draw.PICTURES.items():
            with self.subTest(name):
                self.assertEqual((HERE / name).read_text(encoding="utf-8"), make().svg())

    def test_the_readme_shows_each_picture_and_no_other_of_this_folder(self):
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        self.assertEqual(sorted(re.findall(r"\]\(docs/pictures/([\w-]+\.svg)\)", readme)), sorted(draw.PICTURES))

    def test_a_picture_needs_nothing_from_outside_and_has_its_words_for_a_screen_reader(self):
        # GitHub shows a picture of a README as an image: no font, no script and no other file is loaded for it.
        for name, make in draw.PICTURES.items():
            svg = make().svg()
            with self.subTest(name):
                self.assertNotRegex(svg, r"<text|<script|<image|<style|@font-face|font-family")
                self.assertEqual([link for link in re.findall(r'href="([^"]*)"', svg) if not link.startswith("#")], [])
                self.assertEqual([link for link in re.findall(r"url\(([^)]*)\)", svg) if not link.startswith("#")], [])
                self.assertRegex(svg, r'<title id="title">[^<]{20,}</title>')
                says = re.search(r'<desc id="says">([^<]+)</desc>', svg).group(1)
                self.assertGreater(len(says.split()), 40)
                # every letter that is used is there once
                used = set(re.findall(r'<use href="#([^"]+)"', svg))
                self.assertEqual(sorted(used), sorted(re.findall(r'<path id="([^"]+)"', svg)))

    def test_a_text_without_letters_is_named(self):
        sheet = draw.Sheet(10, 10, "a title", "words")
        with self.assertRaises(SystemExit) as refused:
            sheet.words(0, 0, "a text that no picture has", 10)
        self.assertIn("a text that no picture has", str(refused.exception))
        self.assertIn("letters.py", str(refused.exception))


class TheUpdate(unittest.TestCase):
    """What the update's picture says about its run, against the run's own files."""

    def setUp(self):
        self.output = (ROOT / (draw.RUN + ".txt")).read_text(encoding="utf-8")
        self.says = re.search(r'<desc id="says">([^<]+)</desc>', draw.update().svg()).group(1)

    def test_the_run_passed_on_virtax_on_the_day_that_the_picture_names(self):
        self.assertIn("date:     2026-12-25T", self.output)
        self.assertRegex(self.output, r"(?m)^virtax:   vx \d")
        self.assertRegex(self.output, r"(?m)^\d+ checks, 0 failed")
        self.assertIn("all checks passed", self.output)
        self.assertIn("25 December 2026", self.says)

    def test_each_wish_ended_as_the_picture_says(self):
        row = next(json.loads(line) for line in self.output.splitlines() if line.startswith('{"id":') and '"versions"' in line)
        for whose, wish, failed, came, _, words in draw.ENDS:
            last = row["versions"][wish]["tries"]["last"]["built"]
            with self.subTest(wish):
                # a try that did not pass comes before the one that did, and a wish that stayed behind passed none
                self.assertEqual(row["versions"][wish]["tries"]["number"], failed + 1 if came else failed)
                self.assertEqual(last["found"].get("comparison") in ("passed", "looks_different"), came)
                if "merged" in words:
                    self.assertEqual((last["how"], last["owner"]), ("carried_over", None))
                elif "written again" in words:
                    self.assertEqual((last["how"], last["owner"]["is_fine"]), ("rebuilt", True))
                else:
                    self.assertIn("old version", words)
                    self.assertEqual(row["versions"][wish]["old_version"]["safety"], "safe")
                # whose wish it is: the ledger's author of that version
                self.assertIn(f"ok  {wish}: did it come along: wanted and got '{'yes' if came else 'no'}'", self.output)
        self.assertEqual(sorted(wish for _, wish, *_ in draw.ENDS), sorted(row["versions"]))

    def test_the_band_is_every_machine_of_the_ledger_and_the_ledger_is_not_touched(self):
        ledger = ROOT / (draw.RUN + ".ledger")
        before = ledger.read_bytes()
        found = draw.machines_of(ROOT)
        self.assertEqual(ledger.read_bytes(), before)
        self.assertEqual(sorted(path.name for path in ledger.parent.glob(ledger.name + "*")), [ledger.name])
        made, running = len(found), sum(1 for *_, runs in found if runs)
        self.assertGreater(made, 100)
        self.assertIn(f"{made} were made, {made - running} removed again, and {running} still ran at the end", self.says)
        # what the run's output says was left at its end: the machines of the ledger
        self.assertIn(f"machines, disks, networks, points: {running} ", self.output.split("== what people see")[1])
        svg = draw.update().svg()
        marks = len(re.findall(r'stroke-width="2"/>', svg))
        self.assertEqual(marks - 3, made)  # and three in the key
        # each person's colour is on a machine of theirs that still runs
        self.assertEqual({whose for kind, whose, runs in found if runs}, {"database", "everyone", "mira", "iona", "cai", "elia"})

    def test_a_ledger_with_one_machine_less_gives_another_picture(self):
        import sqlite3

        with tempfile.TemporaryDirectory(prefix="pictures-") as folder:
            copy = pathlib.Path(folder) / (draw.RUN + ".ledger")
            copy.parent.mkdir(parents=True)
            shutil.copyfile(ROOT / (draw.RUN + ".ledger"), copy)
            ledger = sqlite3.connect(copy)
            ledger.execute("delete from machines where place = (select max(place) from machines)")
            ledger.commit()
            ledger.close()
            self.assertEqual(len(draw.machines_of(pathlib.Path(folder))), len(draw.machines_of(ROOT)) - 1)
            self.assertNotEqual(draw.update(pathlib.Path(folder)).svg(), draw.update().svg())


class TheRequest(unittest.TestCase):
    def test_the_hostile_version_got_nothing_in_as_many_runs_as_the_picture_says(self):
        says = re.search(r'<desc id="says">([^<]+)</desc>', draw.request().svg()).group(1)
        self.assertIn("51 of 51 checks, in each of two runs on 24 December 2026", says)
        # The picture is about that day. A later run is told in the README (evidence/check-readme).
        runs = sorted((ROOT / "evidence/golden-3/results").glob("golden-3-2026-12-24-*[0-9].txt"))
        self.assertEqual(len(runs), 2)
        for path in runs:
            with self.subTest(path.name):
                self.assertRegex(path.read_text(encoding="utf-8"), r"(?m)^51 checks, 0 failed$")
        self.assertIn("It tries six ways to get data that isn't theirs", (ROOT / "evidence/golden-3/README.md").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
