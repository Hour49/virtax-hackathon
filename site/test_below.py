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
        self.assertEqual((len(below.the_kill()["steps"]), below.the_kill()["then"]), (12, 10))
        self.assertEqual(below.against(), {"survived": [6, 10], "harmless": [7, 12, 20], "right": [2, 3, 10]})

    def test_an_attack_that_went_through(self):
        self.changed("GOLDEN", "    ok  NoPass, all defences on: gets nothing", "FAILED  NoPass, all defences on: gets nothing")
        with self.assertRaises(Exception) as caught:
            below.scenes()
        self.assertIn(type(caught.exception).__name__, ("Missing", "Refused"))

    def test_a_kill_run_that_has_not_passed(self):
        self.changed("KILL", "ended with: 0", "ended with: 1")
        with self.assertRaisesRegex(Missing, "has not passed"):
            below.the_kill()

    def test_after_the_first_kill_it_did_not_go_back(self):
        self.changed("KILL", "after going back: the release, the gate and the columns: wanted and got 'release-1 ", "after going back: the release, the gate and the columns: wanted and got 'release-2 ")
        with self.assertRaisesRegex(Missing, "the releases were"):
            below.the_kill()

    def test_a_killed_switch_with_a_step_that_today_has_not(self):
        with mock.patch.object(below, "steps_then", return_value=["begin", "something else", "switch"]):
            with self.assertRaisesRegex(Missing, "steps that today's has not"):
                below.the_kill()

    def test_the_sentences_of_the_kill_say_what_the_run_says(self):
        """What the page says after a kill, against the checks of the run: which release is live, and who has what."""
        page = (below.HERE / "src/below.ts").read_text(encoding="utf-8")
        run = below.KILL.read_text(encoding="utf-8")
        self.assertIn("The old app is live, and everybody has the version that they had.", page)
        self.assertRegex(run, r"(?m)^    ok  after going back: the release, the gate and the columns: wanted and got 'release-1 ")
        self.assertIn("goes on. The new app is live.", page)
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
