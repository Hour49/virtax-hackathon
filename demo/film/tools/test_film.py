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
import heard  # noqa: E402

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

    def test_two_sentences_with_less_than_the_pause_between_them_are_refused(self):
        lines = self.lines(2.0, 1.0)
        lines[1]["at"] = 2.6
        with self.assertRaisesRegex(film.Refused, "l1: begins 0.20 s after l0 has ended, the pause is at least 0.3 s"):
            film.place(self.film([{"id": "one", "lines": lines}]))
        # the pause itself is enough
        lines[1]["at"] = 2.7
        self.assertEqual(film.place(self.film([{"id": "one", "lines": lines}]))["scenes"][0]["said"][1]["at"], 2.7)

    def test_the_pause_also_holds_from_the_last_sentence_of_a_scene_to_the_first_of_the_next(self):
        voice(self.folder / "next.wav", 1.0)
        scenes = [
            {"id": "one", "length": 2.5, "lines": self.lines(2.0)},
            {"id": "two", "lines": [{"id": "next", "at": 0.1, "sub": "Short words."}]},
        ]
        # l0 ends at 2.4 of the film, and "next" begins at 2.5 + 0.1
        with self.assertRaisesRegex(film.Refused, "next: begins 0.20 s after l0 has ended, the pause is at least 0.3 s"):
            film.place(self.film(scenes))
        with self.assertRaisesRegex(film.Refused, "next: begins 0.20 s after l0 has ended, the pause is at least 0.5 s"):
            film.place(self.film(scenes, pause=0.5))
        scenes[1]["lines"][0]["at"] = 0.2
        self.assertEqual(film.place(self.film(scenes))["scenes"][1]["said"][0]["at"], 0.2)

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

    def test_a_sentence_with_a_condition_is_in_the_film_only_when_the_setting_says_the_same(self):
        path = self.folder / "film.json"
        lines = [
            {"id": "a", "sub": "Always."},
            {"id": "b", "if": {"okay": True}, "sub": "Only when the wish is checked."},
            {"id": "c", "if": {"shared": "next"}, "sub": "Not yet."},
            {"id": "d", "if": {"shared": "real"}, "sub": "Now."},
        ]
        for settings, there in (({"okay": False, "shared": "next"}, ["a", "c"]), ({"okay": True, "shared": "real"}, ["a", "b", "d"])):
            path.write_text(json.dumps(self.film([{"id": "one", "lines": lines}], **{"with": settings})))
            self.assertEqual([line["id"] for line in film.read_film(path)["scenes"][0]["lines"]], there)
        # the voice is made for every sentence, so that a setting can change without a new voice
        self.assertEqual([line["id"] for line in film.read_film(path, every=True)["scenes"][0]["lines"]], ["a", "b", "c", "d"])

    def test_a_condition_on_a_setting_that_the_film_does_not_have_is_refused(self):
        path = self.folder / "film.json"
        lines = [{"id": "b", "if": {"okey": True}, "sub": "A slip of the pen."}]
        path.write_text(json.dumps(self.film([{"id": "one", "lines": lines}], **{"with": {"okay": True}})))
        with self.assertRaisesRegex(film.Refused, "b: the film has no setting okey"):
            film.read_film(path)

    def test_a_phase_begins_with_its_sentence_and_the_scenes_get_that_second_and_the_settings(self):
        lines = self.lines(2.0, 1.0, 1.0)
        lines[0]["phase"], lines[2]["phase"] = "Ask", "Build"
        placed = film.place(self.film([{"id": "one", "lines": lines}], **{"with": {"okay": False}}))
        self.assertEqual(placed["scenes"][0]["phases"], [["Ask", 0.4], ["Build", 4.4]])
        written = json.loads(film.film_js(placed).split("window.FILM = ", 1)[1].rstrip(";\n"))
        self.assertEqual(written["scenes"]["one"]["phases"], [["Ask", 0.4], ["Build", 4.4]])
        self.assertEqual(written["with"], {"okay": False})

    def test_what_is_written_names_every_scene_sentence_and_subtitle(self):
        lines = self.lines(2.0)
        lines[0]["sub"] = "Élia’s <own> words."
        placed = film.place(self.film([{"id": "one", "lines": lines}]))
        self.assertIn('"one": {', film.film_js(placed))
        self.assertIn('"l0": {\n          "at": 0.4,\n          "end": 2.4', film.film_js(placed))
        page = film.subs_html(placed)
        self.assertIn('<div class="wt-sub" id="sb-l0-1">Élia’s &lt;own&gt; words.</div>', page)
        self.assertIn('[["sb-l0-1", 0.4, 3.1]]', page)


class Heard(unittest.TestCase):
    """heard.py: a transcript of a cut against the script. The transcripts here are written by hand."""

    FILM = {
        "pause": 0.3,
        "scenes": [
            {"id": "one", "lines": [{"id": "a", "sub": "Cai’s wish | was stopped.", "say": "Kai's wish was stopped."}]},
            {"id": "off", "off": "not in the film", "lines": [{"id": "x", "sub": "Never said."}]},
            {"id": "two", "lines": [{"id": "b", "sub": "The AI’s code.", "say": "The A.I.'s code."}, {"id": "c", "sub": "Two attacks."}]},
        ],
    }

    def words(self, *entries):
        return heard.heard([{"text": text, "start": start, "end": end} for text, start, end in entries])

    def test_the_script_is_what_the_voice_was_asked_to_say_without_the_scenes_that_are_off(self):
        self.assertEqual(
            heard.script(self.FILM),
            [("kai's", "a"), ("wish", "a"), ("was", "a"), ("stopped", "a"), ("the", "b"), ("ai's", "b"), ("code", "b"), ("two", "c"), ("attacks", "c")],
        )

    def test_a_swallowed_word_and_a_wrong_name_are_named_with_their_second_and_sentence(self):
        got = self.words(
            ("Kai's", 0.4, 0.8), ("wish", 0.8, 1.1), ("stopped.", 1.3, 1.8),
            ("The", 2.4, 2.5), ("AI's", 2.5, 3.0), ("code.", 3.0, 3.4), ("Too", 4.0, 4.2), ("attacks.", 4.2, 4.8),
        )  # fmt: skip
        self.assertEqual(heard.compare(heard.script(self.FILM), got), [(1.3, "a", "was", ""), (4.0, "c", "two", "too")])

    def test_a_pause_is_the_silence_in_the_cuts_sound_where_two_sentences_were_placed(self):
        folder = pathlib.Path(self.enterContext(tempfile.TemporaryDirectory(prefix="heard-")))
        # 1 s of tone, 0.5 s of silence, 1 s of tone, 0.2 s of silence, 1 s of tone: three sentences
        loud, still = lambda s: [9000] * int(RATE * s), lambda s: [0] * int(RATE * s)
        samples = array.array("h", loud(1.0) + still(0.5) + loud(1.0) + still(0.2) + loud(1.0))
        with wave.open(str(folder / "cut.wav"), "wb") as wav:
            wav.setnchannels(1)
            wav.setsampwidth(2)
            wav.setframerate(RATE)
            wav.writeframes(samples.tobytes())
        quiet = heard.silences(folder / "cut.wav")
        self.assertEqual([(round(a, 2), round(b, 2)) for a, b in quiet], [(1.0, 1.5), (2.5, 2.7)])
        said = [{"id": "a", "at": 0.0, "end": 1.0}, {"id": "b", "at": 1.5, "end": 2.5}, {"id": "c", "at": 2.7, "end": 3.7}]
        placed = {"scenes": [{"start": 0.0, "said": said, "sounds": [{"at": 2.4, "length": 0.4}]}]}
        self.assertEqual(heard.pauses(placed, quiet), [(0.5, "a", "b", False), (0.2, "b", "c", True)])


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
        # also in the sentences that a setting leaves out today
        every = film.read_film(every=True)
        words = " ".join(line["sub"] for scene in every["scenes"] for line in scene["lines"]).lower()
        for never in (
            "nobody lost", "no downtime", "our own check", "every version still gets",
            "shared machine",  # each person on a shared branch has a machine of their own
            "in a moment",  # we publish no speed of virtax
            "seeing the test", "sees the test",  # the AI gets the names that the test uses; it isn't told what the test expects
            "in every case",  # her list can leave a pupil out (docs/KNOWN.md)
        ):  # fmt: skip
            self.assertNotIn(never, words)
        self.assertNotRegex(words, r"\bhis\b")

    def test_the_phases_are_the_ones_of_the_one_explanation_in_their_order(self):
        every = film.read_film(every=True)
        named = lambda scene: [line["phase"] for line in next(s for s in every["scenes"] if s["id"] == scene)["lines"] if "phase" in line]
        self.assertEqual(named("wish"), ["Ask", "Checking your wish", "The test first", "Build", "Try", "Keep"])
        self.assertEqual(named("update") + named("switch"), ["Copy", "Move", "Compare", "Decide", "Switch"])
        # "Checking your wish" is not said as existing before it is: it comes and goes with its setting
        okay = next(line for scene in every["scenes"] for line in scene["lines"] if line.get("phase") == "Checking your wish")
        self.assertEqual(okay["if"], {"okay": True})
        self.assertNotIn("Checking your wish", [line.get("phase") for scene in self.film["scenes"] for line in scene["lines"]] if not self.film["with"]["okay"] else [])

    def test_the_shared_branch_is_next_until_its_setting_says_real(self):
        every = film.read_film(every=True)
        own = {str(line.get("if")): line["sub"] for line in next(s for s in every["scenes"] if s["id"] == "own")["lines"]}
        self.assertIn("That is not open yet.", own["{'shared': 'next'}"])
        self.assertIn("each in a machine of their own", own["{'shared': 'real'}"])


class TheBeginning(unittest.TestCase):
    """The film's first half minute: an introduction that is a drawing, then the first shot. What the sentences may
    say there, read from film.json and from the seconds that `film.py place` wrote into assets/film.js."""

    TECHNICAL = {"ai", "code", "virtual", "machine", "machines", "server", "database", "fork", "snapshot", "test", "tests", "container", "kernel", "memory"}

    def setUp(self):
        self.film = film.read_film()
        written = (film.HERE / "assets" / "film.js").read_text(encoding="utf-8")
        self.placed = json.loads(written.split("window.FILM = ", 1)[1].rstrip(";\n"))
        self.intro, self.app = self.film["scenes"][0], self.film["scenes"][1]

    def said(self, scene):
        return " ".join(line["sub"].replace(" | ", " ") for line in scene["lines"])

    def test_the_film_begins_with_an_introduction_of_at_most_16_s_that_calls_itself_a_drawing(self):
        self.assertEqual((self.intro["id"], self.app["id"]), ("intro", "app"))
        self.assertLessEqual(self.intro["length"], 16)
        html = (film.HERE / "compositions" / "intro.html").read_text(encoding="utf-8")
        self.assertEqual(re.findall(r'class="wt-origin(?: two)?">([^<]+)<', html), ["a drawing"])

    def test_the_introduction_says_the_name_what_it_is_built_on_and_no_rank(self):
        said = self.said(self.intro)
        self.assertIn("Wishtree", said)
        self.assertIn("Built on virtax, for its hackathon.", said)
        for never in ("the first", "the only", "never before", "nobody else"):
            self.assertNotIn(never, said.lower())
        # the name is not said a second time in the first shot
        self.assertNotIn("Wishtree", self.said(self.app))

    def test_the_sentence_in_the_introductions_bubble_is_the_wish_of_the_first_shots_run(self):
        html = (film.HERE / "compositions" / "intro.html").read_text(encoding="utf-8").split("<template>", 1)[1]
        (wish,) = re.findall(r"</i>“([^”]+)”</div>", html)
        (run,) = re.findall(r"· run (\S+)<", (film.HERE / "compositions" / "app.html").read_text(encoding="utf-8"))
        stored = (film.HERE.parents[1] / "evidence" / "golden-1" / "results" / (run + ".txt")).read_text(encoding="utf-8")
        self.assertIn(wish, stored)
        # and the filled place says it in the wish's own words
        (got,) = re.findall(r'<text [^>]*text-anchor="middle"[^>]*>([^<]+)</text>', html)
        self.assertIn(got.lower(), wish.lower())

    def test_no_technical_word_is_said_before_second_30_except_virtax(self):
        early = []
        for scene in self.film["scenes"]:
            at = self.placed["scenes"][scene["id"]]
            # film.js is what `film.py place` wrote for this film.json: the same sentences, or it is stale
            self.assertEqual(list(at["said"]), [line["id"] for line in scene["lines"]], scene["id"])
            early += [line for line in scene["lines"] if at["start"] + at["said"][line["id"]]["at"] < 30]
        self.assertGreater(len(early), 8)
        for line in early:
            with self.subTest(line["id"]):
                self.assertEqual(set(re.findall(r"[a-z]+", line["sub"].lower())) & self.TECHNICAL, set())

    def test_the_film_is_at_most_175_s_and_the_tool_refuses_a_longer_one(self):
        self.assertEqual(self.film["longest"], 175)
        self.assertLessEqual(self.placed["length"], 175)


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
            # a line of origin that needs two lines has the class "two" as well
            shown = re.findall(r'class="wt-origin(?: two)?">([^<]+)<', html)
            with self.subTest(name):
                self.assertEqual(['"' + line.strip() + '"' for line in shown], [row[4]])


class TheTake(unittest.TestCase):
    """The first shot shows pieces of one take. What the scene plays, and what its line of origin says of it: a piece
    that moves, comes or goes turns these red until the line says the same."""

    def setUp(self):
        html = (film.HERE / "compositions" / "app.html").read_text(encoding="utf-8").split("<template>", 1)[1]
        found = re.findall(r'<video [^>]*src="([^"]+)" data-start="([\d.]+)" data-duration="([\d.]+)" data-media-start="([\d.]+)"', html)
        self.pieces = [(src, float(start), float(length), float(at)) for src, start, length, at in found]
        (self.origin,) = re.findall(r'class="wt-origin(?: two)?">([^<]+)<', html)
        self.scene = next(scene for scene in film.read_film()["scenes"] if scene["id"] == "app")

    def test_the_pieces_are_of_one_file_and_fill_the_shot_without_a_hole(self):
        self.assertEqual({src for src, *_ in self.pieces}, {"assets/takes/mira.mp4"})
        at = 0.0
        for _, start, length, _ in self.pieces:
            self.assertAlmostEqual(start, at)
            at = start + length
        self.assertAlmostEqual(at, self.scene["length"])

    def test_the_line_of_origin_says_how_many_pieces_what_is_left_out_between_them_and_which_run(self):
        in_words = {2: "two", 3: "three", 4: "four"}
        self.assertIn(f"{in_words[len(self.pieces)]} pieces of one take", self.origin)
        left_out = [later[3] - (earlier[3] + earlier[2]) for earlier, later in zip(self.pieces, self.pieces[1:])]
        self.assertTrue(all(seconds > 0 for seconds in left_out), left_out)  # no second of the take comes twice
        said = [int(n) for n in re.findall(r"(\d+) s ", self.origin.split("left out:", 1)[1].split(" · ")[0])]
        self.assertEqual(said, [round(seconds) for seconds in left_out])
        (run,) = re.findall(r"· run (\S+)$", self.origin.strip())
        self.assertIn(run + ".mp4", self.scene["take"])


class TheNumbers(unittest.TestCase):
    """Each number of "Against us", counted from its raw file with the functions of evidence/check-readme: the README,
    the website and the film count in one way, and a newer run turns this red. And what the update's shot says of
    Mira's wish, read from the file of the run that it replays."""

    @classmethod
    def setUpClass(cls):
        import importlib.machinery
        import importlib.util

        cls.root = film.HERE.parents[1]
        loader = importlib.machinery.SourceFileLoader("check_readme", str(cls.root / "evidence" / "check-readme"))
        cls.counts = importlib.util.module_from_spec(importlib.util.spec_from_loader("check_readme", loader))
        loader.exec_module(cls.counts)
        cls.film = film.read_film()

    def counted(self, found, words):
        """The numbers that check-readme counted for these words."""
        return [number for number, *_ in next(count for count in found if count.words == words).numbers]

    def scene(self, name):
        return (film.HERE / "compositions" / (name + ".html")).read_text(encoding="utf-8").split("<template>", 1)[1]

    def said(self, scene):
        return " ".join(line["sub"].replace(" | ", " ") for line in next(s for s in self.film["scenes"] if s["id"] == scene)["lines"])

    def test_against_us_has_the_newest_counts_and_their_files(self):
        c, root = self.counts, self.root
        moved = c.ten_moved(root)
        survived, wishes, target = moved.survived[0], moved.wishes[0], moved.target[0]
        faults = c.planted_faults(root, None)
        stopped, harmless = self.counted(faults, "{} of {} harmless changes were stopped")
        (asked,) = self.counted(faults, "a person is asked about {} more")
        faulty_stopped, faulty = self.counted(faults, "only {} of {} faulty versions are stopped")
        noticed, _ = self.counted(faults, "{} of {} faults noticed")
        attacks = c.attack_scenes(root)
        (scenes,), (held,), (unshown,), (work,) = (self.counted(attacks, words) for words in ("{} attack scenes", "{} stopped, and we show by what", "{} were stopped or not tried", "{} still work"))
        fork, container = c.one_more_fork(root)[0], c.one_more_container(root)[0]
        built = c.ten_built(root)
        whole = sorted(number for number, *_ in built.whole)
        # the lower row's numbers stand in words: how many wishes, how many were built, how many judges, how many runs
        in_words = {2: "two", 3: "three", 9: "nine", 10: "ten"}
        runs = {int(re.search(r"the middle of (\d+) runs", one[1]).group(1)) for one in (c.one_more_fork(root), c.one_more_container(root))}
        self.assertEqual(len(runs), 1, runs)
        html = " ".join(re.sub(r"<[^>]+>", " ", self.scene("against").split("<script>")[0]).split())
        for words in (
            f"{survived} of {wishes} wishes survived our first update test. We wanted {target}. evidence/first-test-2/RESULT.md",
            f"{stopped} of {harmless} harmless changes stopped by mistake. For {asked} more, a person is asked. {c.FAULTS}",
            f"{work} of {scenes} attack scenes still work. {held} are stopped. {unshown} were stopped or not tried, and we can’t show by what. evidence/attacks/README.md",
            f"{faulty_stopped} of {faulty} faulty versions are stopped, no longer {noticed}.",
            f"took {fork} MiB with a fork and {container} with a container",
            f"{whole[0]} or {whole[1]} were right in every line",
            f"Of {in_words[built[0][0]]} wishes, {in_words[built[1][0]]} were built.",
            f"{in_words[built[2][0]]} AI judges differ.",
            f"({in_words[min(runs)]} runs, a stand-in app, virtax in a VM)",
        ):
            with self.subTest(words):
                self.assertIn(words, html)
        # the squares under each number: red for against us, open for asked or not shown, full for the rest
        units = [(group.count('class="no"'), group.count('class="open"'), group.count("<i></i>")) for group in re.findall(r'<div class="ag-units[^"]*">(.*?)</div>', self.scene("against"), re.S)]
        self.assertEqual(units, [(wishes - survived, 0, survived), (stopped, asked, harmless - stopped - asked), (work, unshown, held)])
        # and the voice
        spelled = {2: "two", 6: "six", 7: "seven", 9: "nine", 10: "ten", 11: "eleven", 20: "twenty"}
        said = self.said("against")
        self.assertIn(f"{spelled[survived]} of {spelled[wishes]} wishes survived our first update test, and we wanted {spelled[target]}.", said)
        self.assertIn(f"stopped {spelled[stopped]} of {spelled[harmless]} harmless changes by mistake.", said)
        self.assertIn(f"{spelled[work].capitalize()} attacks still work.", said)

    def test_what_the_update_says_of_miras_wish_is_what_run_16_stored(self):
        run = (self.root / "evidence/golden-2/results/golden-2-2026-12-25-072530.txt").read_text(encoding="utf-8")
        (stored,) = [json.loads(line) for line in run.splitlines() if line.startswith('{"id":') and '"versions"' in line]
        # Mira Lumen is teacher-1, and her wish in that run is missed-deadlines
        self.assertEqual(stored["used_before"]["teacher-1"]["version"], "missed-deadlines")
        wish = stored["versions"]["missed-deadlines"]
        first, last = wish["failures"]["1"]["check_failed"], wish["tries"]["last"]["built"]
        said = self.said("update")
        for sentence, stored_so in (
            ("Put together with the new app, it broke a page, and its own test caught that.", first["observed"]["status"] == 502 and wish["silent"]["own_check"]["why"]["check_failed"] == first),
            ("So the AI wrote it again.", (wish["tries"]["number"], last["how"], last["found"]["own_check"]) == (2, "rebuilt", "passed")),
            ("Her page looks different now.", last["found"]["comparison"] == "looks_different"),
            ("The owner sees both pages and decides: yes.", last["owner"]["is_fine"] is True),
        ):
            with self.subTest(sentence):
                self.assertIn(sentence, said)
                self.assertTrue(stored_so)
        scene = self.scene("update")
        self.assertIn("update run 16 of 25 December 2026", scene)
        # the two pages are that run's stored pictures of her page, and the line of origin says whose eyes saw them
        for picture in ("assets/pages/run16/teacher-1-before.png", "assets/pages/run16/teacher-1-after.png"):
            self.assertIn(picture, scene)
            self.assertTrue((film.HERE / picture).is_file())
        self.assertIn("her page as our test kept it, before the update and after it; the owner saw such a pair from the copy", scene)

    def test_the_refusal_was_tested_on_virtax_on_the_days_that_the_wishs_line_of_origin_names(self):
        (days,) = re.findall(r"the refusal: tested on virtax with a hostile version, (\d+) and (\d+) December 2026<", self.scene("wish"))
        for day in days:
            logs = [self.counts.page.log(path) for path in (self.root / "evidence/golden-3/results").glob(f"golden-3-2026-12-{day}-*[0-9].txt")]
            with self.subTest(day):
                self.assertTrue(logs)
                self.assertEqual([log.failed for log in logs], [0] * len(logs))
                self.assertTrue(all(log.checks for log in logs))

    def test_the_check_ran_on_virtax_in_the_runs_that_the_wishs_line_of_origin_says(self):
        every = film.read_film(every=True)
        (name,) = [line["phase"] for scene in every["scenes"] for line in scene["lines"] if line["id"] == "o1"]
        in_words = {"one": 1, "two": 2, "three": 3}
        ((runs, day),) = re.findall(
            rf'the phase "{re.escape(name)}": in (\w+) runs on virtax, (\d+) December 2026, one of them the first shot’s take ·', self.scene("wish")
        )
        # a stored run on virtax in which the AI was asked whether the wish is okay, and that passed
        asked = [
            path
            for path in sorted((self.root / "evidence").rglob("*.txt"))
            if '"prompt":"wish-okay"' in (said := path.read_text(encoding="utf-8")) and re.search(r"^virtax:", said, re.M)
        ]
        self.assertEqual(len(asked), in_words[runs])
        for path in asked:
            with self.subTest(path.name):
                self.assertIn(f"-2026-12-{day}-", path.name)
                said = path.read_text(encoding="utf-8")
                self.assertTrue(said.endswith("\nended with: 0\n"))
                # the script's own count and the one of the people in Chromium, which it prints apart
                self.assertEqual(re.findall(r"^\d+ checks(?: in chromium)?, (\d+) failed", said, re.M), ["0", "0"])
        # and the take of the first shot is one of them
        (take,) = re.findall(r"· run (\S+)<", self.scene("app"))
        self.assertIn(take + ".txt", [path.name for path in asked])


if __name__ == "__main__":
    unittest.main()
