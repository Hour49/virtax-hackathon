"""Tests demo/subtitles/subtitles.py without ffmpeg: `python3 demo/subtitles/test_subtitles.py`.

ffmpeg and ffprobe are fakes that write down how they were started, so this says nothing about a real picture. The plan and the README
are the real ones, or the real ones with one thing changed.
"""
import contextlib
import importlib.util
import io
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("subtitles", HERE / "subtitles.py")
subtitles = importlib.util.module_from_spec(spec)
spec.loader.exec_module(subtitles)
Cue, Forms, Shot, Wrong = subtitles.Cue, subtitles.Forms, subtitles.Shot, subtitles.Wrong

PLAN = (subtitles.ROOT / "docs/DEMO.md").read_text(encoding="utf-8")
README = (subtitles.ROOT / "README.md").read_text(encoding="utf-8")
EVERYTHING = Forms(on=tuple(subtitles.SWITCHES), lost=(2, 90), pauses={"page-back": (4.1, 3.3), "switch": (17.0, 2.4)})

FFPROBE = '#!/usr/bin/env bash\necho "${SIZE:-1920,1080}"\n'
# It writes down its arguments and the subtitles it was given, and makes its last argument unless it has to fail.
FFMPEG = '''#!/usr/bin/env bash
printf '%s\\n' "$@" >"$FOLDER/ffmpeg.said"
cp all.ass "$FOLDER/all.ass"
echo half >"${!#}"
[ -z "${FFMPEG_FAILS:-}" ] || exit 1
echo whole >"${!#}"
'''


def changed(text, old, new):
    """The text with one place changed. If the place isn't there any more, the test has to be looked at."""
    if text.count(old) != 1:
        raise AssertionError(f"{text.count(old)} times, and once was wanted: {old}")
    return text.replace(old, new)


def said(plan=PLAN, cut="film", forms=Forms()):
    return " ".join(" ".join(cue.text.split()) for cue in subtitles.of_cut(plan, cut, forms))


class Shape(unittest.TestCase):
    """The checks of a file, on subtitles made by hand."""

    def wrong(self, *all_cues):
        return " | ".join(subtitles.shape_and_time(all_cues))

    def test_a_right_one_passes(self):
        self.assertEqual(self.wrong(Cue(0, 2, "Two lines,\nand not fast."), Cue(2, 4, "Right after it.")), "")

    def test_a_line_that_is_too_fast(self):
        self.assertEqual(self.wrong(Cue(0, 2, "a" * 34)), "")
        self.assertIn("17.5 characters a second, at most 17", self.wrong(Cue(0, 2, "a" * 35)))

    def test_both_lines_count_for_the_speed(self):
        self.assertIn("characters a second", self.wrong(Cue(0, 2, "a" * 20 + "\n" + "b" * 20)))

    def test_a_line_that_is_too_long(self):
        self.assertEqual(self.wrong(Cue(0, 5, "a" * 42)), "")
        self.assertIn("a line of 43 characters, at most 42", self.wrong(Cue(0, 5, "short\n" + "a" * 43)))

    def test_three_lines(self):
        self.assertIn("3 lines, at most 2", self.wrong(Cue(0, 5, "one\ntwo\nthree")))

    def test_an_empty_line(self):
        self.assertIn("an empty line", self.wrong(Cue(0, 5, "one\n ")))

    def test_two_at_the_same_time(self):
        self.assertIn("begins before the one above it ends", self.wrong(Cue(0, 2, "The first."), Cue(1.99, 4, "The second.")))

    def test_one_inside_of_a_longer_one_that_began_before(self):
        self.assertIn("3, 00:00:03,000: it begins before", self.wrong(Cue(0, 5, "Long."), Cue(1, 2, "Inside."), Cue(3, 4, "Inside too.")))

    def test_too_short_and_too_long(self):
        self.assertIn("0.80 s, at least 0.83", self.wrong(Cue(0, 0.8, "Short.")))
        self.assertIn("7.10 s, at most 7", self.wrong(Cue(0, 7.1, "Long.")))

    def test_the_film_has_178_seconds(self):
        self.assertEqual(self.wrong(Cue(176, 178, "The end.")), "")
        self.assertIn("it ends after 178 s", self.wrong(Cue(176, 178.1, "The end.")))

    def test_no_subtitle_at_all_is_not_right(self):
        self.assertIn("there is no subtitle", self.wrong())


class Lines(unittest.TestCase):
    def test_no_break_inside_of_a_count(self):
        for sentence in ("Our target: nine of ten wishes survive an update.", "The five-copy comparison stopped eleven of twenty harmless changes by mistake.",
                         "Saves sent up to 127 milliseconds later were in the copies."):
            for text in subtitles.split(sentence):
                with self.subTest(text=text):
                    self.assertNotRegex(text, r"(nine|eleven|nine of|eleven of|127)$|(nine|eleven|nine of|eleven of|127)\n")
            self.assertEqual(" ".join(subtitles.split(sentence)).split(), sentence.split())

    def test_a_word_that_fits_on_no_line_is_refused(self):
        with self.assertRaisesRegex(Wrong, "longer than a line"):
            subtitles.split("a" * 43)

    def test_a_very_short_text_gets_the_shortest_time_from_its_neighbours(self):
        times = subtitles.lasting([10, 80, 60], 10)
        self.assertAlmostEqual(sum(times), 10)
        self.assertAlmostEqual(times[0], subtitles.SHORTEST + subtitles.GAP)
        self.assertAlmostEqual(times[1] / times[2], 80 / 60)

    def test_few_words_are_not_stretched_over_a_long_shot(self):
        shot = Shot("0:00", 0, 17, '"We kill a test program."', "", "low")
        [cue] = subtitles.cues(shot, Forms())
        self.assertLess(cue.end, 3)


class Plan(unittest.TestCase):
    """The real plan, in the forms it can have."""

    def forms(self):
        yield "nothing is met", Forms()
        yield "everything is met", EVERYTHING
        for name in subtitles.SWITCHES:
            yield name, Forms(on=("kill", "mark") if name == "mark" else (name,), not_ended=True)

    def test_every_form_is_right_and_no_word_of_it_is_lost(self):
        for name, forms in self.forms():
            for cut in subtitles.CUTS:
                with self.subTest(form=name, cut=cut):
                    all_cues = subtitles.from_srt(subtitles.as_srt(subtitles.of_cut(PLAN, cut, forms)))
                    self.assertEqual(subtitles.shape_and_time(all_cues) + subtitles.same_words(all_cues, PLAN, cut, forms) + subtitles.same_times(all_cues, PLAN, cut, forms), [])

    def test_each_condition_gives_its_words_only_when_it_is_met(self):
        for switch, cut, _, with_it, without in subtitles.SENTENCES:
            with self.subTest(switch=switch, cut=cut):
                on = ("kill", "mark") if switch == "mark" else (switch,)
                self.assertIn(with_it, said(cut=cut, forms=Forms(on=on)))
                self.assertNotIn(with_it, said(cut=cut))
                self.assertIn(without, said(cut=cut))

    def test_without_the_kill_the_name_and_the_planted_mistake_open_the_film(self):
        order = [(shot.name, shot.start) for shot in subtitles.shots(PLAN, "film", Forms())]
        self.assertEqual(order[:4], [("0:00", 0), ("1:43", 5), ("0:20", 20), ("0:31", 31)])
        self.assertEqual(order[6:8], [("0:05", 103), ("2:02", 122)])
        self.assertTrue(said().startswith("Wishtree. You ask, and an AI writes your own version of the app. We planted a mistake in one: this line sends"), said()[:120])
        # The mistake has the kill's seconds and the terminal has the mistake's: the film is as long as with the kill.
        self.assertEqual(subtitles.shots(PLAN, "film", Forms())[-1].end, subtitles.FILM)
        # What the line about Diffy says on the screen is not said too.
        self.assertNotIn("what differs there is noise", said())
        # The name is said once, and the mistake has the words that need no shot before them.
        self.assertEqual(said().count("Wishtree"), 1)
        self.assertNotIn("We broke this line", said())
        self.assertIn(subtitles.OTHER_KILL, said())
        self.assertNotIn("This is our own server", said())
        # The terminal at the mistake's place is another take than the kill's: nothing of the kill's screen is counted for it.
        self.assertEqual([shot.screen for shot in subtitles.shots(PLAN, "film", Forms()) if shot.name == subtitles.KILL], [""])

    def test_the_title_and_its_sentence_are_one_subtitle_for_the_title_s_five_seconds(self):
        first, second = subtitles.of_cut(PLAN, "film", Forms())[:2]
        self.assertEqual((first.start, " ".join(first.text.split())), (0, subtitles.TITLE))
        self.assertTrue(4.5 < first.end <= 5 == second.start, (first, second))
        self.assertTrue(second.text.startswith("We planted a mistake in one:"), second)

    def test_with_the_kill_the_plan_keeps_its_order(self):
        kill = Forms(on=("kill",))
        self.assertEqual([(shot.name, subtitles.second(shot.name)) for shot in subtitles.shots(PLAN, "film", kill)], [(shot.name, shot.start) for shot in subtitles.shots(PLAN, "film", kill)])
        self.assertTrue(said(forms=kill).startswith(f"{subtitles.TITLE} This is our own server, in the middle of an update. We kill it."), said(forms=kill)[:160])
        # Only what the stored run shows: each answered save, and that our script started the server again.
        self.assertIn("Our script chose the moment and started the server again. Each save that was answered is there once. One school app", said(forms=kill))
        self.assertNotIn("Nobody lost", said(forms=kill))
        self.assertEqual(said(forms=kill).count("Wishtree"), 1)
        self.assertIn("We broke this line", said(forms=kill))
        self.assertNotIn("We planted a mistake in one", said(forms=kill))
        self.assertNotIn(subtitles.OTHER_KILL, said(forms=kill))

    def test_the_run_that_we_recorded(self):
        self.assertIn("lost 2 of 90 answered saves.", said(cut="165", forms=Forms(lost=(2, 90))))
        self.assertIn(subtitles.NOT_ENDED, said(cut="165", forms=Forms(not_ended=True)))
        self.assertIn("lost N of M answered saves.", said(cut="165"))

    def test_a_pause_changes_no_time_of_the_plan(self):
        def times(pauses):
            return [(shot.name, shot.start, shot.end) for shot in subtitles.shots(PLAN, "film", Forms(on=("kill",), pauses=pauses))]
        self.assertEqual(times({}), times({"switch": (17.0, 2.4), "page-back": (4.1, 3.3)}))
        for name, start, end in times({"switch": (17.0, 2.4)}):
            self.assertEqual(start, subtitles.second(name))
        self.assertEqual(times({})[-1][2], 178)

    def test_nothing_stands_in_the_pause_and_the_words_are_on_their_side_of_it(self):
        for name, begins, last, first in (("switch", 60 + 17, "On that copy every wish", "Killed before this mark"), ("page-back", 5 + 4.1, "We kill it", "Our script chose the moment")):
            with self.subTest(name=name):
                all_cues = subtitles.of_cut(PLAN, "film", EVERYTHING)
                lasts = EVERYTHING.pauses[name][1]
                after = next(at for at, cue in enumerate(all_cues) if cue.text.startswith(first))
                self.assertIn(last, all_cues[after - 1].text)
                self.assertLessEqual(all_cues[after - 1].end, begins)
                self.assertAlmostEqual(all_cues[after].start, begins + lasts, places=2)
        self.assertNotIn("[", said(forms=EVERYTHING))

    def test_words_that_do_not_fit_beside_the_pause_are_red(self):
        def wrong(*pause):
            return " ".join(subtitles.shape_and_time(subtitles.of_cut(PLAN, "film", Forms(pauses={"switch": pause}))))
        self.assertEqual(wrong(17.0, 2.4), "")
        self.assertRegex(wrong(26.0, 2.4), "characters a second, at most 17: .Élia's change")
        self.assertRegex(wrong(17.0, 11.0), "characters a second, at most 17: .Élia's change")
        self.assertRegex(wrong(10.0, 2.4), "characters a second, at most 17: .Now the app itself")
        with self.assertRaisesRegex(Wrong, "no time is left"):
            wrong(40.0, 3.0)

    def test_a_pause_that_leaves_no_time_makes_no_file(self):
        for pause in ((40.0, 2.4), (0.5, 2.4)):
            with self.subTest(pause=pause), self.assertRaisesRegex(Wrong, "need at least"):
                subtitles.of_cut(PLAN, "film", Forms(pauses={"switch": pause}))

    def test_words_that_somebody_moved_into_the_pause_are_red(self):
        forms = Forms(pauses={"switch": (17.0, 2.4)})
        all_cues = subtitles.of_cut(PLAN, "film", forms)
        self.assertEqual(subtitles.same_times(all_cues, PLAN, "film", forms), [])
        for text, move in (("Élia's change", -1.0), ("On that copy", 1.5)):
            moved = [cue._replace(start=cue.start + move, end=cue.end + move) if text in cue.text else cue for cue in all_cues]
            self.assertRegex(" ".join(subtitles.same_times(moved, PLAN, "film", forms)), "words in the pause")

    def test_a_pause_that_nobody_has_measured_can_be_seen(self):
        self.assertIn("[the switch: its length comes from the take]", said())
        self.assertIn("[silence until the page is back:", said(forms=Forms(on=("kill",))))

    def test_forms_that_do_not_fit_together_are_refused(self):
        right = {"on": [], "lost": [], "not_ended": False, "pauses": {}}
        subtitles.forms_from(right)
        for why, wrong in (("nobody knows", {"on": ["kil"]}), ("nobody knows", {"pauses": {"swich": (1.0, 1.0)}}), ("--with kill", {"on": ["mark"]}), ("no such pause", {"pauses": {"page-back": (6.0, 2.0)}}),
                           ("two numbers", {"pauses": {"switch": (17.0, -1.0)}}), ("two numbers", {"pauses": {"switch": (0.0, 2.0)}}), ("two numbers", {"pauses": {"switch": (17.0, float("nan"))}}),
                           ("two numbers", {"pauses": {"switch": (2.4,)}}), ("N is at least 1", {"lost": [0, 90]}),
                           ("N is at least 1", {"lost": [91, 90]}), ("lost none", {"lost": [1, 90], "not_ended": True})):
            with self.subTest(wrong=wrong), self.assertRaisesRegex(Wrong, why):
                subtitles.forms_from(right | wrong)

    def test_a_plan_that_has_changed_is_refused_and_not_guessed(self):
        for why, old, new in (("does not say this once", '*(the switch)* "Killed before this mark, it goes back.', '*(the switch)* "Killed before the mark, it goes back.'),
                              ("does not begin where", "| 0:20 to 0:31 |", "| 0:21 to 0:31 |"),
                              ("no longer has these words", f'"{subtitles.OTHER_KILL}"', '"We kill something."'),
                              ("no longer has these words in quotes: Wishtree", f'| "{subtitles.TITLE}" |', '| "Wishtree. An app that becomes yours." |'),
                              ("no shot any more", "| 0:31 to 0:50 |", "| 0:31 to 0:40 | A | \"One.\" | - | - |\n| 0:40 to 0:50 |"),
                              ("a note that nobody knows", "*(the switch)*", "*(a pause)*"),
                              ("neither in quotes nor a note", '| "One school app, one address, four people. Three of them have their own version. Each runs',
                               '| Slowly: "One school app, one address, four people. Three of them have their own version. Each runs')):
            with self.subTest(why=why):
                plan = changed(PLAN, old, new)
                if why == "no shot any more":
                    plan = changed(plan, "| 0:40 to 0:50 |", "| 0:40 to 0:50 |").replace("| 0:20 to 0:31 |", "| 0:20 to 0:30 |").replace("| 0:31 to 0:40 |", "| 0:30 to 0:40 |")
                with self.assertRaisesRegex(Wrong, why):
                    subtitles.of_cut(plan, "film", EVERYTHING)


class Words(unittest.TestCase):
    def wrong(self, change):
        all_cues = subtitles.of_cut(PLAN, "165", Forms(not_ended=True))
        return " ".join(subtitles.same_words(change(all_cues), PLAN, "165", Forms(not_ended=True)))

    def test_another_word_than_the_plan_has(self):
        self.assertEqual(self.wrong(lambda cues: cues), "")
        self.assertIn("other words than in the plan", self.wrong(lambda cues: [cue._replace(text=cue.text.replace("twenty", "thirty")) for cue in cues]))

    def test_a_subtitle_that_is_missing_or_there_twice(self):
        self.assertIn("other words", self.wrong(lambda cues: cues[:-1]))
        self.assertIn("other words", self.wrong(lambda cues: cues[1:]))
        self.assertIn("other words", self.wrong(lambda cues: [*cues, cues[-1]]))


class Times(unittest.TestCase):
    """The plan has changed after the file was made."""

    def wrong(self, change, plan=PLAN):
        return subtitles.same_times(change(subtitles.of_cut(PLAN, "film", Forms())), plan, "film", Forms())

    def test_a_shot_of_the_plan_became_shorter_or_longer(self):
        self.assertEqual(self.wrong(lambda cues: cues), [])
        for at in ("0:33", "0:29"):
            with self.subTest(at=at):
                plan = changed(changed(PLAN, "| 0:20 to 0:31 |", f"| 0:20 to {at} |"), "| 0:31 to 0:50 |", f"| {at} to 0:50 |")
                with mock.patch.dict(subtitles.STRIPS, {"film": ("0:00",)}), mock.patch.object(subtitles, "SENTENCES", ()):
                    cues = subtitles.of_cut(PLAN, "film", Forms())
                    self.assertEqual(subtitles.same_words(cues, plan, "film", Forms()), [])
                    self.assertIn("not inside of its shot", " ".join(subtitles.same_times(cues, plan, "film", Forms())))

    def test_a_subtitle_that_somebody_moved_out_of_its_shot(self):
        def later(cues):
            return [cue._replace(start=cue.start + 1, end=cue.end + 1) if "Both are red" in cue.text else cue for cue in cues]
        self.assertEqual(len(self.wrong(later)), 1)

    def test_one_subtitle_with_words_of_two_shots(self):
        def both(cues):
            at = next(at for at, cue in enumerate(cues) if "Both are red" in cue.text)
            return [*cues[:at], Cue(cues[at].start, cues[at + 1].end, f"{cues[at].text} {cues[at + 1].text}"), *cues[at + 2:]]
        self.assertIn("words of two shots", self.wrong(both)[-1])


class Numbers(unittest.TestCase):
    def failed(self, plan=PLAN, readme=README, forms=Forms()):
        return [line for right, line in subtitles.numbers(plan, readme, forms) if not right]

    def test_the_numbers_of_the_plan_are_those_of_the_readme(self):
        self.assertEqual(self.failed(), [])
        self.assertEqual(self.failed(forms=EVERYTHING), [])

    def test_the_readme_has_another_number(self):
        # The 127 ms are said in the cut of 165 seconds only: in the film they stand on the drawing of 2:23.
        for old, new, shot in (("sent up to 127 ms after", "sent up to 131 ms after", "1:55"),
                               ("**9 of 10 came out, but only 2 or 3 of the ten", "**9 of 10 came out, but only 2 or 4 of the ten", "2:34")):
            with self.subTest(new=new):
                found = self.failed(readme=changed(README, old, new))
                self.assertTrue(any(f"the shot at {shot}, said" in line for line in found), found)

    def test_the_words_have_another_number(self):
        found = self.failed(plan=changed(PLAN, "The five-copy comparison stopped eleven", "The five-copy comparison stopped ten"))
        self.assertEqual(len(found), 1, found)
        self.assertIn("film, the shot at 2:34, said", found[0])

    def stored(self, change):
        """The stored run of the harmless changes with one thing changed, in the place of the real one."""
        result = json.loads((subtitles.ROOT / subtitles.FAULTS).read_text(encoding="utf-8"))
        change(result)
        folder = Path(self.enterContext(tempfile.TemporaryDirectory(prefix="faults-")))
        (folder / "run.json").write_text(json.dumps(result), encoding="utf-8")
        return mock.patch.object(subtitles, "FAULTS", str(folder / "run.json"))

    def test_the_harmless_changes_are_counted_in_the_stored_run_of_their_day_and_not_in_the_readme(self):
        # A later run changes the README's sentence. The film names the day of its run, so nothing of it turns red.
        readme = changed(changed(README, "but 11 of 20 harmless", "but 10 of 20 harmless"), "asked about 8 more", "asked about 9 more")
        self.assertEqual(self.failed(readme=readme), [])

    def test_a_stored_run_that_counts_otherwise_is_red_wherever_the_film_has_its_numbers(self):
        def one_more_asked(result):
            with_journeys = (line["comparison_with_the_owners_journeys"]["overall"] for line in result["lines"] if line["id"].startswith("H"))
            next(overall for overall in with_journeys if overall["says"] in ("failed", "unsure"))["says"] = "asks"
        with self.stored(one_more_asked):
            found = self.failed()
        for place in ("film, the shot at 1:43, on the screen", "film, the shot at 2:34, said", "film, the shot at 2:34, on the screen",
                      "165, the shot at 1:35, said", "165, the shot at 1:35, on the screen"):
            self.assertTrue(any(line.startswith(place) for line in found), (place, found))

    def test_each_of_the_three_counts_is_counted_alone(self):
        # One harmless change fewer is stopped, or one fewer is asked about, or the one that came through is not in the run:
        # each time the other two counts stay as the film says them.
        def says(line):
            return line["comparison_with_the_owners_journeys"]["overall"]

        def first(result, was):
            return next(line for line in result["lines"] if line["id"].startswith("H") and says(line)["says"] == was)
        for count, change in (("stopped", lambda result: says(first(result, "failed")).update(says="same")),
                              ("asked", lambda result: says(first(result, "asks")).update(says="same")),
                              ("all", lambda result: result["lines"].remove(first(result, "same")))):
            with self.subTest(count=count), self.stored(change):
                found = self.failed()
                self.assertTrue(any(line.startswith("film, the shot at 2:34, said") for line in found), found)

    def test_the_day_that_the_film_names_is_the_day_of_the_stored_run(self):
        with self.stored(lambda result: result.update(date="2026-12-23T16:22:00Z")):
            found = self.failed()
        for place in ("film, the shot at 1:43, on the screen", "film, the shot at 2:34, on the screen", "165, the shot at 1:35, on the screen"):
            self.assertTrue(any(line.startswith(place) and "23 December" in line for line in found), (place, found))
        # The voice names no day, so it is still right.
        self.assertFalse(any(", said" in line for line in found), found)
        found = self.failed(plan=changed(PLAN, "In a test on 24 December it also stopped", "In a test on 25 December it also stopped"))
        self.assertEqual(len(found), 1, found)
        self.assertIn("film, the shot at 1:43, on the screen", found[0])

    def test_a_stored_run_that_is_not_there_is_red_and_not_skipped(self):
        with mock.patch.object(subtitles, "FAULTS", "evidence/faults/results/no-such-run.json"):
            found = self.failed()
        self.assertGreaterEqual(len(found), 5, found)
        self.assertTrue(all("no-such-run.json can't be read" in line for line in found), found)

    def test_the_screen_has_another_number(self):
        found = self.failed(plan=changed(PLAN, '"15 of the 31 scenes ran on virtax, 16 without it.', '"16 of the 31 scenes ran on virtax, 16 without it.'))
        self.assertTrue(any("on the screen" in line for line in found), found)

    def test_a_number_that_nobody_compares(self):
        for words in ("Seven people use it.", "It has 7 pages."):
            with self.subTest(words=words):
                found = self.failed(plan=changed(PLAN, '"Each branch is a version.', f'"Each branch is a version. {words}'))
                self.assertEqual(len(found), 1, found)
                self.assertIn("nobody compares", found[0])

    def test_the_readme_has_lost_the_sentence(self):
        self.assertTrue(any("no such sentence" in line for line in self.failed(readme=changed(README, "sent up to 127 ms after the answer", "sent later"))))

    def test_a_row_of_the_table_that_fits_nothing_any_more(self):
        with mock.patch.object(subtitles, "COMPARED", (*subtitles.COMPARED, ("<n> elephants", "<n> of 10 survived"))):
            self.assertEqual(self.failed(), ["the plan has no such words any more: <n> elephants"])


class Program(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory(prefix="subtitles-")
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        (self.folder / "bin").mkdir()
        for name, text in (("ffprobe", FFPROBE), ("ffmpeg", FFMPEG)):
            (self.folder / "bin" / name).write_text(text)
            (self.folder / "bin" / name).chmod(0o755)
        self.film, self.out = self.folder / "in.mp4", self.folder / "out.mp4"
        self.film.write_text("a film")

    def run_it(self, *arguments, **environment):
        env = os.environ | {"PATH": f"{self.folder / 'bin'}:{os.environ['PATH']}", "FOLDER": str(self.folder)} | environment
        done = subprocess.run([sys.executable, "-I", HERE / "subtitles.py", *map(str, arguments)], capture_output=True, text=True, env=env, timeout=60)
        return done.returncode, done.stdout + done.stderr

    def make(self, *arguments):
        code, text = self.run_it("make", self.folder / "made", *arguments)
        self.assertEqual(code, 0, text)
        return self.folder / "made", text

    def test_make_writes_both_files_and_the_forms_and_replaces_nothing(self):
        made, text = self.make("--with", "leaf", "--lost", 2, 90, "--pause", "switch=17,2.5")
        self.assertEqual(sorted(file.name for file in made.iterdir()), ["film-165.srt", "film.srt", "forms.json"])
        self.assertEqual(json.loads((made / "forms.json").read_text()), {"on": ["leaf"], "lost": [2, 90], "not_ended": False, "pauses": {"switch": [17.0, 2.5]}})
        self.assertIn("   with leaf:", text.replace("  with", "   with"))
        self.assertIn("without kill:", text)
        self.assertIn("lost 2 of 90: from the command line", text)
        self.assertRegex((made / "film.srt").read_text(), r"\A1\n00:00:00,000 --> 00:00:0\d,\d{3}\nWishtree\.")
        before = (made / "film.srt").read_bytes()
        code, text = self.run_it("make", made)
        self.assertEqual((code, (made / "film.srt").read_bytes()), (2, before), text)
        self.assertIn("nothing is replaced", text)

    def test_make_ends_with_1_when_a_number_is_wrong_and_still_shows_it(self):
        readme = self.folder / "README.md"
        readme.write_text(changed(README, "sent up to 127 ms after", "sent up to 131 ms after"))
        code, text = self.run_it("--readme", readme, "make", self.folder / "made")
        self.assertEqual(code, 1, text)
        self.assertRegex(text, r"FAILED  film, the shot at 2:23, on the screen: .*127")
        self.assertRegex(text, r"FAILED  165, the shot at 1:55, said: .*127")

    def test_check_reads_the_file_again_in_the_forms_it_was_made_in(self):
        made, _ = self.make("--with", "leaf")
        self.assertEqual(self.run_it("check", "film", made / "film.srt")[0], 0)
        (made / "film.srt").write_text(changed((made / "film.srt").read_text(), "It can sleep while nobody uses it.", "It sleeps while nobody uses it."))
        code, text = self.run_it("check", "film", made / "film.srt")
        self.assertEqual(code, 1)
        self.assertIn("other words than in the plan", text)
        (made / "forms.json").unlink()
        self.assertEqual(self.run_it("check", "film", made / "film.srt")[0], 2)

    def test_check_finds_a_time_that_somebody_moved(self):
        made, _ = self.make()
        text = (made / "film.srt").read_text()
        third = re.findall(r"(\S+) --> ", text)[2]
        (made / "film.srt").write_text(changed(text, f"{third} --> ", "00:00:01,500 --> "))
        code, text = self.run_it("check", "film", made / "film.srt")
        self.assertEqual(code, 1)
        self.assertIn("it begins before the one above it ends", text)

    def test_check_is_red_when_the_plan_changed_after_the_file_was_made(self):
        made, _ = self.make()
        plan = self.folder / "DEMO.md"
        shorter = changed(changed(PLAN, "| 2:23 to 2:34 |", "| 2:23 to 2:33 |"), "| 2:34 to 2:54 |", "| 2:33 to 2:54 |")
        for why, new in (("not inside of its shot", shorter), ("other words than in the plan", changed(PLAN, "Both are red on our page.\" | `evidence", "Both are on our page.\" | `evidence"))):
            with self.subTest(why=why):
                plan.write_text(new)
                code, text = self.run_it("--plan", plan, "check", "film", made / "film.srt")
                self.assertEqual(code, 1, text)
                self.assertIn(why, text)

    def burnt(self, *more, forms=("--pause", "switch=17,2.4"), **environment):
        made, _ = self.make(*forms)
        return self.run_it("burn", "film", made / "film.srt", self.film, self.out, *more, **environment)

    def test_burn_puts_each_one_where_its_shot_has_room(self):
        code, text = self.burnt()
        self.assertEqual((code, self.out.read_text()), (0, "whole\n"), text)
        given = (self.folder / "all.ass").read_text()
        # The mistake's drawing has its lowest 130 lines free, the four windows have a strip there.
        self.assertRegex(given, r"Dialogue: 0,0:00:00\.00,0:00:0\d\.\d\d,low,,0,0,0,,Wishtree\.")
        self.assertRegex(given, r",low,,0,0,0,,We planted a mistake")
        self.assertRegex(given, r",above,,0,0,0,,One school app")
        self.assertRegex(given, r",above,,0,0,0,,Now the app itself")
        # "Send my wish" is pressed where a subtitle stands above the strip: the one that begins before the press stands right
        # of the button, and the next one of that shot is in the middle again.
        self.assertRegex(given, r"Dialogue: 0,0:00:31\.00,0:00:3\d\.\d\d,beside,,0,0,0,,A test program plays a parent")
        self.assertRegex(given, r",above,,0,0,0,,The AI writes the change")
        self.assertEqual(given.count(",beside,,"), 1)
        above, beside = (re.search(rf"^Style: {name},(.*)$", given, re.M)[1].split(",") for name in ("above", "beside"))
        self.assertEqual([at for at, (one, other) in enumerate(zip(above, beside)) if one != other], [18])  # only MarginL
        # The terminal is a take too: the line about who was killed stands in its strip.
        self.assertRegex(given, r",above,,0,0,0,,A test program made of")
        self.assertIn("ass=all.ass", (self.folder / "ffmpeg.said").read_text())
        self.assertFalse(list(self.folder.glob("*.part.mp4")))

    def test_the_other_cut_shows_the_same_take_and_keeps_its_button_free_too(self):
        made, _ = self.make("--pause", "switch=17,2.4", "--lost", 2, 90)
        code, text = self.run_it("burn", "165", made / "film-165.srt", self.film, self.out)
        self.assertEqual(code, 0, text)
        given = (self.folder / "all.ass").read_text()
        self.assertRegex(given, r"Dialogue: 0,0:00:35\.00,0:00:\d\d\.\d\d,beside,,0,0,0,,A test program plays a parent")
        self.assertRegex(given, r",above,,0,0,0,,The AI writes the change")
        self.assertEqual(given.count(",beside,,"), 1)

    def test_burn_begins_where_the_piece_of_film_begins(self):
        code, text = self.burnt("--from", 62)
        self.assertEqual(code, 0, text)
        lines = [line for line in (self.folder / "all.ass").read_text().splitlines() if line.startswith("Dialogue")]
        self.assertRegex(lines[0], r"^Dialogue: 0,0:00:00\.00,.*Now the app itself")

    def test_burn_refuses_what_is_not_finished(self):
        code, text = self.burnt(forms=())
        self.assertEqual(code, 2)
        self.assertIn("this is still open", text)
        self.assertFalse((self.folder / "ffmpeg.said").exists(), "ffmpeg was started")
        code, text = self.run_it("burn", "165", self.folder / "made/film-165.srt", self.film, self.out)
        self.assertEqual(code, 2)
        self.assertIn("N of M", text)

    def test_burn_refuses_a_file_that_failed(self):
        made, _ = self.make("--pause", "switch=17,2.4")
        (made / "film.srt").write_text((made / "film.srt").read_text().replace("hostile", "friendly"))
        code, text = self.run_it("burn", "film", made / "film.srt", self.film, self.out)
        self.assertEqual((code, self.out.exists()), (1, False), text)

    def test_burn_refuses_a_film_of_another_size(self):
        code, text = self.burnt(SIZE="1280,720")
        self.assertEqual((code, self.out.exists()), (2, False))
        self.assertIn("is not 1920x1080: 1280,720", text)

    def test_burn_replaces_nothing(self):
        self.out.write_text("an older film")
        code, text = self.burnt()
        self.assertEqual((code, self.out.read_text()), (2, "an older film"))
        self.assertIn("nothing is replaced", text)

    def test_a_film_that_ffmpeg_did_not_finish_has_no_name_of_a_film(self):
        code, text = self.burnt(FFMPEG_FAILS="yes")
        self.assertEqual((code, self.out.exists()), (2, False))
        self.assertIn("ffmpeg failed", text)

    def test_a_sign_that_ffmpeg_reads_as_a_command_is_refused(self):
        with self.assertRaisesRegex(Wrong, "as a command"):
            subtitles.as_ass([Cue(0, 2, "a {b}")], PLAN, "film", Forms())


if __name__ == "__main__":
    unittest.main()
