"""Tests film.py with voices made here (a WAV with a tone of a given length): `python3 demo/film/tools/test_film.py`.
So this says where the tool places a sentence, a subtitle and a sound, and what it refuses. It says nothing about how
the voice sounds or what a picture looks like. The last tests read the film's own film.json."""
import array
import json
import pathlib
import re
import sys
import tempfile
import unittest
import wave

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import film  # noqa: E402

RATE = 24000


def voice(path, seconds, before=0.0, after=0.0):
    """A WAV: silence, then a loud tone of this length, then silence."""
    quiet = lambda s: [0] * int(RATE * s)
    samples = array.array("h", quiet(before) + [12000] * int(RATE * seconds) + quiet(after))
    with wave.open(str(path), "wb") as wav:
        wav.setnchannels(1)
        wav.setsampwidth(2)
        wav.setframerate(RATE)
        wav.writeframes(samples.tobytes())


class Placing(unittest.TestCase):
    def setUp(self):
        self.folder = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory(prefix="film-")))
        self.kept = film.VOICE
        film.VOICE = self.folder
        self.addCleanup(setattr, film, "VOICE", self.kept)

    def film(self, scenes, **more):
        base = {"voice": "af_heart", "speed": 0.95, "gap": 0.5, "lead": 0.4, "tail": 0.7, "longest": 178, "signs_a_second": 17}
        return {**base, **more, "scenes": scenes}

    def lines(self, *lengths):
        made = []
        for n, seconds in enumerate(lengths):
            voice(self.folder / f"l{n}.wav", seconds, before=0.1, after=0.2)
            made.append({"id": f"l{n}", "sub": "Short words."})
        return made

    def test_sentences_follow_each_other_with_the_gap_and_the_scene_ends_after_the_tail(self):
        placed = film.place(self.film([{"id": "one", "lines": self.lines(2.0, 1.0)}]))
        said = placed["scenes"][0]["said"]
        self.assertEqual([(s["at"], s["end"]) for s in said], [(0.4, 2.4), (2.9, 3.9)])
        self.assertEqual(placed["scenes"][0]["length"], 4.6)
        # the silence at the beginning of a file is left out when it is played
        self.assertEqual(said[0]["skip"], 0.1)

    def test_scenes_follow_each_other_and_one_that_is_off_is_left_out(self):
        scenes = [
            {"id": "one", "length": 5, "lines": self.lines(2.0)},
            {"id": "two", "off": "not yet", "lines": [{"id": "never", "sub": "No voice for this."}]},
            {"id": "three", "lines": [{"id": "l0b", "sub": "Short words."}]},
        ]
        voice(self.folder / "l0b.wav", 1.0)
        placed = film.place(self.film(scenes))
        self.assertEqual([(s["id"], s["start"]) for s in placed["scenes"]], [("one", 0.0), ("three", 5.0)])
        self.assertEqual(placed["length"], 7.1)

    def test_a_sentence_that_begins_before_the_one_before_it_has_ended_is_refused(self):
        lines = self.lines(2.0, 1.0)
        lines[1]["at"] = 2.2
        with self.assertRaisesRegex(film.Refused, "l1: begins at 2.20, but l0 ends at 2.40"):
            film.place(self.film([{"id": "one", "lines": lines}]))

    def test_a_sentence_that_runs_past_its_scene_is_refused(self):
        with self.assertRaisesRegex(film.Refused, "one: its last sentence ends at 2.40, the scene at 2"):
            film.place(self.film([{"id": "one", "length": 2, "lines": self.lines(2.0)}]))

    def test_a_film_that_is_too_long_is_refused(self):
        with self.assertRaisesRegex(film.Refused, "the film is 3.1 s long, and may be 3"):
            film.place(self.film([{"id": "one", "lines": self.lines(2.0)}], longest=3))

    def test_a_subtitle_stays_until_the_next_sentence_but_not_longer_than_a_moment(self):
        lines = self.lines(2.0, 1.0, 1.0)
        lines[2]["at"] = 9.0
        placed = film.place(self.film([{"id": "one", "length": 12, "lines": lines}]))
        subs = [line["subs"][0] for line in placed["scenes"][0]["said"]]
        self.assertEqual([(s["at"], s["off"]) for s in subs], [(0.4, 2.9), (2.9, 5.1), (9.0, 11.2)])

    def test_a_long_subtitle_comes_in_two_pieces_that_share_its_time_by_their_length(self):
        voice(self.folder / "long.wav", 4.0)
        line = {"id": "long", "sub": "Twenty signs are it. | And these are forty signs, twice as many"}
        placed = film.place(self.film([{"id": "one", "length": 6.4, "lines": [line]}]))
        first, second = placed["scenes"][0]["said"][0]["subs"]
        self.assertEqual((len(first["text"]), len(second["text"])), (20, 40))
        # shown from 0.4 to 5.6 (1.2 s after its last word): a third of that, then two thirds
        self.assertEqual((first["at"], first["off"], second["at"], second["off"]), (0.4, 2.133, 2.133, 5.6))

    def test_a_subtitle_that_nobody_can_read_in_its_time_is_refused(self):
        voice(self.folder / "fast.wav", 1.0)
        voice(self.folder / "next.wav", 1.0)
        lines = [{"id": "fast", "sub": "x" * 30}, {"id": "next", "sub": "Short words."}]
        # 30 signs in the 1.5 s until the next sentence: 20 a second
        with self.assertRaisesRegex(film.Refused, "one fast: 20.0 signs a second, the limit is 17"):
            film.place(self.film([{"id": "one", "lines": lines}]))

    def test_a_sound_is_loudest_one_frame_after_its_picture(self):
        sfx = {"click": {"file": "click.mp3", "length": 0.37, "peak": 0.051, "volume": 0.3}}
        scene = {
            "id": "one",
            "lines": self.lines(2.0),
            "sounds": [{"play": "click", "at": "l0", "plus": 1.0}, {"play": "click", "at": 3.0, "volume": 0.1}],
        }
        sounds = film.place(self.film([scene], sfx=sfx))["scenes"][0]["sounds"]
        self.assertEqual([(s["at"], s["volume"]) for s in sounds], [(round(1.4 - 0.051 + 1 / 30, 3), 0.3), (round(3.0 - 0.051 + 1 / 30, 3), 0.1)])

    def test_a_sentence_without_a_voice_is_named(self):
        with self.assertRaisesRegex(film.Refused, "none: no voice yet"):
            film.place(self.film([{"id": "one", "lines": [{"id": "none", "sub": "Short words."}]}]))

    def test_two_sentences_with_one_name_are_refused(self):
        path = self.folder / "film.json"
        path.write_text(json.dumps(self.film([{"id": "one", "lines": [{"id": "a", "sub": "x"}, {"id": "a", "sub": "y"}]}])))
        with self.assertRaisesRegex(film.Refused, "two sentences are called a"):
            film.read_film(path)

    def test_what_is_written_names_every_scene_sentence_and_subtitle(self):
        lines = self.lines(2.0)
        lines[0]["sub"] = "Élia’s <own> words."
        placed = film.place(self.film([{"id": "one", "lines": lines}]))
        self.assertIn('"one": {', film.film_js(placed))
        self.assertIn('"l0": {\n          "at": 0.4,\n          "end": 2.4', film.film_js(placed))
        page = film.subs_html(placed)
        self.assertIn('<div class="wt-sub" id="sb-l0-1">Élia’s &lt;own&gt; words.</div>', page)
        self.assertIn('[["sb-l0-1", 0.4, 3.1]]', page)


class TheFilmItself(unittest.TestCase):
    """film.json as it is in the repository. The voice files are not in it, so nothing is placed here."""

    def setUp(self):
        self.film = film.read_film()

    def test_the_voice_says_the_subtitles_words(self):
        # The voice may get another spelling for a name or for "AI", and a plain apostrophe. Nothing else may differ.
        spell = (("Kai", "Cai"), ("Elia", "Élia"), ("A.I.", "AI"), ("'", "’"))
        for scene in self.film["scenes"]:
            for line in scene["lines"]:
                shown = line["sub"].replace(" | ", " ")
                said = film.spoken(line)
                for voice_word, shown_word in spell:
                    said = said.replace(voice_word, shown_word)
                with self.subTest(line["id"]):
                    self.assertEqual(said.rstrip(".,").lower(), shown.rstrip(".,").lower())

    def test_every_scene_that_is_on_has_its_file_and_every_sound_is_known(self):
        for scene in self.film["scenes"]:
            if scene.get("off"):
                continue
            with self.subTest(scene["id"]):
                self.assertTrue((film.HERE / "compositions" / (scene["id"] + ".html")).is_file())
                ids = {line["id"] for line in scene["lines"]}
                for sound in scene.get("sounds", []):
                    self.assertIn(sound["play"], self.film["sfx"])
                    self.assertTrue((film.HERE / "assets" / "sfx" / self.film["sfx"][sound["play"]]["file"]).is_file())
                    if isinstance(sound["at"], str):
                        self.assertIn(sound["at"], ids)

    def test_the_two_approved_sentences_of_the_kill_are_said_word_for_word(self):
        kill = next(scene for scene in self.film["scenes"] if scene["id"] == "kill")
        self.assertEqual(
            [line["sub"] for line in kill["lines"]],
            [
                "This is our own server, in the middle of an update.",
                "We kill it.",
                "Our script chose the moment and started the server again.",
                "Each save that was answered is there once.",
            ],
        )
        # the take is one piece of 15 s, and nothing may be said while the browser's error page stands (4.1 to 7.4 s)
        self.assertEqual(kill["length"], 15)
        self.assertLess(kill["lines"][1]["at"], 4.1 - 0.7)
        self.assertGreater(kill["lines"][2]["at"], 7.4)

    def test_no_word_that_the_film_may_not_say(self):
        words = " ".join(line["sub"] for scene in self.film["scenes"] for line in scene["lines"]).lower()
        for never in ("nobody lost", "no downtime", "our own check", "every version still gets"):
            self.assertNotIn(never, words)


class ThePlan(unittest.TestCase):
    """docs/DEMO.md, "The film in two views": its table is the film. A changed sentence, a changed line of origin or a
    scene that comes or goes turns these red until the plan says the same."""

    def setUp(self):
        self.film = film.read_film()
        plan = (film.HERE.parents[1] / "docs" / "DEMO.md").read_text(encoding="utf-8")
        part = plan.split("### The film in two views", 1)[1].split("\n### ", 1)[0]
        rows = [row.split(" | ") for row in part.splitlines() if re.match(r"\| \d:\d\d to \d:\d\d \| `", row)]
        self.rows = {row[1].strip("`"): row for row in rows}
        self.order = [row[1].strip("`") for row in rows]

    def test_the_rows_are_the_scenes_that_are_on_in_their_order(self):
        self.assertEqual(self.order, [scene["id"] for scene in self.film["scenes"] if not scene.get("off")])

    def test_each_row_has_every_sentence_of_its_scene_word_for_word_and_no_other(self):
        for scene in self.film["scenes"]:
            if scene.get("off"):
                continue
            with self.subTest(scene["id"]):
                said = " ".join('"' + line["sub"].replace(" | ", " ") + '"' for line in scene["lines"])
                self.assertEqual(self.rows[scene["id"]][3], said)

    def test_each_row_has_the_line_of_origin_that_its_scene_shows(self):
        for name, row in self.rows.items():
            html = (film.HERE / "compositions" / (name + ".html")).read_text(encoding="utf-8")
            shown = re.findall(r'class="wt-origin">([^<]+)<', html)
            with self.subTest(name):
                self.assertEqual(['"' + line.strip() + '"' for line in shown], [row[4]])


if __name__ == "__main__":
    unittest.main()
