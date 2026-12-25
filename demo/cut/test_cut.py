"""Tests cut.py with stand-ins for ffmpeg and ffprobe: `python3 demo/cut/test_cut.py`. So this says what the cut is asked
to make and what it refuses, and nothing about what a picture looks like."""
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
# The stand-in writes its words down and makes the file that is named last. ffprobe says how long a film is.
FFMPEG = '#!/bin/sh\nprintf "%s\\n" "$*" >>"$LOG"\nfor last; do :; done\n: >"$last"\nexit "${FFMPEG_ENDS:-0}"\n'
FFPROBE = '#!/bin/sh\necho "${SECONDS_OF_IT:-30}"\n'
PICTURE = "evidence/film/run-11-tree.png"  # a file of this repository


class Cut(unittest.TestCase):
    def setUp(self):
        self.folder = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory(prefix="cut-")))
        (self.folder / "bin").mkdir()
        (self.folder / "takes").mkdir()
        (self.folder / "takes/one.mp4").write_text("a take")
        for name, text in (("ffmpeg", FFMPEG), ("ffprobe", FFPROBE)):
            (self.folder / "bin" / name).write_text(text)
            (self.folder / "bin" / name).chmod(0o755)

    def cut(self, text, *more, **env):
        (self.folder / "list.txt").write_text(text)
        log = self.folder / "log"
        done = subprocess.run([sys.executable, "-B", HERE / "cut.py", self.folder / "list.txt", self.folder / "out", "--takes", self.folder / "takes", *more],
                              capture_output=True, text=True, env=os.environ | {"PATH": f"{self.folder / 'bin'}:{os.environ['PATH']}", "LOG": str(log)} | env)
        return done, log.read_text().splitlines() if log.exists() else []

    def test_what_the_list_gets_wrong_makes_nothing(self):
        for name, text, says in (
                ("a gap", f"shot 0:00 0:05 a\npicture {PICTURE}\nshot 0:06 0:09 b\npicture {PICTURE}\n", "begins at 6 s, and the one before it ends at 5 s"),
                ("not from 0:00", f"shot 0:02 0:05 a\npicture {PICTURE}\n", "begins at 2 s"),
                ("over 178 seconds, though under three minutes", f"shot 0:00 2:58.5 a\npicture {PICTURE}\n", "it may have 178 s at most"),
                ("no source", "shot 0:00 0:05 a\nshot 0:05 0:09 b\nmissing it\n", "the shot a has no take, picture or missing"),
                ("two sources", f"shot 0:00 0:05 a\npicture {PICTURE}\nmissing it\n", "line 3: the shot a has a source already"),
                ("a line that leaves its row", f"shot 0:00 0:05 a\npicture {PICTURE}\nline 3 7 strip words\n", "and the shot has 5 s: words"),
                ("a line too long for the strip", f"shot 0:00 0:05 a\npicture {PICTURE}\nline 0 5 strip {'m' * 96}\n", "a line of 96 signs does not fit the strip, which holds 95"),
                ("a line too long for its box", f"shot 0:00 0:05 a\npicture {PICTURE}\nline 0 5 box 10 10 196 short|{'m' * 11}\n", "a line of 11 signs does not fit a box of this width, which holds 10"),
                ("a take with more than half of its lines left out", "shot 0:00 0:05 a\ntake takes/one.mp4 top=541\n", "at most 540 lines are left out"),
                ("a line at the top of a take that keeps its top", "shot 0:00 0:05 a\ntake takes/one.mp4 3\nline 0 5 top words\n", "would cover its picture"),
                ("a line at the top of a picture", f"shot 0:00 0:05 a\npicture {PICTURE}\nline 0 5 top words\n", "would cover its picture"),
                ("three lines at the top", "shot 0:00 0:05 a\ntake takes/one.mp4 top=96\nline 0 5 top one|two|three\n", "the top holds two lines"),
                ("a line too long for the top", f"shot 0:00 0:05 a\ntake takes/one.mp4 top=96\nline 0 5 top {'m' * 118}\n", "a line of 118 signs does not fit the top, which holds 117"),
                ("a word that it does not know", f"shot 0:00 0:05 a\nfilm {PICTURE}\n", "line 2: it begins with film"),
                ("no shot", "# nothing\n", "the list has no shot")):
            with self.subTest(name):
                done, asked = self.cut(text)
                self.assertEqual(done.returncode, 2, done.stderr)
                self.assertIn(says, done.stderr)
                self.assertEqual((asked, (self.folder / "out").exists()), ([], False))

    def test_takes_pictures_and_cards_become_parts_in_their_order_and_one_film(self):
        done, asked = self.cut(f"# a note\nshot 0:00 0:05 first\npicture {PICTURE}\nshot 0:05 0:15 second\ntake takes/one.mp4 2.5\n"
                               "shot 0:15 0:20 third\nmissing the end card\n")
        self.assertEqual(done.returncode, 0, done.stderr)
        parts = [line for line in asked if line.endswith(("-first.mp4", "-second.mp4", "-third.mp4"))]
        self.assertEqual([line.rsplit(" ", 1)[1] for line in parts], ["01-first.mp4", "02-second.mp4", "03-third.mp4"])
        self.assertIn(f"-loop 1 -framerate 30 -t 5 -i {HERE.parents[1] / PICTURE}", parts[0])
        self.assertIn(f"-ss 2.5 -t 10 -i {self.folder / 'takes/one.mp4'}", parts[1])
        self.assertIn("color=c=0x4a4a4a", parts[2])
        self.assertEqual((self.folder / "out/parts/03-third.card").read_text(), "third\nNOT MADE YET: the end card")
        self.assertEqual((self.folder / "out/parts/all.txt").read_text(), "file '01-first.mp4'\nfile '02-second.mp4'\nfile '03-third.mp4'\n")
        self.assertEqual(sorted(one.name for one in (self.folder / "out/stills").iterdir()), ["01-first.png", "02-second.png", "03-third.png"])
        notes = (self.folder / "out/cut.txt").read_text()
        self.assertIn("rough.mp4: 30.00 s, 3 rows, 1 of them grey cards", notes)

    def test_a_file_that_is_not_there_gets_a_grey_card_with_its_name_and_the_notes_say_missing(self):
        done, asked = self.cut("shot 0:00 0:05 gone\ntake takes/no-such.mp4\n")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("color=c=0x4a4a4a", asked[0])
        self.assertEqual((self.folder / "out/parts/01-gone.card").read_text(), "gone\nMISSING: takes/no-such.mp4")
        self.assertIn("gone: a grey card, MISSING: takes/no-such.mp4", (self.folder / "out/cut.txt").read_text())

    def test_a_line_is_on_the_screen_for_its_seconds_in_the_strip_or_in_its_box(self):
        done, asked = self.cut("shot 0:00 0:21 it\ntake takes/one.mp4\nline 0 21 strip 15 of 31: a script, 100 %\nline 17 21 box 667 606 564 Without virtax,|on a fake.\n")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("drawbox=x=0:y=1020:w=1920:h=60:color=black:t=fill:enable='between(t,0,21)'", asked[0])
        self.assertIn("drawbox=x=667:y=606:w=564:h=112:color=0x101214:t=fill:enable='between(t,17,21)'", asked[0])
        # The words go by a file, so no sign in them is a command to ffmpeg.
        self.assertEqual((self.folder / "out/parts/01-it.line0").read_text(), "15 of 31: a script, 100 %")
        self.assertEqual((self.folder / "out/parts/01-it.line1").read_text(), "Without virtax,\non a fake.")
        self.assertNotIn("100 %", asked[0])

    def test_a_take_without_its_top_is_cut_off_there_and_a_line_of_ours_stands_in_the_dark_band(self):
        done, asked = self.cut("shot 0:00 0:05 it\ntake takes/one.mp4 7 top=96\nline 0 5 top Who it is.|What is shown, 100 %\n")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn(f"-ss 7 -t 5 -i {self.folder / 'takes/one.mp4'}", asked[0])
        # Cut off and moved back to where it stood: nothing is drawn over the take, and what is left is not scaled.
        self.assertIn("-vf crop=iw:ih-96:0:96,pad=iw:ih+96:0:96:color=0x141412,fps=30,", asked[0])
        self.assertNotIn("drawbox", asked[0])
        self.assertIn("line_spacing=8:x=18:y=14:enable='between(t,0,5)'", asked[0])
        self.assertEqual((self.folder / "out/parts/01-it.line0").read_text(), "Who it is.\nWhat is shown, 100 %")
        notes = (self.folder / "out/cut.txt").read_text()
        self.assertIn("from its second 7, sha256", notes)
        self.assertIn(", without its upper 96 lines", notes)
        self.assertIn("at the top: Who it is.|What is shown", notes)

    def test_a_take_that_is_shorter_than_its_row_keeps_its_last_picture_and_the_notes_say_so(self):
        done, asked = self.cut("shot 0:00 0:21 short\ntake takes/one.mp4\n", SECONDS_OF_IT="18.5")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("tpad=stop_mode=clone", asked[0])
        self.assertIn("ITS LAST PICTURE HELD FOR 2.5 s", (self.folder / "out/cut.txt").read_text())

    def test_a_line_as_long_as_its_place_holds_is_taken(self):
        done, _ = self.cut(f"shot 0:00 0:05 a\npicture {PICTURE}\nline 0 5 strip {'m' * 95}\nline 0 5 box 10 10 196 {'m' * 10}|short\n")
        self.assertEqual(done.returncode, 0, done.stderr)

    def test_an_ffmpeg_that_fails_ends_the_cut_and_no_film_gets_its_name(self):
        done, asked = self.cut(f"shot 0:00 0:05 a\npicture {PICTURE}\nshot 0:05 0:09 b\npicture {PICTURE}\n", FFMPEG_ENDS="1")
        self.assertEqual(done.returncode, 2, done.stderr)
        self.assertIn("cut.py: ffmpeg failed", done.stderr)
        self.assertEqual(len(asked), 1)
        self.assertFalse((self.folder / "out/rough.mp4").exists() or (self.folder / "out/cut.txt").exists())

    def test_subtitles_that_are_refused_leave_the_cut_and_its_notes(self):
        done, _ = self.cut(f"shot 0:00 0:05 a\npicture {PICTURE}\n", "--subtitles", self.folder / "no-such.srt")
        self.assertEqual(done.returncode, 2, done.stderr)
        self.assertIn("rough.mp4: 30.00 s, 1 rows, 0 of them grey cards", (self.folder / "out/cut.txt").read_text())
        self.assertTrue((self.folder / "out/rough.mp4").exists())
        self.assertFalse((self.folder / "out/with-subtitles.mp4").exists())

    def test_nothing_is_replaced(self):
        (self.folder / "out").mkdir()
        done, asked = self.cut(f"shot 0:00 0:05 a\npicture {PICTURE}\n")
        self.assertEqual((done.returncode, asked), (2, []))
        self.assertIn("is there already", done.stderr)

    def test_the_list_of_the_film_can_be_read_and_ends_two_seconds_before_three_minutes(self):
        sys.dont_write_bytecode = True
        sys.path.insert(0, str(HERE))
        import cut
        rows = cut.read((HERE / "film.txt").read_text(encoding="utf-8"))
        self.assertEqual((rows[0]["start"], rows[-1]["end"]), (0, 178))
        # The subtitles count the seconds to the press of "Send my wish" from the first picture of the wish's take.
        self.assertEqual([(row["start"], row["begin"]) for row in rows if row["name"] == "wish"], [(31, 0)])
        # The real kill is one piece of its take, without a cut, and nothing of ours stands on it: the take has its own line and strip.
        kill = [row for row in rows if row.get("source", "").endswith("/kill.mp4")]
        self.assertEqual([(row["start"], row["end"], row["lines"], row["top"]) for row in kill], [(5, 20, [], 0)])
        self.assertLessEqual(kill[0]["begin"] + 15, 140.1)  # the take's length
        # The kill is in the piece: the message is there again from the take's second 134.9. Enter, at 126.95, is in every piece
        # of 15 s that ends inside of the take.
        self.assertGreater(kill[0]["begin"] + 15, 134.9)
        # What stands on the pictures of the planted mistake is what the plan's row says there, word for word.
        plan = (HERE.parents[1] / "docs/DEMO.md").read_text(encoding="utf-8")
        on_the_mistake = {words.replace("|", " ") for row in rows if row["name"].startswith("mistake-") for *_, words in row["lines"]}
        self.assertEqual(len(on_the_mistake), 3)
        self.assertEqual([words for words in sorted(on_the_mistake) if f'"{words}"' not in plan], [])
        # The terminal of the test program is not in the cut.
        self.assertFalse([row["name"] for row in rows if "switch-terminal" in row.get("source", "")])

    def test_the_filmed_update_keeps_its_clock_and_only_jumps_forward(self):
        sys.dont_write_bytecode = True
        sys.path.insert(0, str(HERE))
        import cut
        rows = [row for row in cut.read((HERE / "film.txt").read_text(encoding="utf-8")) if row.get("source", "").endswith("/update.mp4")]
        self.assertGreater(len(rows), 1)
        self.assertEqual((rows[0]["start"], rows[-1]["end"]), (65, 103))
        # The clock is in the take's own strip, so a jump is seen only if nothing of ours stands on the take.
        self.assertEqual({place for row in rows for _, _, place, _ in row["lines"]}, {"top"})
        self.assertEqual({row["top"] for row in rows}, {96})
        # No piece goes back in the take, and none shows a second of it twice.
        ends = [row["begin"] + row["end"] - row["start"] for row in rows]
        self.assertTrue(all(end <= later["begin"] for end, later in zip(ends, rows[1:])), [(row["begin"], end) for row, end in zip(rows, ends)])
        # The second question, about the wish of somebody who is not in the film, is in no piece.
        self.assertFalse(any(row["begin"] < 297 and end > 288.3 for row, end in zip(rows[:-1], ends)), ends)
        # Who presses is said for the whole shot, and the first line never moves.
        first = {words.split("|")[0] for row in rows for _, _, _, words in row["lines"]}
        self.assertEqual(len(first), 1)
        self.assertIn("A script moves the pointer", first.pop())
        for row in rows:
            spans = sorted((begin, end) for begin, end, _, _ in row["lines"])
            self.assertEqual(spans[0][0], 0)
            # No moment between two lines of a row is without it either.
            self.assertEqual([begin for begin, _ in spans[1:]], [end for _, end in spans[:-1]], row["name"])
            self.assertAlmostEqual(spans[-1][1], row["end"] - row["start"])

    def test_what_stands_on_the_filmed_update_is_in_the_plan_word_for_word_with_its_count_of_signs(self):
        sys.dont_write_bytecode = True
        sys.path.insert(0, str(HERE))
        import cut
        rows = [row for row in cut.read((HERE / "film.txt").read_text(encoding="utf-8")) if row.get("source", "").endswith("/update.mp4")]
        plan = (HERE.parents[1] / "docs/DEMO.md").read_text(encoding="utf-8")
        ours = sorted({part for row in rows for *_, words in row["lines"] for part in words.split("|")})
        self.assertGreater(len(ours), 3)
        self.assertEqual([part for part in ours if f'"{part}"' not in plan], [])
        # Where the plan counts a line's signs right after it, that is the line's length: it said 104 for one of 108.
        counted = [(part, int(count)) for part in ours for count in re.findall(re.escape(f'"{part}"') + r" \((\d+) signs", plan)]
        self.assertGreater(len(counted), 1)
        self.assertEqual([(part, count, len(part)) for part, count in counted if count != len(part)], [])


if __name__ == "__main__":
    unittest.main()
