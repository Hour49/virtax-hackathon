"""Tests below.py: `python3 site/test_below.py` (no virtax, no browser, no package)."""
import collections
import json
import re
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import below  # noqa: E402
from story import Missing  # noqa: E402


class Below(unittest.TestCase):
    def changed(self, name, old, new):
        """The file under this name in below.py, with one thing changed."""
        path = getattr(below, name)
        text = path.read_text(encoding="utf-8")
        self.assertGreaterEqual(text.count(old), 1, old)
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        copy = Path(folder.name) / path.name
        copy.write_text(text.replace(old, new), encoding="utf-8")
        patch = mock.patch.object(below, name, copy)
        patch.start()
        self.addCleanup(patch.stop)

    def test_it_is_what_the_results_give(self):
        made = {"scenes": below.scenes(), "kill": below.the_kill(), "against": below.against()}
        self.assertEqual(json.loads(below.OUT.read_text(encoding="utf-8")), made)

    def test_the_numbers_in_the_sentences(self):
        scenes = below.scenes()
        states = collections.Counter(scene["state"] for scene in scenes)
        self.assertEqual((states["stopped"], states["still-works"], states["not-shown"]), (26, 2, 3))
        self.assertEqual((sum(s["virtax"] for s in scenes), sum(not s["virtax"] for s in scenes)), (15, 16))
        self.assertEqual(len(below.the_kill()["steps"]), 12)
        self.assertEqual(below.against(), {"survived": [6, 10], "harmless": [7, 12, 20], "rightOnVirtax": [3, 4, 10], "right": [2, 3, 10]})

    def test_two_are_stopped_without_showing_by_what_and_one_was_not_tried_in_these_runs(self):
        """The one is X4b, another machine's address. It ran on virtax elsewhere (evidence/doorman/results) and got nothing, so the page may not say \"never\"."""
        held = [scene["held"] for scene in below.scenes() if scene["state"] == "not-shown"]
        self.assertEqual(sorted(words.split(":")[0].split(",")[0] for words in held), ["Gets nothing", "Not tried", "Stopped"])
        ran = [scene["virtax"] for scene in below.scenes() if not scene["held"].startswith("Not tried")]
        self.assertEqual((ran.count(True), ran.count(False)), (15, 15))
        self.assertNotIn("never tried", (below.HERE / "index.html").read_text(encoding="utf-8"))

    def test_an_attack_that_went_through(self):
        self.changed("GOLDEN", "    ok  NoPass, all defences on: gets nothing", "FAILED  NoPass, all defences on: gets nothing")
        with self.assertRaises(Exception) as caught:
            below.scenes()
        self.assertIn(type(caught.exception).__name__, ("Missing", "Refused"))

    def test_a_kill_run_that_has_not_passed(self):
        self.changed("KILL", "ended with: 0", "ended with: 1")
        with self.assertRaisesRegex(Missing, "has not passed"):
            below.the_kill()

    def test_the_newest_run_of_three_killed_todays_twelve_steps_at_three_places(self):
        stored = sorted(path.name for path in below.KILL.parent.glob("kill-switch-*[0-9].txt"))
        self.assertEqual((len(stored), stored[-1]), (3, below.KILL.name))
        for name in stored:
            self.assertRegex((below.KILL.parent / name).read_text(encoding="utf-8"), r"(?m)^ended with: 0$", name)
        kill = below.the_kill()
        self.assertEqual([kill["steps"][place] for place in kill["killed"]], ["stand still", "switch", "let saves in"])
        self.assertEqual(kill["saves"], [93, 132, 204])

    def test_a_kill_whose_step_the_run_does_not_say(self):
        self.changed("KILL", "ok  the ledger was at this step: wanted and got 'switch: started'", "ok  something else")
        with self.assertRaisesRegex(Missing, "2 kills with a step"):
            below.the_kill()

    def test_after_the_kill_in_the_pause_the_new_app_is_live(self):
        self.changed("KILL", "after the pause: the release, the gate and the columns: wanted and got 'release-1 ", "after the pause: the release, the gate and the columns: wanted and got 'release-2 ")
        with self.assertRaisesRegex(Missing, "the releases were"):
            below.the_kill()

    def test_after_the_kill_before_the_mark_it_did_not_go_back(self):
        self.changed("KILL", "after going back: the release, the gate and the columns: wanted and got 'release-1 ", "after going back: the release, the gate and the columns: wanted and got 'release-2 ")
        with self.assertRaisesRegex(Missing, "the releases were"):
            below.the_kill()

    def test_a_killed_switch_with_other_steps_than_the_page_has(self):
        steps = below.steps_then()
        for then in (steps[:4] + steps[5:], [*steps, "something else"], steps[::-1]):
            with mock.patch.object(below, "steps_then", return_value=then), self.assertRaisesRegex(Missing, "other steps than the one on the page"):
                below.the_kill()

    def test_the_sentences_of_the_kill_say_what_the_run_says(self):
        """What the page says after a kill, against the checks of the run: which release is live, and who has what."""
        page = (below.HERE / "src/below.ts").read_text(encoding="utf-8")
        run = below.KILL.read_text(encoding="utf-8")
        self.assertIn("The old app is live, and everybody has the version that they had.", page)
        # The run asks for everybody's version only after the first two kills. So the words after a kill past the mark don't speak of it.
        self.assertNotIn("after going forward: everybody has the version", run)
        for way in ("the pause", "going back"):
            self.assertRegex(run, rf"(?m)^    ok  after {way}: the release, the gate and the columns: wanted and got 'release-1 ")
            self.assertRegex(run, rf"(?m)^    ok  after {way}: everybody has the version that they had: ")
        self.assertIn("goes on. The new app is live.", page)
        # The run counts after each restart, while people go on saving. So no number is one of saves answered before a kill.
        self.assertIn("We counted after the restart: each of ${saves[n]} answered saves was there once.", page)
        self.assertNotIn("answered until then", page)
        for way in ("the pause", "going back", "going forward"):
            self.assertRegex(run, rf"control has repaired the switch and is ready\n(?:(?!THE SCRIPT STARTS).*\n)*    ok  after {way}: each of \d+ answered saves is there once")
        # How our script helped each kill to hit: the first one by stopping the server, the others by holding the database at that step.
        self.assertIn("n === 0 ? 'our script had stopped the server first' : 'our script held the database here'", page)
        self.assertLess(run.index("THE SCRIPT STOPPED control FIRST (SIGSTOP)"), run.index("control ended by kill -9"))
        kill = below.the_kill()
        self.assertEqual(re.findall(r'THE SCRIPT HOLDS THE DATABASE at the step "(.+?)"', run), [kill["steps"][place] for place in kill["killed"][1:]])
        self.assertNotIn("Everybody has release", page)

    def test_every_attack_has_plain_words_and_a_wall(self):
        """The page stops with an error if a name is missing in src/walls.ts. This says it before anybody opens the page."""
        plain = re.findall(r"^  '((?:[^'\\]|\\')+)': \['(room|door|page)', '", (below.HERE / "src/walls.ts").read_text(encoding="utf-8"), re.M)
        walls = {name.replace("\\'", "'"): wall for name, wall in plain}
        scenes = below.scenes()
        self.assertEqual(set(walls), {scene["words"] for scene in scenes})
        self.assertEqual(collections.Counter(walls.values()), {"room": 11, "door": 16, "page": 4})
        still = {walls[scene["words"]] for scene in scenes if scene["state"] == "still-works"}
        self.assertEqual(still, {"door", "page"})


    def test_an_attack_that_works_says_what_it_does(self):
        """None of them gets anybody's data. So their lines end behind the wall, with these words, and not at other people's data."""
        walls = (below.HERE / "src/walls.ts").read_text(encoding="utf-8")
        does = re.findall(r"'((?:[^'\\]|\\')+)': \['[^']+', '[^']+'\]", re.search(r"const DOES.*", walls)[0])
        self.assertEqual({name.replace("\\'", "'") for name in does}, {scene["words"] for scene in below.scenes() if scene["state"] == "still-works"})
        self.assertIn("if (beyond > 0.02 && s.does.length) {", (below.HERE / "src/below.ts").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
