"""Tests fill.py on the stored files of live runs 7 and 8: `python3 evidence/site/test_fill.py` (no Docker, no virtax, no browser).

Run 7 has not passed and has no fourth person, so the real page must be refused for it. Run 8 has passed with all
four, and stored no page of anybody, so the real page is refused for it too, until its pictures can come from it.
The folder of stored pages that lets it through is made here, with empty files, and says nothing about virtax.
The page "Try to break it" is made here by evidence/break-it/page, from the results that are in the repository.
"""
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
EVIDENCE = HERE.parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import fill  # noqa: E402

RUN_7 = (EVIDENCE / "golden-2/results/golden-2-2026-12-24-131008.txt").read_text(encoding="utf-8")
RUN_8 = (EVIDENCE / "golden-2/results/golden-2-2026-12-24-150835.txt").read_text(encoding="utf-8")
TEMPLATE = (HERE / "index.template.html").read_text(encoding="utf-8")
EVERY = [f"{person}-{when}.html" for person in fill.PEOPLE for when in ("before", "after")]
# Every line that a rule reads. Without any one of them nothing may be written.
NEEDED = {
    "the head's command": r"^command: .*\n",
    "the head's commit": r"^commit: .*\n",
    "the head's date": r"^date: .*\n",
    "the head's virtax": r"^virtax: .*\n",
    "the head's computer": r"^computer: .*\n",
    "which AI": r"^\s+the AI: .*\n",
    "the saves during the switch": r"^\s+a save during the switch waited .*\n",
    "the end of the update": r"^\s*\d+ ms  Done over Switched\n",
    "whether the owner was asked": r"^\s+the owner was asked: .*\n",
    "the update's record": r'^\{"id":.*\n',
    "the looks": r"^\s+in the whole run: .*\n",
    "the saves at the end": r"^.*at the end: each of \d+ answered saves is there once\n",
    "the count of checks": r"^\d+ checks, \d+ failed, \d+ s\n",
    "how it ended": r"^ended with: \d+\n",
}


def break_it():
    """The page "Try to break it", made from the stored results that the repository has today."""
    with tempfile.TemporaryDirectory(prefix="fill-") as name:
        out = pathlib.Path(name) / "break-it.html"
        made = subprocess.run([EVIDENCE / "break-it/page", "--out", out, "--golden", EVIDENCE / "golden-3/results/golden-3-2026-12-24-054254.txt",
                               "--attacks", EVIDENCE / "attacks/results/live-2026-12-24-0625.json", "--attacks", EVIDENCE / "attacks/results/offline-2026-12-24-1507.json"],
                              capture_output=True, text=True, env=os.environ | {"PYTHONDONTWRITEBYTECODE": "1"})
        assert made.returncode == 0, made.stderr
        return out.read_text(encoding="utf-8")


BREAK_IT = break_it()
# The same page with one card less: one of the two scenes of X9. The older results can't make a page any more.
ONE_LESS = re.sub(r'<article[^>]*data-attack="X9"[^>]*>.*?</article>', "", BREAK_IT, count=1, flags=re.S)


class Filled:
    """One call of the program, as somebody would type it. `shown` are the files in the folder of stored pages."""

    def __init__(self, run, *flags, template=TEMPLATE, page=BREAK_IT, shown=None):
        with tempfile.TemporaryDirectory(prefix="fill-") as name:
            folder = pathlib.Path(name)
            (folder / "run.txt").write_text(run, encoding="utf-8")
            (folder / "template.html").write_text(template, encoding="utf-8")
            (folder / "break-it.html").write_text(page, encoding="utf-8")
            if shown is not None:
                (folder / "shown").mkdir()
                for file in shown:
                    (folder / "shown" / file).touch()
                flags = (*flags, "--shown", folder / "shown")
            done = subprocess.run([sys.executable, "-B", HERE / "fill.py", "--run", folder / "run.txt", "--break-it", folder / "break-it.html",
                                   "--template", folder / "template.html", "--out", folder / "index.html", *flags], capture_output=True, text=True)
            self.code, self.said = done.returncode, done.stdout + done.stderr
            self.page = (folder / "index.html").read_text(encoding="utf-8") if (folder / "index.html").exists() else None


class Reads(unittest.TestCase):
    def test_the_counts_of_run_7_are_those_of_its_file(self):
        run = fill.read(RUN_7)
        self.assertEqual((run["saves"], run["saves_there"]), (114, True))
        self.assertEqual((run["looks"], run["broken"], run["broken_as"]), (1028, 2, ["409", "502"]))
        self.assertEqual((run["switch_saves"], run["switch_not_saved"], run["asked"]), (18, 0, ["missed-deadlines", "put-away"]))
        self.assertEqual((run["checks"], run["failed"], run["ended"]), (35, 1, 1))
        self.assertEqual(run["failed_checks"], ["nobody saw a broken page"])
        self.assertEqual((run["day"], run["virtax_version"], run["ai"]), ("24 December 2026", "0.1.19", "claude"))

    def test_the_counts_of_run_8_are_those_of_its_file(self):
        run = fill.read(RUN_8)
        self.assertEqual((run["saves"], run["saves_there"]), (33, True))
        self.assertEqual((run["looks"], run["broken"], run["broken_as"]), (500, 0, []))
        self.assertEqual(run["notes"], {"told-of-the-update": 1, "asked-to-wait": 0, "asked-to-open-again": 0})
        self.assertEqual((run["switch_saves"], run["switch_not_saved"], run["asked"]), (15, 0, ["missed-deadlines", "put-away"]))
        self.assertEqual((run["checks"], run["failed"], run["ended"], run["failed_checks"]), (42, 0, 0, []))
        self.assertEqual((run["day"], run["virtax_version"], run["ai"], run["busy"], run["changed"]), ("24 December 2026", "0.1.19", "claude", True, False))

    def test_what_became_of_each_person(self):
        people = fill.read(RUN_7)["people"]
        self.assertEqual({who: (they["became"], they.get("tries")) for who, they in people.items()},
                         {"teacher-1": ("rebuilt", 2), "parent-1": ("rebuilt", 1), "parent-2": ("kept", 3), "teacher-2": ("main", None)})
        people = fill.read(RUN_8)["people"]
        self.assertEqual({who: (they["wish"], they["became"], they.get("tries")) for who, they in people.items()},
                         {"teacher-1": ("missed-deadlines", "rebuilt", 2), "parent-1": ("put-away", "rebuilt", 1),
                          "parent-2": ("this-week", "kept", 3), "pupil-3": ("handed-in", "carried_over", 1), "teacher-2": (None, "main", None)})

    def test_a_kind_of_look_that_the_page_has_no_words_for_is_an_error(self):
        other = RUN_8.replace("told-of-the-update 409: 1", "asked-for-a-password 401: 1")
        self.assertNotEqual(other, RUN_8)
        with self.assertRaisesRegex(fill.Missing, "no words for these kinds of looks: asked-for-a-password"):
            fill.read(other)


class Writes(unittest.TestCase):
    def test_run_7_is_refused_as_the_real_page_and_nothing_is_written(self):
        filled = Filled(RUN_7, shown=EVERY)
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("the run has not passed: 34 of 35 checks", filled.said)
        self.assertIn("not in the run: pupil-3", filled.said)

    def test_without_any_line_that_a_rule_needs_nothing_is_written_also_as_a_draft(self):
        for name, pattern in NEEDED.items():
            with self.subTest(name):
                without, count = re.subn(pattern, "", RUN_8, flags=re.M)
                self.assertEqual(count, 1, "the test's own pattern")
                filled = Filled(without, "--draft")
                self.assertEqual((filled.code, filled.page), (2, None), filled.said)

    def test_a_draft_of_run_7_keeps_the_bar_and_says_why(self):
        filled = Filled(RUN_7, "--draft")
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn('<p class="draft">Draft, not published: the run has not passed: 34 of 35 checks; not in the run: pupil-3;'
                      ' the run stored no page for the pictures.', filled.page)
        for words in ("<b>114 of 114</b>", '<li class="against"><b>2 of 1,028</b> looks at a page showed an error: a 409 and a 502</li>',
                      '<li class=""><b>18 of 18</b> saves that came during the switch itself got the answer “saved”</li>',
                      "<li><b>2 of 3</b> wishes of the run came along to the new release. 1 stayed on its old version, which was tested with the new data first</li>",
                      "on virtax 0.1.19 in a VM on a desktop PC, on 24 December 2026 (commit <code>6e3604e</code>), with a real AI",
                      " The run had 1 more person with a wish, counted here and not shown.",
                      "<strong>Written again by the AI</strong><br>The AI wrote the change again for the new release. Its check passed at try 2."
                      " The new version looked different from the old one, so the owner was asked first.",
                      "<strong>Keeps the old version</strong><br>3 tries for the new release failed the check of this wish.",
                      "<strong>Got the new release</strong>", "<strong>Not in this run</strong>"):
            self.assertIn(words, filled.page)
        self.assertNotIn("{{", filled.page)

    def test_a_draft_of_run_8_has_its_counts_and_no_time(self):
        filled = Filled(RUN_8, "--draft")
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn('<p class="draft">Draft, not published: the run stored no page for the pictures.', filled.page)
        for words in ('<li class=""><b>33 of 33</b> saves that got an answer during the update were there afterwards, each once</li>',
                      '<li class=""><b>0 of 500</b> looks at a page showed an error, all through the update. 1 showed the note that the app is newer now</li>',
                      '<li class=""><b>15 of 15</b> saves that came during the switch itself got the answer “saved”</li>',
                      "<li><b>3 of 4</b> wishes of the run came along to the new release. 1 stayed on its old version, which was tested with the new data first</li>",
                      "Three ways through one update",
                      "on virtax 0.1.19 in a VM on a desktop PC, on 24 December 2026 (commit <code>4970c17</code>), with a real AI and invented people."
                      " The run had 1 more person with a wish, counted here and not shown.",
                      "A test program pressed the owner's buttons: “Begin”, and the yes when the owner was asked about 2 versions that looked different."
                      " We publish no time of this run: the computer was busy with other work.",
                      "<strong>Came along by itself</strong><br>The change still fitted the new release. Its check passed there, and nobody asked the AI.",
                      "<strong>Written again by the AI</strong><br>The AI wrote the change again for the new release. Its check passed at try 2."
                      " The new version looked different from the old one, so the owner was asked first.",
                      "<strong>Keeps the old version</strong><br>3 tries for the new release failed the check of this wish.",
                      "<strong>Got the new release</strong>", "They are not from that run"):
            self.assertIn(words, filled.page)
        # No time of the run, in any unit: its head says that they are not for publishing. And no count of its checks.
        body = re.sub(r"<style>.*?</style>", "", filled.page, flags=re.S)
        for time in ("274", "275", "4.6", "5 min", "1628", "1.6 s", "280 ms", "0.3 s", "438", "42 of 42", "checks"):
            self.assertNotIn(time, body, time)
        self.assertNotIn("{{", filled.page)

    def test_the_page_never_says_that_nobody_sees_a_broken_page(self):
        # A general claim, and run 7 saw two. The page says what one run counted.
        for run in (RUN_7, RUN_8):
            self.assertNotIn("broken page", Filled(run, "--draft").page)

    def test_the_real_page_is_refused_for_run_8_while_no_page_of_the_run_is_stored(self):
        for shown, why in ((None, "the run stored no page for the pictures"), (EVERY[1:], "the run's stored pages lack pupil-3-before.html")):
            with self.subTest(why):
                filled = Filled(RUN_8, shown=shown)
                self.assertEqual((filled.code, filled.page), (2, None), filled.said)
                self.assertIn(why, filled.said)

    def test_the_real_page_has_no_bar_and_refuses_a_mark_that_waits(self):
        waits = Filled(RUN_8, shown=EVERY)
        self.assertEqual((waits.code, waits.page), (2, None), waits.said)
        self.assertIn("still has a mark that waits", waits.said)
        filled = Filled(RUN_8, shown=EVERY, template=re.sub(r' ?<span class="wait">[^<]*</span>(?!\s*marks)', "", TEMPLATE))
        self.assertEqual(filled.code, 0, filled.said)
        self.assertNotIn('class="draft"', filled.page)
        self.assertNotIn('class="wait"', filled.page)
        for words in ("<b>33 of 33</b>", "<b>0 of 500</b>", "The pictures are the pages that this run stored"):
            self.assertIn(words, filled.page)
        self.assertNotIn("containers", filled.page.split('data-block="break-it"')[0])

    def test_a_run_that_is_not_golden_2_live_writes_nothing(self):
        other = RUN_8.replace("command:  apps/control/tests/golden-2-live.sh", "command:  apps/control/tests/another.sh")
        filled = Filled(other, "--draft")
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("a test program pressed the owner's buttons", filled.said)

    def test_the_counts_of_the_attacks_are_those_of_the_cards_of_the_page(self):
        for page, counts in ((ONE_LESS, ("28", "24", "3", "1")), (BREAK_IT, ("29", "25", "3", "1"))):
            with self.subTest(scenes=counts[0]):
                filled = Filled(RUN_8, "--draft", page=page)
                self.assertEqual(filled.code, 0, filled.said)
                scenes, shown, not_shown, still = counts
                for words in (f"We attacked as one in {scenes} attack scenes", f"For {shown} of them we", f"<b>{shown}</b> stopped, and each works again",
                              f"<b>{not_shown}</b> where no run shows what stops them", f'<li class="against"><b>{still}</b> still works</li>',
                              f"All {scenes} scenes, with their switches"):
                    self.assertIn(words, filled.page)

    def test_a_card_of_the_template_that_the_page_does_not_have_so_writes_nothing(self):
        for page in (BREAK_IT.replace('data-attack="X11c" data-state="still-works"', 'data-attack="X11c" data-state="stopped"'), "<html></html>"):
            filled = Filled(RUN_8, "--draft", page=page)
            self.assertEqual((filled.code, filled.page), (2, None), filled.said)

    def test_a_template_with_a_mark_that_no_rule_fills_writes_nothing(self):
        filled = Filled(RUN_8, "--draft", template=TEMPLATE.replace("{{saves_count}}", "{{saves_cuont}}"))
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("{{saves_cuont}}", filled.said)


if __name__ == "__main__":
    unittest.main()
