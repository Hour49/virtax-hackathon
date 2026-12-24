"""Tests pictures.sh on invented pages: `python3 evidence/site/test_pictures.py` (no virtax, no Docker).

No run stores the pages yet, so the pages here are made up: a few words and a style sheet of one colour. The test
that takes pictures needs a Chromium without a window, and is skipped where there is none. The refusals need nothing.
"""
import glob
import os
import pathlib
import struct
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
PEOPLE = ("pupil-3", "teacher-1", "parent-2", "teacher-2")
found = sorted(glob.glob(os.path.expanduser("~/.cache/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-linux64/chrome-headless-shell")))
BROWSER = os.environ.get("CHROME") or (found[-1] if found else None)


class Made:
    """One call, as somebody would type it. `pages` gives the colour of each stored page; `without` is left out."""

    def __init__(self, pages, without=(), already=(), page='<link rel="stylesheet" href="/app.css?v=3"><h1>A page</h1>'):
        with tempfile.TemporaryDirectory(prefix="pictures-") as name:
            folder = pathlib.Path(name)
            (folder / "shown").mkdir()
            for stored, colour in pages.items():
                (folder / "shown" / f"{stored}.html").write_text(page)
                (folder / "shown" / f"{stored}.css").write_text(f"html {{ background: {colour}; }}")
            for file in without:
                (folder / "shown" / file).unlink()
            for file in already:
                (folder / "out").mkdir(exist_ok=True)
                (folder / "out" / file).write_text("an earlier picture")
            done = subprocess.run([HERE / "pictures.sh", folder / "shown", folder / "out"], capture_output=True, text=True,
                                  env=os.environ | {"TMPDIR": name})
            self.code, self.said = done.returncode, done.stdout + done.stderr
            self.pictures = {one.name: one.read_bytes() for one in (folder / "out").glob("*")} if (folder / "out").exists() else {}


ALL = {f"{person}-{when}": "rgb(200, 30, 30)" if when == "before" else "rgb(30, 30, 200)" for person in PEOPLE for when in ("before", "after")}


class Pictures(unittest.TestCase):
    def test_without_one_stored_file_it_makes_no_picture_at_all(self):
        for file in ("pupil-3-before.html", "teacher-2-after.css"):
            with self.subTest(file):
                made = Made(ALL, without=[file])
                self.assertEqual((made.code, made.pictures), (2, {}), made.said)
                self.assertIn(f"the run stored no {file}", made.said)

    def test_it_replaces_no_picture_that_is_there(self):
        made = Made(ALL, already=["parent-2-after.png"])
        self.assertEqual((made.code, made.pictures), (2, {"parent-2-after.png": b"an earlier picture"}), made.said)
        self.assertIn("is there already: nothing is replaced", made.said)

    def test_a_page_that_does_not_ask_for_its_style_sheet_is_refused(self):
        made = Made(ALL, page="<h1>A page without a style sheet</h1>")
        self.assertEqual((made.code, made.pictures), (2, {}), made.said)
        self.assertIn("does not ask for /app.css", made.said)

    @unittest.skipUnless(BROWSER, "it needs a Chromium: set CHROME")
    def test_eight_pictures_of_520_by_700_each_with_the_style_sheet_that_was_stored_beside_its_page(self):
        made = Made(ALL)
        self.assertEqual(made.code, 0, made.said)
        self.assertEqual(sorted(made.pictures), sorted(f"{name}.png" for name in ALL))
        for name, picture in made.pictures.items():
            self.assertEqual(picture[:8], b"\x89PNG\r\n\x1a\n", name)
            self.assertEqual(struct.unpack(">II", picture[16:24]), (520, 700), name)
        # The same page with another style sheet is another picture, and with the same one the same.
        self.assertNotEqual(made.pictures["pupil-3-before.png"], made.pictures["pupil-3-after.png"])
        self.assertEqual(made.pictures["pupil-3-before.png"], made.pictures["teacher-1-before.png"])


if __name__ == "__main__":
    unittest.main()
