"""Tests demo/record/label.sh without ffmpeg: `python3 demo/record/test_label.py`.

ffmpeg and ffprobe are fakes that write down how they were started, so this says nothing about a real picture: only
what the script asks ffmpeg for (the upper 1920x1020, not scaled, the line in a strip under it in every picture, limited
range), that the fixed half of the
line can't be left out, and that it refuses another size and replaces nothing.
"""
import os
import pathlib
import subprocess
import tempfile
import unittest

LABEL = pathlib.Path(__file__).resolve().parent / "label.sh"
LINE = "A test program types and clicks."
FFPROBE = '#!/usr/bin/env bash\necho "$@" >>"$FOLDER/ffprobe.said"\n[ -z "${NO_PROBE:-}" ] || exit 1\necho "${SIZE:-1920,1200}"\n'
# It writes down its arguments and what stood in the file of the line, and makes its last argument unless it has to fail.
FFMPEG = '''#!/usr/bin/env bash
printf '%s\\n' "$@" >"$FOLDER/ffmpeg.said"
for one in "$@"; do case $one in *textfile=*) file=${one#*textfile=}; cp "${file%%:*}" "$FOLDER/line.said" ;; esac; done
echo half >"${!#}"
[ -z "${FFMPEG_FAILS:-}" ] || exit 1
echo whole >"${!#}"
'''


class Label(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory(prefix="label-")
        self.addCleanup(folder.cleanup)
        self.folder = pathlib.Path(folder.name)
        (self.folder / "bin").mkdir()
        for name, text in (("ffprobe", FFPROBE), ("ffmpeg", FFMPEG)):
            (self.folder / "bin" / name).write_text(text)
            (self.folder / "bin" / name).chmod(0o755)
        (self.folder / "font.ttf").touch()
        (self.folder / "in.mp4").write_text("the film of the tab")
        self.out = self.folder / "take.mp4"

    def label(self, *arguments, **environment):
        arguments = arguments or (self.folder / "in.mp4", self.out, "One run, 24 December 2026.")
        env = os.environ | {"PATH": f"{self.folder / 'bin'}:{os.environ['PATH']}", "FOLDER": str(self.folder), "LABEL_FONT": str(self.folder / "font.ttf")} | environment
        done = subprocess.run(["bash", LABEL, *arguments], capture_output=True, text=True, env=env, timeout=60)
        return done.returncode, done.stderr

    def asked(self):
        return (self.folder / "ffmpeg.said").read_text().splitlines()

    def refused(self, why, *arguments, **environment):
        code, said = self.label(*arguments, **environment)
        self.assertEqual(code, 2, said)
        self.assertIn(why, said)
        self.assertFalse((self.folder / "ffmpeg.said").exists(), "ffmpeg was started")

    def test_the_take_is_the_upper_part_not_scaled_with_the_line_under_it_in_every_picture(self):
        code, said = self.label()
        self.assertEqual((code, said), (0, ""))
        self.assertEqual(self.out.read_text(), "whole\n")
        asked = self.asked()
        picture = asked[asked.index("-vf") + 1]
        steps = picture.split(",")
        # The only "scale" changes the range of brightness (the tab's film is full range) and no size.
        self.assertEqual(steps[:2], ["scale=out_range=tv", "format=yuv420p"], picture)
        self.assertEqual([asked[asked.index("-color_range") + 1], asked[asked.index("-pix_fmt") + 1]], ["tv", "yuv420p"])
        # The page keeps its upper 1020 lines, and the line stands in 60 black lines of its own: it covers no word of the page.
        self.assertEqual(steps[2:4], ["crop=1920:1020:0:0", "pad=1920:1080:0:0:black"], picture)
        self.assertTrue(steps[4].startswith("drawtext="), picture)
        self.assertEqual(len(steps), 5, picture)
        self.assertIn(":y=1020+(60-text_h)/2", picture)
        self.assertNotIn("box", picture)
        # The line is there from the first picture to the last: nothing switches it on or off.
        self.assertNotIn("enable", picture)
        # ffmpeg reads the text as a pattern unless it is told not to: with a % in it, no line at all was drawn.
        self.assertIn(":expansion=none:", picture)
        self.assertEqual((self.folder / "line.said").read_text(), f"{LINE} One run, 24 December 2026.")
        self.assertIn("-xerror", asked)
        self.assertEqual(sorted(file.name for file in self.folder.glob("take*")), ["take.line", "take.mp4", "take.txt"])
        self.assertIn(f"line:    {LINE} One run, 24 December 2026.\n", (self.folder / "take.txt").read_text())

    def test_the_fixed_half_of_the_line_cannot_be_left_out_or_replaced(self):
        for rest in ("", "  "):
            with self.subTest(rest=rest):
                self.refused("REST is empty", self.folder / "in.mp4", self.out, rest)
        self.refused("usage", self.folder / "in.mp4", self.out)
        code, _ = self.label(self.folder / "in.mp4", self.out, "Somebody typed this.")
        self.assertEqual(code, 0)
        self.assertEqual((self.folder / "line.said").read_text(), f"{LINE} Somebody typed this.")

    def test_a_line_that_is_wider_than_the_picture_is_refused(self):
        # The line is centred, so one that is too long loses its beginning: "A test program" was out of the picture.
        fits = "x" * (95 - len(LINE) - 1)
        self.refused("more than 95 signs", self.folder / "in.mp4", self.out, fits + "x")
        code, said = self.label(self.folder / "in.mp4", self.out, fits)
        self.assertEqual((code, said), (0, ""))
        self.assertEqual(len((self.folder / "line.said").read_text()), 95)

    def test_a_film_of_another_size_is_refused(self):
        for size in ("1280,800", "1920,1080", "3840,2400"):
            with self.subTest(size=size):
                self.refused(f"is {size}, and the film of a tab is 1920,1200", SIZE=size)
        self.refused("can't be read", NO_PROBE="yes")
        self.refused("there is no", self.folder / "none.mp4", self.out, "One run.")

    def test_nothing_is_replaced(self):
        for there in ("take.mp4", "take.txt"):
            with self.subTest(there=there):
                (self.folder / there).write_text("an older take")
                self.refused("is there already: nothing is replaced")
                self.assertEqual((self.folder / there).read_text(), "an older take")
                (self.folder / there).unlink()

    def test_a_take_that_failed_gets_no_name_of_a_take(self):
        code, said = self.label(FFMPEG_FAILS="yes")
        self.assertEqual(code, 2, said)
        self.assertIn("the take failed", said)
        self.assertFalse(self.out.exists())
        self.assertFalse((self.folder / "take.txt").exists())

    def test_a_path_that_would_end_the_filter_is_refused(self):
        self.refused("has one of", self.folder / "in.mp4", self.folder / "take:1.mp4", "One run.")
        self.refused("REST has to be one line", self.folder / "in.mp4", self.out, "One run.\nAnd more.")
        self.refused("OUT has to end with .mp4", self.folder / "in.mp4", self.folder / "take.webm", "One run.")


if __name__ == "__main__":
    unittest.main()
