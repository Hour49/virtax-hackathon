"""Tests evidence/film/draw without a browser: `python3 evidence/film/test_draw.py`.

The browser is a stand-in that writes a stored picture where it is told to. So this says nothing about what the
drawing looks like: only which pages the browser is given, and what the script refuses.
"""
import pathlib
import shutil
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
COUNTS = "golden-2/results/golden-2-2026-12-24-173307-counts.txt"
BROWSER = """#!/usr/bin/env bash
echo "$*" >>"$CALLS"
for word; do case $word in --screenshot=*) cp "$STORED" "${word#--screenshot=}" ;; esac; done
"""


class TheDrawing(unittest.TestCase):
    def setUp(self):
        self.tree = pathlib.Path(tempfile.mkdtemp(prefix="film-draw-"))
        self.addCleanup(shutil.rmtree, self.tree, True)
        film = self.tree / "evidence/film"
        film.mkdir(parents=True)
        for name in ("draw", "five-copies.html", "five-copies.png"):
            shutil.copy2(HERE / name, film / name)
        (self.tree / "evidence" / COUNTS).parent.mkdir(parents=True)
        shutil.copy2(HERE.parent / COUNTS, self.tree / "evidence" / COUNTS)
        self.film, self.calls = film, self.tree / "calls"
        browser = self.tree / "browser"
        browser.write_text(BROWSER)
        browser.chmod(0o755)
        self.env = {"PATH": "/usr/bin:/bin", "HOME": str(self.tree), "CHROME": str(browser), "CALLS": str(self.calls), "STORED": str(film / "five-copies.png")}

    def draw(self, out):
        return subprocess.run([self.film / "draw", out], env=self.env, capture_output=True, text=True, timeout=60)

    def test_four_pictures_and_the_second_pair_says_change_where_the_page_says_wish(self):
        out = self.tree / "out"
        done = self.draw(out)
        self.assertEqual(done.returncode, 0, done.stderr)
        names = ["five-copies", "five-copies-red", "five-copies-change", "five-copies-change-red"]
        self.assertEqual(done.stdout.split(), [f"{out}/{name}.png" for name in names])
        pages = {name: (out / f"{name}.html").read_text() for name in names}
        self.assertEqual([(page.count("+ WISH"), page.count("+ CHANGE")) for page in pages.values()], [(2, 0), (2, 0), (0, 2), (0, 2)])
        self.assertEqual(['<body class="red">' in page for page in pages.values()], [False, True, False, True])
        self.assertEqual(['<body class="">' in page for page in pages.values()], [True, False, True, False])
        # Nothing but the two words differs between a page and its twin.
        self.assertEqual(pages["five-copies-change"].replace("+ CHANGE", "+ WISH"), pages["five-copies"])
        self.assertEqual(len(self.calls.read_text().splitlines()), 4)

    def test_a_page_whose_counts_are_not_the_runs_is_refused_before_the_browser(self):
        page = self.film / "five-copies.html"
        text = page.read_text()
        self.assertEqual(text.count('class="count">2<'), 1)
        page.write_text(text.replace('class="count">2<', 'class="count">1<'))
        done = self.draw(self.tree / "out")
        self.assertEqual(done.returncode, 1, done.stderr)
        self.assertIn("draw: the page counts '1 1 1 1 1' and run 11 stored '1 1 1 1 2'", done.stderr)
        self.assertFalse(self.calls.exists())
        self.assertFalse((self.tree / "out").exists())

    def refused_before_the_browser(self, sentence):
        done = self.draw(self.tree / "out")
        self.assertEqual(done.returncode, 1, done.stderr)
        self.assertIn(sentence, done.stderr)
        self.assertFalse(self.calls.exists())
        self.assertFalse((self.tree / "out").exists())

    def test_a_counts_file_without_the_line_is_refused_with_a_sentence(self):
        (self.tree / "evidence" / COUNTS).write_text("posts.create 1 1 1 1 1\n")
        self.refused_before_the_browser("draw: the page counts '1 1 1 1 2' and run 11 stored ''")

    def test_a_page_without_counts_is_refused_with_a_sentence(self):
        page = self.film / "five-copies.html"
        text = page.read_text()
        self.assertEqual(text.count('class="count">'), 5)
        page.write_text(text.replace('class="count">', 'class="number">'))
        self.refused_before_the_browser("draw: the page counts '' and run 11 stored '1 1 1 1 2'")

    def test_a_page_with_another_word_on_its_two_windows_is_refused_before_the_browser(self):
        # Else `sed` finds nothing, and the pictures "change" come out with the page's own word.
        page = self.film / "five-copies.html"
        text = page.read_text()
        self.assertEqual(text.count("+ WISH"), 2)
        page.write_text(text.replace("+ WISH", "+ THING"))
        self.refused_before_the_browser("draw: the page has not its two '+ WISH' and its one STATE")

    def test_a_page_without_the_word_that_turns_it_red_is_refused_before_the_browser(self):
        page = self.film / "five-copies.html"
        text = page.read_text()
        self.assertEqual(text.count('class="STATE"'), 1)
        page.write_text(text.replace('class="STATE"', 'class=""'))
        self.refused_before_the_browser("draw: the page has not its two '+ WISH' and its one STATE")

    def test_a_folder_that_is_there_is_refused_and_nothing_in_it_is_replaced(self):
        out = self.tree / "out"
        out.mkdir()
        (out / "five-copies.png").write_text("an older picture")
        done = self.draw(out)
        self.assertEqual(done.returncode, 2, done.stderr)
        self.assertIn("is there already: nothing is replaced", done.stderr)
        self.assertEqual((out / "five-copies.png").read_text(), "an older picture")
        self.assertFalse(self.calls.exists())

    def test_a_picture_of_another_size_is_refused(self):
        self.env["STORED"] = str(self.film / "five-copies.html")
        done = self.draw(self.tree / "out")
        self.assertEqual(done.returncode, 1, done.stderr)
        self.assertIn("draw: five-copies.png is", done.stderr)
        self.assertIn("and not 1920 1080", done.stderr)


if __name__ == "__main__":
    unittest.main()
