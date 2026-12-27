"""Tests pictures.sh and preview.sh on invented pages: `python3 evidence/site/test_pictures.py` (no virtax, no Docker).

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
import zlib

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
        for name in ("parent-2-after.png", "no-conflict.png", "machines-narrow.svg"):
            with self.subTest(name):
                made = Made(ALL, already=[name])
                self.assertEqual((made.code, made.pictures), (2, {name: b"an earlier picture"}), made.said)
                self.assertIn("is there already: nothing is replaced", made.said)

    def test_a_page_that_does_not_ask_for_its_style_sheet_is_refused(self):
        made = Made(ALL, page="<h1>A page without a style sheet</h1>")
        self.assertEqual((made.code, made.pictures), (2, {}), made.said)
        self.assertIn("does not ask for /app.css", made.said)

    @unittest.skipUnless(BROWSER, "it needs a Chromium: set CHROME")
    def test_eight_pictures_of_520_by_700_each_with_the_style_sheet_that_was_stored_beside_its_page(self):
        made = Made(ALL)
        self.assertEqual(made.code, 0, made.said)
        # These pictures of the page are not of the run, so they are stored and only copied.
        for name, stored in (("no-conflict.png", "no-conflict/no-conflict.png"), ("machines-wide.svg", "../every-machine/wide.svg"), ("machines-narrow.svg", "../every-machine/narrow.svg"),
                             ("tree.svg", "../golden-2/tree/tree.svg")):
            self.assertEqual(made.pictures.pop(name, None), (HERE / stored).read_bytes(), name)
        self.assertEqual(sorted(made.pictures), sorted(f"{name}.png" for name in ALL))
        for name, picture in made.pictures.items():
            self.assertEqual(picture[:8], b"\x89PNG\r\n\x1a\n", name)
            self.assertEqual(struct.unpack(">II", picture[16:24]), (520, 700), name)
        # The same page with another style sheet is another picture, and with the same one the same.
        self.assertNotEqual(made.pictures["pupil-3-before.png"], made.pictures["pupil-3-after.png"])
        self.assertEqual(made.pictures["pupil-3-before.png"], made.pictures["teacher-1-before.png"])


def picture(red, green, blue, side=40):
    """A square PNG of one colour."""
    def part(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    rows = (b"\0" + bytes((red, green, blue)) * side) * side
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", side, side, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b"")


def page(before, after, more=""):
    """A page with the two buttons of the front page: its ground has one colour before the update and another after."""
    return (f'<!doctype html><html><head><style>#before:checked~div{{background:{before}}}#after:checked~div{{background:{after}}}div{{height:300px}}</style></head><body>'
            f'<input type="radio" name="when" id="before" checked>\n<input type="radio" name="when" id="after">\n<div>{more}</div></body></html>')


class Previewed:
    """One call of preview.sh, as somebody would type it, on a folder with these files."""

    def __init__(self, files):
        with tempfile.TemporaryDirectory(prefix="preview-") as name:
            folder = pathlib.Path(name)
            (folder / "out").mkdir()
            for file, what in files.items():
                (folder / "out" / file).write_bytes(what if isinstance(what, bytes) else what.encode())
            done = subprocess.run([HERE / "preview.sh", folder / "out"], capture_output=True, text=True, env=os.environ | {"TMPDIR": name})
            self.code, self.said = done.returncode, done.stdout + done.stderr
            self.files = {one.name: one.read_bytes() for one in (folder / "out").iterdir()}


class Preview(unittest.TestCase):
    def test_without_the_page_or_with_a_preview_that_is_there_it_makes_none(self):
        none = Previewed({})
        self.assertEqual((none.code, none.files), (2, {}), none.said)
        self.assertIn("no page", none.said)
        there = Previewed({"index.html": page("red", "blue"), "preview.png": b"an earlier picture"})
        self.assertEqual((there.code, there.files["preview.png"]), (2, b"an earlier picture"), there.said)
        self.assertIn("is there already: nothing is replaced", there.said)

    def test_a_page_without_the_two_buttons_is_refused(self):
        made = Previewed({"index.html": "<!doctype html><html><head></head><body><h1>Another page</h1></body></html>"})
        self.assertEqual((made.code, sorted(made.files)), (2, ["index.html"]), made.said)
        self.assertIn("has not the two buttons", made.said)

    @unittest.skipUnless(BROWSER, "it needs a Chromium: set CHROME")
    def test_the_preview_is_1200_by_630_and_shows_the_page_after_the_update_with_its_pictures(self):
        shown = '<img src="one.png" width="40" height="40">'
        made = {name: Previewed(files) for name, files in {
            "red, then blue": {"index.html": page("red", "blue")}, "green, then blue": {"index.html": page("green", "blue")},
            "red, then yellow": {"index.html": page("red", "yellow")},
            "with a white picture": {"index.html": page("red", "blue", shown), "one.png": picture(255, 255, 255)},
            "with a black picture": {"index.html": page("red", "blue", shown), "one.png": picture(0, 0, 0)}}.items()}
        for name, one in made.items():
            self.assertEqual((one.code, sorted(set(one.files) - {"one.png"})), (0, ["index.html", "preview.png"]), f"{name}: {one.said}")
            self.assertEqual(one.files["preview.png"][:8], b"\x89PNG\r\n\x1a\n", name)
            self.assertEqual(struct.unpack(">II", one.files["preview.png"][16:24]), (1200, 630), name)
        # What the page shows before the update is not in the preview, and what it shows after it is.
        self.assertEqual(made["red, then blue"].files["preview.png"], made["green, then blue"].files["preview.png"])
        self.assertNotEqual(made["red, then blue"].files["preview.png"], made["red, then yellow"].files["preview.png"])
        # A picture that lies beside the page is in it.
        self.assertNotEqual(made["with a white picture"].files["preview.png"], made["with a black picture"].files["preview.png"])
        # The page itself is left as it was.
        self.assertEqual(made["red, then blue"].files["index.html"], page("red", "blue").encode())


if __name__ == "__main__":
    unittest.main()
