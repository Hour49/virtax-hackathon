"""Tests fill.py on the stored files of live runs 7 and 8: `python3 evidence/site/test_fill.py` (no Docker, no virtax, no browser).

Run 7 has not passed and has no fourth person, so the real page must be refused for it. Run 8 has passed with all
four, and stored no page of anybody, so the real page is refused for it too. What lets a run through is made here
from run 8: the two lines with which a later run says that it kept the pages (KEPT), and a folder of empty files
beside the run's file. That says nothing about virtax. PAGES is run 8 as a run writes it when the test program
goes through the owner's own pages.
The page "Try to break it" is made here by evidence/break-it/page, from the results that are in the repository.
"""
import html
import json
import os
import pathlib
import re
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from contextlib import closing

HERE = pathlib.Path(__file__).resolve().parent
EVIDENCE = HERE.parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import fill  # noqa: E402

RUN_7 = (EVIDENCE / "golden-2/results/golden-2-2026-12-24-131008.txt").read_text(encoding="utf-8")
RUN_8 = (EVIDENCE / "golden-2/results/golden-2-2026-12-24-150835.txt").read_text(encoding="utf-8")
RUN_12 = (EVIDENCE / "golden-2/results/golden-2-2026-12-24-181506.txt").read_text(encoding="utf-8")
RUN_17 = (EVIDENCE / "golden-2/results/golden-2-2026-12-25-091235.txt").read_text(encoding="utf-8")
# The filmed run: a script moved a pointer over the owner's pages in a browser.
FILMED = (EVIDENCE / "golden-2/results/golden-2-2026-12-25-041815.txt").read_text(encoding="utf-8")
TEMPLATE = (HERE / "index.template.html").read_text(encoding="utf-8")
NAME_7, NAME_8, NAME_9 = "golden-2-2026-12-24-131008", "golden-2-2026-12-24-150835", "golden-2-2026-12-24-160230"
EVERY = [f"{person}-{when}.html" for person in fill.PEOPLE for when in ("before", "after")]


def changed(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new)


def counted(text):
    """The run with as many checks in its sum as it has lines of them: for a test that takes such a line away or adds one, and is about another rule."""
    checks = len(re.findall(r"^(?:    ok|FAILED)  ", text, re.M))
    return re.sub(r"^\d+(?= checks, )", str(checks), text, flags=re.M)


RUN_13 = (EVIDENCE / "golden-2/results/golden-2-2026-12-24-210426.txt").read_text(encoding="utf-8")


def only_read(text, *wishes, parts=("line", "record")):
    """The run as it would be if every test of these wishes had passed, and nobody could do their checks to the end with live data: the
    owner's line as apps/control/tests/golden_2/live/owner.rs writes it, and the update's record as the ledger keeps it."""
    pressed = 'left "I have read this" to the pointer' if text == FILMED else 'pressed "I have read this" 1 times'
    row = re.search(r'^\{"id":.*"versions":.*\}$', text, re.M)[0]
    record = json.loads(row)
    for wish in wishes:
        line = f"            {wish}: ASKED TO READ that nobody saw it with live data (journey check, step 2, on /messages), {pressed}\n"
        if "line" in parts:
            text, times = re.subn(rf"^ +{wish}: asked .*\n", lambda _: line, text, flags=re.M)
            text = text if times else re.sub(r"^(?= +missed-deadlines: asked )", lambda _: line, text, count=1, flags=re.M)
        built = record["versions"][wish]["tries"]["last"]["built"]
        built["found"]["comparison"], built["owner"] = "passed", {"by": "teacher-2", "is_fine": True}
        built["not_seen"]["check_step"] = "journey check, step 2, on /messages"
    return changed(text, row, json.dumps(record, ensure_ascii=False, separators=(",", ":"))) if "record" in parts else text


def last_built(text, **wishes):
    """The run with other facts in the update's record about the last build of these wishes, each part added to what is there."""
    row = re.search(r'^\{"id":.*"versions":.*\}$', text, re.M)[0]
    record = json.loads(row)
    for wish, parts in wishes.items():
        built = record["versions"][wish]["tries"]["last"]["built"]
        for part, facts in parts.items():
            built[part] = (built.get(part) or {}) | facts
    return changed(text, row, json.dumps(record, ensure_ascii=False, separators=(",", ":")))


# Run 8, saying what a run says that kept each person's page (the lines as golden-2-live.sh prints them since).
KEPT = counted(changed(changed(RUN_8, "== the owner begins the update", "    ok  the page and the style sheet of each person are kept, before the update\n== the owner begins the update"),
               "    ok  it has switched, and everything is cleared up\n",
               "    ok  it has switched, and everything is cleared up\n    ok  the page and the style sheet of each person are kept, after the update\n"))
# Run 8, with the two lines of a run in which the test program went through the owner's pages.
PAGES = changed(changed(RUN_8, "    ok  it has begun\n", '    ok  the owner presses "Begin" on their page\n'),
                "    ok  the owner says yes to each question\n", "    ok  the owner looks at the pages of each question and says yes there\n")
# The stored run of golden path 1 on virtax, and the wishes that it stored beside it.
NAME_WISH = "golden-1-2026-12-24-174950"
WISH = (EVIDENCE / f"golden-1/results/{NAME_WISH}.txt").read_text(encoding="utf-8")
WISHES = (EVIDENCE / f"golden-1/results/{NAME_WISH}-wishes.json").read_text(encoding="utf-8")
# The second one, with another sentence.
NAME_WISH_2 = "golden-1-2026-12-24-183109"
WISH_2 = (EVIDENCE / f"golden-1/results/{NAME_WISH_2}.txt").read_text(encoding="utf-8")
WISHES_2 = (EVIDENCE / f"golden-1/results/{NAME_WISH_2}-wishes.json").read_text(encoding="utf-8")
BOTH_WISHES = ("<p>Our server has taken a new wish from its sentence to the yes in two of two runs on virtax, all on 24 December 2026, with two sentences: "
               "“Show me one page with everything for this week.” and “Show me one page with what my child still has to hand in.” "
               "In each run two people asked for the wish: one kept it, and one said no and stayed on the main app. An AI wrote each change, and test programs made the clicks. "
               "None of them is the run of this page, and two runs say little about other wishes.</p>")
# The stored run in which a wish of our own server then met an update. It lies in the folder of the runs above.
NAME_THEN = "wish-update-2026-12-25-005217"
THEN = (EVIDENCE / f"golden-1/results/{NAME_THEN}.txt").read_text(encoding="utf-8")
EVENTS = (EVIDENCE / f"golden-1/results/{NAME_THEN}/events.json").read_text(encoding="utf-8")
LEDGER = (EVIDENCE / f"golden-1/results/{NAME_THEN}-ledger.json").read_text(encoding="utf-8")
MACHINES = re.compile(r'  <figure class="machines">.*?</figure>\n', re.S)
THEN_WORDS = ("<p>Once, on 25 December 2026, a wish that our server had built went on through an update in the same installation on virtax: "
              "“Show me one page with what my child still has to hand in.” Its code no longer worked on the new release, so the AI wrote it again, and after the owner's yes it came along. "
              "That is one run, and not the one of this page: we chose the sentence and knew the release, and test programs were the people and the owner.</p>")
NEVER_ASKED = "    ok  missed-deadlines: the owner was never asked about the build with the planted mistake: wanted and got 'yes'\n"


def wishes(change):
    """The stored wishes with one thing changed."""
    value = json.loads(WISHES)
    change(value)
    return json.dumps(value)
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
    "how the update was begun": r"^    ok  it has begun\n",
    "how the owner said yes": r"^    ok  the owner says yes to each question\n",
    "how it ended": r"^ended with: \d+\n",
}


def break_it():
    """The page "Try to break it", made from the stored results that the repository has today."""
    with tempfile.TemporaryDirectory(prefix="fill-") as name:
        out = pathlib.Path(name) / "break-it.html"
        made = subprocess.run([EVIDENCE / "break-it/page", "--out", out, "--golden", EVIDENCE / "golden-3/results/golden-3-2026-12-24-054254.txt",
                               "--attacks", EVIDENCE / "attacks/results/live-2026-12-24-0625.json", "--attacks", EVIDENCE / "attacks/results/offline-2026-12-24-2246.json"],
                              capture_output=True, text=True, env=os.environ | {"PYTHONDONTWRITEBYTECODE": "1"})
        assert made.returncode == 0, made.stderr
        return out.read_text(encoding="utf-8")


BREAK_IT = break_it()
# The same page with one card less: one of the two scenes of X9. The older results can't make a page any more.
ONE_LESS = re.sub(r'<article[^>]*data-attack="X9"[^>]*>.*?</article>', "", BREAK_IT, count=1, flags=re.S)

# Run 8, saying of git's version of Cai's wish what runs 12 to 14 say: only the step of the check that fails for every version.
LATER_STEP_ONLY = re.sub(r'("this-week":.*?"failures":\{"1":\{"check_failed":\{"version":1,)"scene":1,"step":3,"operation":"expect_status","reason":"expectation_failed","observed":\{[^}]*"status":502',
                         r'\1"scene":4,"step":2,"operation":"submit","reason":"not_found","observed":{"path":"/new-assignment","status":200', RUN_8)
assert LATER_STEP_ONLY != RUN_8


class Filled:
    """One call of the program, as somebody would type it. `shown` are the files in the folder of stored pages, which
    lies beside the run's file under its name with "-shown", or under the name `shown_as`. `beside` are other stored
    runs in the folder of this one: the name of each, and what it says. `wish` is what the run of golden path 1 says, and
    `its_wishes` what it stored beside it (None: no such file). A run called NAME_THEN gets the other files that it stored, with
    `events` in the place of virtax's events and `ledger` in that of our ledger if they are given."""

    def __init__(self, run, *flags, template=TEMPLATE, page=BREAK_IT, shown=None, shown_as=None, named=NAME_8, beside=None, wish=None, its_wishes=WISHES, events=None, ledger=None):
        with tempfile.TemporaryDirectory(prefix="fill-") as name:
            folder = pathlib.Path(name)
            (folder / f"{named}.txt").write_text(run, encoding="utf-8")
            for other, said in (beside or {}).items():
                (folder / (other if other.endswith(".json") else f"{other}.txt")).write_text(said, encoding="utf-8")
            if NAME_THEN in (beside or {}):
                (folder / NAME_THEN).mkdir()
                (folder / NAME_THEN / "events.json").write_text(EVENTS if events is None else events, encoding="utf-8")
                (folder / f"{NAME_THEN}-ledger.json").write_text(LEDGER if ledger is None else ledger, encoding="utf-8")
                (folder / NAME_THEN / "owner.said").write_bytes((EVIDENCE / f"golden-1/results/{NAME_THEN}/owner.said").read_bytes())
            shown_as = shown_as or f"{named}-shown"
            if wish is not None:
                (folder / f"{NAME_WISH}.txt").write_text(wish, encoding="utf-8")
                if its_wishes is not None:
                    (folder / f"{NAME_WISH}-wishes.json").write_text(its_wishes, encoding="utf-8")
                flags = (*flags, "--wish-run", folder / f"{NAME_WISH}.txt")
            (folder / "template.html").write_text(template, encoding="utf-8")
            (folder / "break-it.html").write_text(page, encoding="utf-8")
            if shown is not None:
                (folder / shown_as).mkdir()
                for file in shown:
                    (folder / shown_as / file).touch()
                flags = (*flags, "--shown", folder / shown_as)
            done = subprocess.run([sys.executable, "-B", HERE / "fill.py", "--run", folder / f"{named}.txt", "--break-it", folder / "break-it.html",
                                   "--template", folder / "template.html", "--out", folder / "index.html", *flags], capture_output=True, text=True)
            self.code, self.said = done.returncode, done.stdout + done.stderr
            self.page, self.lost = ((folder / file).read_text(encoding="utf-8") if (folder / file).exists() else None for file in ("index.html", "404.html"))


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
                filled = Filled(counted(without), "--draft")
                self.assertEqual((filled.code, filled.page), (2, None), filled.said)
                self.assertNotIn("lines of checks", filled.said)

    def test_a_run_with_a_line_of_a_check_less_or_more_than_its_sum_writes_nothing_also_as_a_draft(self):
        """Somebody cut a line out, or the file is not whole. The check that is gone may be the one that failed."""
        line = "    ok  it has switched, and everything is cleared up\n"
        for text, lines in ((changed(RUN_8, line, ""), 41), (changed(RUN_8, line, line * 2), 43)):
            with self.subTest(lines=lines):
                filled = Filled(text, "--draft")
                self.assertEqual((filled.code, filled.page), (2, None), filled.said)
                self.assertIn(f"the sum says 42 checks, and there are {lines} lines of checks", filled.said)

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
                      " It looked different from the old version, so it needed the owner&#x27;s yes, and a test program gave it.",
                      "<strong>Keeps the old version</strong><br>3 tries failed this wish&#x27;s check.",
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
                      "<p>The whole update has passed once.</p>",
                      "The numbers are those of the last run that passed, on virtax 0.1.19 in a VM on a desktop PC, on 24 December 2026 (commit <code>4970c17</code>), with a real AI and invented people."
                      " The run had 1 more person with a wish, counted here and not shown.",
                      "<strong>Came along by itself</strong><br>The change still fitted the new release. Its check passed there, and nobody asked the AI.",
                      "<strong>Written again by the AI</strong><br>The AI wrote the change again for the new release. Its check passed at try 2."
                      " It looked different from the old version, so it needed the owner&#x27;s yes, and a test program gave it.",
                      "<strong>Keeps the old version</strong><br>3 tries failed this wish&#x27;s check.",
                      "<strong>Got the new release</strong>", "They are not from that run"):
            self.assertIn(words, filled.page)
        # No time of the run, in any unit: its head says that they are not for publishing. And no count of its checks.
        body = re.sub(r"<style>.*?</style>", "", filled.page, flags=re.S)
        for time in ("274", "275", "4.6", "5 min", "1628", "1.6 s", "280 ms", "0.3 s", "438", "42 of 42", "checks"):
            self.assertNotIn(time, body, time)
        self.assertNotIn("{{", filled.page)

    def test_the_page_says_that_the_outcomes_were_known_before(self):
        """Beside the claim. That each wish ended the same way in the earlier test is what the stored files of that test say."""
        moved = {"missed-deadlines": "first-test-2/run/wish-01", "this-week": "first-test-2/run/wish-03", "handed-in": "fourth-wish/run/wish-11"}
        ways = {"ai": "rebuilt", None: "kept", "merge": "carried_over"}
        said = {wish: ways[json.loads((EVIDENCE / folder / "move/result.json").read_text(encoding="utf-8"))["moved_by"]] for wish, folder in moved.items()}
        self.assertEqual(fill.KNOWN, said)
        known = "we had tried these wishes with this release before"
        page = Filled(RUN_8, "--draft").page
        self.assertIn('<p class="soft limits">Pictures of one run, nothing is live. We wrote the three sentences, an AI wrote the changes before this run, and '
                      f"{known}: they ended the same way.</p>", page)
        self.assertIn("nobody asked the AI. We chose this wish with the release known, so that one comes along by itself.", page)
        run = fill.read(RUN_8)
        run["people"]["parent-2"]["became"] = "rebuilt"
        self.assertEqual(fill.known_words(run), f"{known}.")
        run["people"]["parent-2"]["wish"] = "another"
        with self.assertRaisesRegex(fill.Missing, "KNOWN.*another"):
            fill.known_words(run)

    def test_a_check_that_a_right_version_can_not_pass_is_named_as_our_fault(self):
        """The step of the frozen check looks for a label that the first release has and the second has not."""
        [((wish, scene, step), _)] = fill.OUR_CHECK.items()
        self.assertEqual(wish, "this-week")
        fields = json.loads((EVIDENCE / "first-test-2/run/wish-03/build-1/check.json").read_text(encoding="utf-8"))["scenes"][scene - 1]["steps"][step - 1]["submit"]["fields"]
        self.assertIn("Deadline", [field["label"] for field in fields])
        pages = [(EVIDENCE.parent / "guests" / app / "pages/new-assignment.php").read_text(encoding="utf-8") for app in ("class-app", "class-app-v2")]
        self.assertEqual(["'Deadline'" in page for page in pages], [True, False])
        stays = "The old version was tested"
        ours = f"3 tries failed this wish's check. It would have stopped a right version too: it typed into “Deadline”, a field that the release had renamed. That fault is ours. {stays}"
        # The card is short. That our check was not all is said in the small text, and of the run that stored it.
        each = "In this run each try of Cai's wish stopped at the field that the release renamed"
        here = "Git's version of Cai's wish also had a page that was unavailable (502)."
        before = "In earlier runs git's version of Cai's wish, the same as here, also had a page that was unavailable (502)."
        asked = "about 2 versions that looked different."
        [build] = fill.GITS_VERSION_BROKE
        for run, card, small in ((RUN_8, ours, f"{asked} {here} We publish no time"),
                                 # As runs 12 to 15 say it: our server passes over the 502, because a later step really fails.
                                 (LATER_STEP_ONLY, ours, f"{asked} {each}. {before} We publish no time"),
                                 (FILMED, ours, f"{asked} {each}, and the AI wrote the same text twice. {before} We publish no time"),
                                 # The run itself says it, and then it doesn't matter which build it was.
                                 (RUN_8.replace(build, "0" * 64), ours, f"{asked} {here} We publish no time"),
                                 (RUN_8.replace('"scene":4,"step":2', '"scene":4,"step":1'), f"3 tries failed this wish's check. {stays}", f"{asked} We publish no time")):
            with self.subTest(small):
                page = html.unescape(Filled(run, "--draft").page)
                self.assertIn(card, page)
                self.assertIn(small, page)

    def test_the_small_text_names_people_as_their_cards_do(self):
        for person, name in fill.NAMES.items():
            card = re.search(rf'data-person="{person}">.*?<div class="bar"><b>(\S+) ', TEMPLATE, re.S)
            self.assertEqual(card[1], name)

    def test_nothing_is_written_if_nobody_knows_whether_gits_version_had_a_broken_page(self):
        """The run names only the label, and git's version is another one than the one that we know."""
        [build] = fill.GITS_VERSION_BROKE
        filled = Filled(LATER_STEP_ONLY.replace(build, "0" * 64), "--draft")
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("GITS_VERSION_BROKE", filled.said)

    def test_gits_version_that_broke_is_the_one_of_the_stored_runs(self):
        """Run 10 says of this build that git made it, and of the first try, which had it, that a page answered 502. Runs 13 and 14 had the same build."""
        [build] = fill.GITS_VERSION_BROKE
        for name, says_so in (("163738", True), ("210426", False), ("232151", False)):
            run = EVIDENCE / f"golden-2/results/golden-2-2026-12-24-{name}"
            rows = [json.loads(line.split(" ", 2)[2]) for line in pathlib.Path(f"{run}-steps.txt").read_text(encoding="utf-8").splitlines() if re.match(r"\d+ this-week \{", line)]
            firsts = [row["tries"]["last"]["built"] for row in rows if row["tries"]["number"] == 1 and "built" in row["tries"]["last"]]
            with self.subTest(name):
                self.assertEqual({(first["build"], first["how"]) for first in firsts}, {(build, "carried_over")})
                self.assertEqual(rows[-1]["failures"]["1"]["check_failed"]["observed"]["status"] == 502, says_so)

    def test_the_same_text_twice_is_said_only_if_one_build_was_tested_twice(self):
        for name, times in (("150835", 0), ("210426", 1), ("232151", 1)):
            text = (EVIDENCE / f"golden-2/results/golden-2-2026-12-24-{name}.txt").read_text(encoding="utf-8")
            with self.subTest(name):
                self.assertEqual(fill.gits_words(fill.read(text)).count("the AI wrote the same text twice."), times)

    def test_one_answer_that_was_tested_in_two_rounds_is_not_the_same_text_twice(self):
        """A round without a clear answer is done again and costs no try. So there are more rounds than tries then."""
        text = (EVIDENCE / "golden-2/results/golden-2-2026-12-24-232151.txt").read_text(encoding="utf-8")
        run = re.sub(r'("this-week":\{"tries":\{"parent":null,"number":)3', r"\g<1>2", text)
        self.assertNotEqual(run, text)
        read = fill.read(run)
        self.assertIn("2 tries failed this wish's check", fill.outcome("parent-2", read)[2])
        self.assertIn("(502)", fill.gits_words(read))
        self.assertNotIn("same text twice", fill.gits_words(read))

    def test_a_version_that_needed_the_owners_yes_says_who_gave_it(self):
        yes = "so it needed the owner&#x27;s yes, and a test program gave it."
        self.assertEqual(Filled(RUN_8, "--draft").page.count(yes), 1)

    def test_the_page_never_says_that_nobody_sees_a_broken_page(self):
        # A general claim, and run 7 saw two. The page says what one run counted.
        for run in (RUN_7, RUN_8):
            self.assertNotIn("broken page", Filled(run, "--draft").page)

    def test_the_real_page_is_refused_for_run_8_while_no_page_of_the_run_is_stored(self):
        for shown, why in ((None, "the run stored no page for the pictures"), (EVERY[1:], "the run's stored pages lack pupil-3-before.html"),
                           (EVERY, "the run's file does not say that it kept each person's page")):
            with self.subTest(why):
                filled = Filled(RUN_8, shown=shown)
                self.assertEqual((filled.code, filled.page), (2, None), filled.said)
                self.assertIn(why, filled.said)

    def test_the_real_page_needs_both_lines_of_the_run_about_the_pages_it_kept(self):
        for when in ("before", "after"):
            with self.subTest(when):
                filled = Filled(counted(changed(KEPT, f"    ok  the page and the style sheet of each person are kept, {when} the update\n", "")), shown=EVERY)
                self.assertEqual((filled.code, filled.page), (2, None), filled.said)
                self.assertIn("does not say that it kept each person's page", filled.said)

    def test_the_real_page_is_refused_for_pages_that_do_not_lie_beside_the_runs_file(self):
        filled = Filled(KEPT, shown=EVERY, shown_as="another-run-shown")
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn(f"the stored pages are not the folder beside the run's file ({NAME_8}-shown)", filled.said)

    def test_the_real_page_has_no_bar_no_mark_that_waits_and_nothing_that_is_not_there_yet(self):
        filled = Filled(KEPT, shown=EVERY)
        self.assertEqual(filled.code, 0, filled.said)
        for words in ('class="draft"', 'class="wait"', "waits for", "The film", "served from containers", "{{"):
            self.assertNotIn(words, filled.page)
        for words in ("The pictures are the pages that this run stored, before the update and after it.", "<h3>Try it yourself</h3><p>Make a wish, try it, and keep it or not", "<pre>demo/start</pre>", "The test after that is real. Any other wish comes back at once, with the reason.", "Containers stand in for virtax, and our program's memory for the database, so it shows the product and nothing about isolation, memory or speed.", "<h3>Our tests and attacks</h3><p>On Linux, with at least Rust, a C compiler (gcc), Python 3, Docker and jq. The second one also needs the browsers of <code>evidence/browser</code>.", "<h3>The repository</h3>",
                      '<li class=""><b>33 of 33</b> saves that got an answer during the update were there afterwards, each once</li>'):
            self.assertIn(words, filled.page)

    def test_a_page_for_unknown_addresses_is_written_beside_the_front_page_and_only_with_it(self):
        filled = Filled(KEPT, shown=EVERY)
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn("<h1>This address does not exist</h1>", filled.lost)
        # It is served at any address, also below a folder: it loads nothing, and its one link begins at the top.
        self.assertEqual(re.findall(r'(?:href|src|srcset|action)="([^"]*)"', filled.lost), ["/"])
        self.assertNotRegex(filled.lost, r"<script|<link|<img|url\(|@import")
        # The same colours as the front page, light and dark.
        colours = [line for line in TEMPLATE.splitlines() if ":root{" in line]
        self.assertEqual((len(colours), [line for line in filled.lost.splitlines() if ":root{" in line]), (2, colours))
        refused = Filled(RUN_7, shown=EVERY)
        self.assertEqual((refused.code, refused.page, refused.lost), (2, None, None), refused.said)

    def test_the_real_page_of_run_10_is_written_from_the_files_that_the_repository_has(self):
        """From the stored runs up to run 12, which did not pass: a run that is stored later does not change this test."""
        stored, last = EVIDENCE / "golden-2/results", "golden-2-2026-12-24-181506"
        with tempfile.TemporaryDirectory(prefix="fill-") as name:
            folder = pathlib.Path(name)
            (folder / "runs").mkdir()
            for file in stored.iterdir():
                if file.name[:len(last)] <= last:
                    (folder / "runs" / file.name).symlink_to(file)
            (folder / "wishes").mkdir()
            for file in (EVIDENCE / "golden-1/results").iterdir():
                if file.is_file() and file.name[:len(NAME_WISH_2)] <= NAME_WISH_2:
                    (folder / "wishes" / file.name).symlink_to(file)
            run = folder / "runs/golden-2-2026-12-24-163738.txt"
            (folder / "break-it.html").write_text(BREAK_IT, encoding="utf-8")
            done = subprocess.run([sys.executable, "-B", HERE / "fill.py", "--run", run, "--break-it", folder / "break-it.html", "--template", HERE / "index.template.html",
                                   "--out", folder / "index.html", "--shown", run.with_name(run.stem + "-shown"),
                                   "--wish-run", folder / "wishes" / f"{NAME_WISH}.txt"], capture_output=True, text=True)
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            page = html.unescape((folder / "index.html").read_text(encoding="utf-8"))
        for words in ("<p>The whole update has passed twice, and failed once in between by a mistake of ours. 7 earlier runs did not pass. 1 later run did not pass: 1 of its 685 looks at a page showed an error page, and every answered save was there. Not counted in these: 2 runs with mistakes that we planted. One of them got to its end with every check ok: both planted mistakes were stopped before anybody had them.</p>",
                      BOTH_WISHES,
                      "The numbers are those of the last run that passed, on virtax 0.1.19 in a VM on a desktop PC, on 24 December 2026 (commit <code>412e0ef</code>), with a real AI and invented people.",
                      "<b>36 of 36</b>", "<b>0 of 580</b>", "1 showed the note that the app is newer now", "<b>15 of 15</b>", "<b>3 of 4</b>",
                      "A test program sent the clicks through the owner's real pages: “Begin”, and the yes when the owner was asked about 2 versions that looked different.",
                      "The pictures are the pages that this run stored, before the update and after it.",
                      "<strong>Came along by itself</strong>", "<strong>Written again by the AI</strong>", "<strong>Keeps the old version</strong>", "<strong>Got the new release</strong>"):
            self.assertIn(words, page)
        for words in ('class="draft"', 'class="wait"', "{{"):
            self.assertNotIn(words, page)

    def test_the_real_page_of_run_13_is_written_from_the_files_that_the_repository_has(self):
        """From the stored runs up to run 13: a run that is stored later does not change this test."""
        stored, last = EVIDENCE / "golden-2/results", "golden-2-2026-12-24-210426"
        with tempfile.TemporaryDirectory(prefix="fill-") as name:
            folder = pathlib.Path(name)
            (folder / "runs").mkdir()
            for file in stored.iterdir():
                if file.name[:len(last)] <= last:
                    (folder / "runs" / file.name).symlink_to(file)
            run = folder / f"runs/{last}.txt"
            (folder / "break-it.html").write_text(BREAK_IT, encoding="utf-8")
            done = subprocess.run([sys.executable, "-B", HERE / "fill.py", "--run", run, "--break-it", folder / "break-it.html", "--template", HERE / "index.template.html",
                                   "--out", folder / "index.html", "--shown", run.with_name(run.stem + "-shown")], capture_output=True, text=True)
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            page = html.unescape((folder / "index.html").read_text(encoding="utf-8"))
        for words in ("<p>The whole update has passed 3 times, and failed twice in between: once by a mistake of ours, and once because our server waited for a busy disk. "
                      "In that run 1 of its 685 looks at a page showed an error page, and every answered save was there. "
                      "One normal run with the repair, and the ledger on another disk, has passed, which does not prove that the cause is gone. 7 earlier runs did not pass. Not counted in these: 2 runs",
                      "(commit <code>28955c4</code>)", "<b>31 of 31</b>", "<b>0 of 590</b>", "<b>3 of 4</b>", "release before: they ended the same way",
                      "3 tries failed this wish's check. It would have stopped a right version too",
                      "and the AI wrote the same text twice. In earlier runs git's version of Cai's wish, the same as here, also had a page that was unavailable (502)."):
            self.assertIn(words, page)
        self.assertNotIn("later run", page)

    def test_a_run_whose_owner_did_not_say_yes_to_each_question_writes_nothing(self):
        """Since run 13 the check says only that the owner answered. What they said is in the line of each wish."""
        run_13 = (EVIDENCE / "golden-2/results/golden-2-2026-12-24-210426.txt").read_text(encoding="utf-8")
        said = re.search(r"^ +put-away: asked .*, said yes,", run_13, re.M)[0]
        for text, words in ((run_13, None), (changed(run_13, said, said.replace("said yes", "said no")), "said yes to: missed-deadlines"), (changed(run_13, said, ""), "said yes to: missed-deadlines")):
            filled = Filled(text, "--draft")
            self.assertEqual(filled.code, 2 if words else 0, filled.said)
            self.assertIn(words or "", filled.said)

    def test_a_filmed_run_says_that_the_pointer_pressed_and_needs_its_yes_for_each_wish(self):
        """There the program that looks at each question leaves the button to the pointer, and the pointer's yes is a check of its own."""
        said = "    ok  the owner has said yes on their page, with the pointer of the take: put-away: wanted and got 'teacher-2 true'\n"
        for text, words in ((FILMED, None), (counted(changed(FILMED, said, "")), "said yes to: missed-deadlines"),
                            (changed(FILMED, said, said.replace("got 'teacher-2 true'", "got 'teacher-2 false'")), "said yes to: missed-deadlines")):
            filled = Filled(text, "--draft")
            self.assertEqual(filled.code, 2 if words else 0, filled.said)
            self.assertIn(words or "", filled.said)

    def test_a_wish_that_was_only_read_is_not_told_as_one_that_looked_different(self):
        """Made from two stored runs (#451): no run on virtax has had such a wish yet."""
        looked, whole = " It looked different from the old version, so it needed the owner's yes, and a test program gave it.", "whose whole check nobody could do with the live data"
        card = " With the live data nobody could do its whole check, so the owner had to read that first, and a test program pressed the button."
        for run in (RUN_13, FILMED):
            one, both = (Filled(only_read(run, *wishes), "--draft") for wishes in (("missed-deadlines",), ("missed-deadlines", "put-away")))
            self.assertEqual((one.code, both.code), (0, 0), one.said + both.said)
            one, both = html.unescape(one.page), html.unescape(both.page)
            self.assertIn(", and the yes when the owner was asked about one version that looked different, and “I have read this” about one version " + whole + ".", one)
            self.assertIn("“Begin”, and “I have read this” about 2 versions " + whole + ".", both)
            self.assertEqual((one.count(card), one.count(looked), both.count(looked)), (1, 0, 0))
            self.assertNotIn("that looked different", both)
            self.assertNotIn(card, html.unescape(Filled(run, "--draft").page))

    def test_a_wish_that_came_along_by_itself_can_be_only_read_too(self):
        text = only_read(RUN_13, "handed-in").replace("asks-the-owner missed-deadlines put-away\n", "asks-the-owner handed-in missed-deadlines put-away\n")
        filled = Filled(text, "--draft")
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn("nobody asked the AI. With the live data nobody could do its whole check, so the owner had to read that first,", html.unescape(filled.page))

    def test_a_wish_that_looked_different_and_whose_check_nobody_could_do_is_told_as_both(self):
        """The owner is asked about the page as always, and reads the step beside that question (spec 05). There is no second button."""
        looked = " It looked different from the old version, so it needed the owner's yes, and a test program gave it."
        unseen = " With the live data nobody could do its whole check, and the owner's page said so beside that question."
        step = {"not_seen": {"check_step": "journey check, step 2, on /messages"}}
        for wishes, words in ((("missed-deadlines",), "2 versions that looked different, one of them with a check that nobody could do to its end with the live data."),
                              (("missed-deadlines", "put-away"), "2 versions that looked different, each with a check that nobody could do to its end with the live data.")):
            for run in (RUN_13, FILMED):
                filled = Filled(last_built(run, **{wish: step for wish in wishes}), "--draft")
                self.assertEqual(filled.code, 0, filled.said)
                page = html.unescape(filled.page)
                self.assertIn(f"and the yes when the owner was asked about {words}", page)
                self.assertEqual((page.count(looked + unseen), page.count(unseen)), (1, 1))
                self.assertNotIn("I have read this", page)
        self.assertNotIn(unseen, html.unescape(Filled(RUN_13, "--draft").page))
        # One of each kind: one page looked different, and the other wish was only read.
        filled = Filled(last_built(only_read(RUN_13, "put-away"), **{"missed-deadlines": step}), "--draft")
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn("about one version that looked different, with a check that nobody could do to its end with the live data, "
                      "and “I have read this” about one version whose whole check nobody could do with the live data.", html.unescape(filled.page))

    def test_a_wish_that_came_along_by_itself_says_that_it_looked_different_too(self):
        text = RUN_13.replace("asks-the-owner missed-deadlines put-away\n", "asks-the-owner handed-in missed-deadlines put-away\n")
        line = re.search(r"^ +missed-deadlines: asked .*\n", text, re.M)[0]
        text = changed(text, line, line.replace("missed-deadlines", "handed-in") + line)
        yes = {"found": {"comparison": "looks_different"}, "owner": {"by": "teacher-2", "is_fine": True}}
        filled = Filled(last_built(text, **{"handed-in": yes | {"not_seen": {"check_step": "journey check, step 2, on /messages"}}}), "--draft")
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn("nobody asked the AI. It looked different from the old version, so it needed the owner's yes, and a test program gave it. "
                      "With the live data nobody could do its whole check, and the owner's page said so beside that question.", html.unescape(filled.page))

    def test_a_wish_whose_check_proves_nothing_is_not_told_as_one_that_looked_different(self):
        """The product asks the owner about it too (`Doubt::Check`), and the page has no words for that."""
        for comparison in ("passed", "looks_different"):
            filled = Filled(last_built(RUN_13, **{"put-away": {"found": {"own_check": "looks_different", "comparison": comparison}}}), "--draft")
            self.assertEqual((filled.code, filled.page), (2, None), filled.said)
            self.assertIn("the check of put-away proves nothing", filled.said)

    def test_the_kill_in_the_pause_that_three_pages_tell_of_is_in_the_ledger_of_that_kill(self):
        """The ledger as it was at the kill: the database stood still, and no backup was asked for yet."""
        for page, said in (("end-it/build", "in that pause, just before the snapshot was asked for. We chose that moment, and the script had stopped the server first."),
                           ("break-it/page", "in that pause, just before the backup was asked for. We chose that moment, and the script had stopped the server first."),
                           ("site/index.template.html", "in that pause, just before the backup was asked for, and the script had stopped the server first.")):
            self.assertEqual((EVIDENCE / page).read_text(encoding="utf-8").count(said), 1, page)
        with closing(sqlite3.connect(f"file:{EVIDENCE}/kill-switch/results/kill-switch-2026-12-28-194438-killed-pause.ledger?mode=ro&immutable=1", uri=True)) as ledger:
            [(state, rest)] = ledger.execute("SELECT state, rest FROM operations WHERE kind = 'updates/switch'")
        steps = [(step["name"], step["state"]) for step in json.loads(rest)["steps"]]
        self.assertEqual((state, len(steps)), ("open", 12))
        self.assertEqual(steps[4:8], [("stand still", "started"), ("take the point", "waiting"), ("wait for the point", "waiting"), ("go on", "waiting")])

    def test_the_third_run_with_kills_says_the_numbers_of_the_page(self):
        run = (EVIDENCE / "kill-switch/results/kill-switch-2026-12-28-194438.txt").read_text(encoding="utf-8")
        page = (EVIDENCE / "site/index.template.html").read_text(encoding="utf-8")
        self.assertRegex(run, r"(?m)^ended with: 0$")
        saves = [re.findall(rf"(?m)^    ok  after {way}: each of (\d+) answered saves is there once: ", run) for way in ("the pause", "going back", "going forward")]
        self.assertEqual([len(found) for found in saves], [1, 1, 1])
        self.assertIn("We counted after each restart, and each answered save was there once: {}, then {}, then {} in all.".format(*(found[0] for found in saves)), page)
        self.assertEqual([len(re.findall(rf"(?m)^    ok  after {way}: everybody has the version that they had: ", run)) for way in ("the pause", "going back", "going forward")], [1, 1, 0])
        self.assertEqual(run.count("THE SCRIPT STOPPED control FIRST (SIGSTOP)"), 1)
        self.assertEqual(run.count("THE SCRIPT HOLDS THE DATABASE at the step"), 2)

    def test_nothing_is_written_if_lines_and_record_name_other_wishes_or_nobody_pressed(self):
        lines, records = (only_read(RUN_13, "put-away", parts=(part,)) for part in ("line", "record"))
        both, pointer = only_read(RUN_13, "put-away"), only_read(FILMED, "put-away")
        said = "    ok  the owner has said yes on their page, with the pointer of the take: put-away: wanted and got 'teacher-2 true'\n"
        for text, words in ((lines, "by its record the owner had to read about no wish, and by its lines about put-away"),
                            (records, "by its record the owner had to read about put-away, and by its lines about no wish"),
                            (changed(both, ', pressed "I have read this" 1 times', ""), "said yes to: missed-deadlines"),
                            (counted(changed(pointer, said, "")), "said yes to: missed-deadlines")):
            filled = Filled(text, "--draft")
            self.assertEqual((filled.code, filled.page), (2, None), filled.said)
            self.assertIn(words, filled.said)

    def test_a_run_that_failed_by_a_cause_that_is_repaired_says_the_cause_and_how_many_passed_since(self):
        run_12, last = "golden-2-2026-12-24-181506", "golden-2-2026-12-25-120000"
        broke = ("once because our server waited for a busy disk. In that run 1 of its 685 looks at a page showed an error page, and every answered save was there.")
        # The run's own file says where its ledger was. On another disk, the repair is not the only difference.
        moved, same = (changed(RUN_8, "\nbeside: ", f"\nfolder:   the run's own, with the ledger, was in {folder}\nbeside: ")
                       for folder in ("/data/virtax/tmp (/dev/nvme1n1p1)", "/tmp (/dev/nvme0n1p2)"))
        between, gone = "golden-2-2026-12-25-090000", "passed, which does not prove that the cause is gone."
        for run, beside, words in ((same, {}, f"twice, and failed once in between: {broke} One normal run with the repair has {gone}"),
                                   (moved, {}, f"twice, and failed once in between: {broke} One normal run with the repair, and the ledger on another disk, has {gone}"),
                                   (same, {between: same}, f"3 times, and failed once in between: {broke} 2 normal runs with the repair have {gone}"),
                                   (moved, {between: moved}, f"3 times, and failed once in between: {broke} 2 normal runs with the repair, and the ledger on another disk, have {gone}")):
            with self.subTest(words[-120:]):
                filled = Filled(run, "--draft", named=last, beside={NAME_8: RUN_8, run_12: RUN_12} | beside)
                self.assertEqual(filled.code, 0, filled.said)
                self.assertIn(f"<p>The whole update has passed {words}</p>", filled.page)
        # One run of each kind: the page has no words for that.
        filled = Filled(moved, "--draft", named=last, beside={NAME_8: RUN_8, run_12: RUN_12, between: same})
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("1 of the 2 runs since then had their ledger on another disk", filled.said)
        # Its own lines have to say what people saw. If they don't, nothing is written.
        filled = Filled(RUN_8, "--draft", named=last, beside={NAME_8: RUN_8, run_12: RUN_12.replace("    ok  ", "FAILED  ", 1)})
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn(f"{run_12} failed by a known cause (REPAIRED), and its own lines don't say what people saw", filled.said)

    def test_the_real_page_refuses_a_mark_that_waits(self):
        waits = Filled(KEPT, shown=EVERY, template=changed(TEMPLATE, "<h3>Try it yourself</h3>", '<h3>Try it yourself</h3><span class="wait">waits for something</span>'))
        self.assertEqual((waits.code, waits.page), (2, None), waits.said)
        self.assertIn("still has a mark that waits", waits.said)

    def test_the_sentence_about_the_owners_buttons_follows_the_lines_of_the_run(self):
        asked = ", and the yes when the owner was asked about 2 versions that looked different."
        for run, words in ((RUN_8, "A test program called what the owner's buttons call: “Begin”" + asked),
                           (PAGES, "A test program sent the clicks through the owner's real pages: “Begin”" + asked),
                           (FILMED, "A test program pressed the buttons on the owner's real pages, with a pointer in a browser: “Begin”" + asked)):
            with self.subTest(words[:50]):
                filled = Filled(run, "--draft")
                self.assertEqual(filled.code, 0, filled.said)
                self.assertIn(words, html.unescape(filled.page))
                self.assertIn(" We publish no time of this run: the computer was busy with other work.", html.unescape(filled.page))
                self.assertEqual(filled.page.count("A test program"), 1)

    def test_how_often_the_update_passed_is_counted_from_the_stored_runs_up_to_this_one(self):
        later = "golden-2-2026-12-25-090000"
        for beside, words in (({NAME_7: RUN_7}, "The whole update has passed once. 1 earlier run did not pass."),
                              ({NAME_7: RUN_7, "golden-2-2026-12-24-103540": RUN_7}, "The whole update has passed once. 2 earlier runs did not pass."),
                              # A run after this one that did not pass is no earlier run, and it is not left out.
                              # Run 7 says of itself why: its one failed check is the one about broken pages.
                              ({later: RUN_7}, "The whole update has passed once. 1 later run did not pass: 2 of its 1,028 looks at a page showed an error page, and every answered save was there.")):
            with self.subTest(words):
                filled = Filled(RUN_8, "--draft", beside=beside)
                self.assertEqual(filled.code, 0, filled.said)
                self.assertIn(f"<p>{words}</p>", filled.page)
        # Why a later run did not pass is said only if its one failed check is the one about broken pages.
        other = RUN_12.replace("    ok  ", "FAILED  ", 1)
        for said, words in ((RUN_12, "1 later run did not pass: 1 of its 685 looks at a page showed an error page, and every answered save was there."),
                            (RUN_17, "1 later run did not pass: 1 of its 755 looks at a page showed an error page, and every answered save was there."),
                            (other, "1 later run did not pass.")):
            filled = Filled(RUN_8, "--draft", beside={later: said})
            self.assertEqual(filled.code, 0, filled.said)
            self.assertIn(f"<p>The whole update has passed once. {words}</p>", filled.page)
        filled = Filled(RUN_8, "--draft", beside={later: RUN_12, "golden-2-2026-12-25-093000": RUN_12})
        self.assertIn("<p>The whole update has passed once. 2 later runs did not pass.</p>", filled.page)
        # The page says "the last run that passed", so a newer run that passed writes nothing, also as a draft.
        filled = Filled(RUN_8, "--draft", beside={later: RUN_7, "golden-2-2026-12-25-100000": RUN_8})
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("a newer run of the update passed, and the page is made from the last one that passed: golden-2-2026-12-25-100000", filled.said)
        # The run after run 9: one that passed before it, and one that did not before that.
        filled = Filled(RUN_8, "--draft", named=later, beside={NAME_7: RUN_7, NAME_8: RUN_8, NAME_9: RUN_7})
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn("<p>The whole update has passed twice, and failed once in between by a mistake of ours. 1 earlier run did not pass.</p>", filled.page)
        self.assertIn("The numbers are those of the last run that passed, on virtax", filled.page)

    def test_a_run_with_a_planted_mistake_is_named_apart_and_is_neither_a_pass_nor_a_run_that_did_not_pass(self):
        planted_7, silent_8 = (changed(run, "wishes with a planted mistake: none", "wishes with a planted mistake: missed-deadlines") for run in (RUN_7, RUN_8))
        planted_8 = changed(silent_8, "== the owner begins the update", f"{NEVER_ASKED}== the owner begins the update")
        told = " It got to its end with every check ok: its planted mistake was stopped before anybody had it."
        last = "golden-2-2026-12-24-180000"
        for beside, words in (
                # One that passed, before this run: the update has still passed once.
                ({"golden-2-2026-12-24-140000": planted_8}, f"The whole update has passed once. Not counted in these: 1 run with mistakes that we planted.{told}"),
                # One after this run: planted runs are counted whenever they ran.
                ({"golden-2-2026-12-25-090000": planted_7}, "The whole update has passed once. Not counted in these: 1 run with mistakes that we planted."),
                # One that did not pass, before the first that passed: it is no earlier run that did not pass.
                ({NAME_7: RUN_7, "golden-2-2026-12-24-140000": planted_7}, "The whole update has passed once. 1 earlier run did not pass. Not counted in these: 1 run with mistakes that we planted.")):
            with self.subTest(words):
                filled = Filled(RUN_8, "--draft", beside=beside)
                self.assertEqual(filled.code, 0, filled.said)
                self.assertIn(f"<p>{words}</p>", filled.page)
        # One that passed and does not say that the owner was never asked about the planted build: nobody may write that it was stopped.
        filled = Filled(RUN_8, "--draft", beside={"golden-2-2026-12-24-140000": silent_8})
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("does not say that the owner was never asked about: missed-deadlines", filled.said)
        # Two that passed: the page has no words for that.
        filled = Filled(RUN_8, "--draft", beside={"golden-2-2026-12-24-140000": planted_8, "golden-2-2026-12-24-141000": planted_8})
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("no words for more than one run with planted mistakes that passed", filled.said)
        # Two between two runs that passed, one of them passed itself: twice stays twice, nothing failed in between, and nothing is refused.
        filled = Filled(RUN_8, "--draft", named=last, beside={NAME_8: RUN_8, "golden-2-2026-12-24-160000": planted_7, "golden-2-2026-12-24-170000": planted_8})
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn("<p>The whole update has passed twice. Not counted in these: 2 runs with mistakes that we planted. "
                      "One of them got to its end with every check ok: its planted mistake was stopped before anybody had it.</p>", filled.page)

    def test_the_page_is_not_made_from_a_run_with_a_planted_mistake(self):
        planted = changed(KEPT, "wishes with a planted mistake: none", "wishes with a planted mistake: missed-deadlines")
        # As a draft, and as the real page of a run that has everything else that the real page needs.
        for flags in (("--draft",), ()):
            filled = Filled(planted, *flags, shown=EVERY)
            self.assertEqual((filled.code, filled.page), (2, None), filled.said)
            self.assertIn("this run had a planted mistake", filled.said)

    def test_a_run_that_has_not_passed_is_not_told_as_one_that_did(self):
        filled = Filled(RUN_7, "--draft", named=NAME_9, beside={NAME_8: RUN_8})
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn("<p></p>\n  <p>Our server can", filled.page)
        self.assertIn("The numbers are those of one run, on virtax", filled.page)
        self.assertNotIn("has passed", filled.page)

    def test_a_failed_run_between_two_that_passed_writes_nothing_unless_its_cause_is_written_down_as_ours(self):
        unknown = "golden-2-2026-12-24-170000"
        filled = Filled(RUN_8, "--draft", named="golden-2-2026-12-24-180000", beside={NAME_8: RUN_8, unknown: RUN_7})
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn(f"does not know whose mistake it was (OURS): {unknown}", filled.said)

    def test_a_file_that_is_not_named_like_a_stored_run_writes_nothing(self):
        filled = Filled(RUN_8, "--draft", named="run")
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("is not named like a stored run", filled.said)

    def test_the_result_of_each_person_stands_between_their_sentence_and_their_page(self):
        page = Filled(RUN_8, "--draft").page
        cards = re.findall(r'<article class="who.*?</article>', page, flags=re.S)
        self.assertEqual(len(cards), 4)
        for card in cards:
            self.assertLess(card.index('class="bar"'), card.index('class="end"'))
            self.assertLess(card.index("</strong>", card.index('class="a ')), card.index("<img"))

    def test_without_a_run_of_a_wish_the_page_says_that_our_server_cannot_build_one_yet(self):
        for filled in (Filled(RUN_8, "--draft"), Filled(KEPT, shown=EVERY)):
            self.assertEqual(filled.code, 0, filled.said)
            page = html.unescape(filled.page)
            self.assertIn("<p>Our server can't build a new wish yet: no run on virtax has gone from a sentence to the yes.</p>", page)
            self.assertNotIn("has taken a new wish", page)

    def test_with_the_run_of_golden_path_1_the_page_says_what_that_one_run_did(self):
        filled = Filled(KEPT, shown=EVERY, wish=WISH)
        self.assertEqual(filled.code, 0, filled.said)
        page = html.unescape(filled.page)
        self.assertIn("<p>Our server has taken a new wish from its sentence to the yes once on virtax, on 24 December 2026: “Show me one page with everything for this week.” "
                      "An AI wrote the change. Two people asked for it: one kept it, and one said no and stayed on the main app. A test program made their clicks. "
                      "That is one run with one sentence: it is not the run of this page, and it says little about other wishes.</p>", page)
        self.assertNotIn("can't build a new wish", page)
        # Nothing of what the wish's own test said, no time, and no count of its checks (D109, D61).
        for words in ("17:49", "174950", "52", "Due this week", "passed its"):
            self.assertNotIn(words, page[page.index("Our server has taken"):page.index("it says little about other wishes")])

    def test_the_sentence_and_the_people_of_the_wish_are_those_of_its_stored_wishes(self):
        other = wishes(lambda all_: [wish.update(words="Show me <b>my</b> week.") for wish in all_])
        page = html.unescape(Filled(KEPT, shown=EVERY, wish=WISH, its_wishes=other).page)
        self.assertIn("on 24 December 2026: “Show me <b>my</b> week.” An AI wrote", page)
        # The second person kept it too, and the run says so.
        both = changed(WISH, "    ok  after the no: parent-2 has the normal app", "    ok  after the yes: parent-2 has their version")
        filled = Filled(KEPT, shown=EVERY, wish=both, its_wishes=wishes(lambda all_: all_[1].update(state="accepted")))
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn("An AI wrote the change. Two people asked for it and kept it. A test program", html.unescape(filled.page))

    def test_a_sentence_of_the_wish_cannot_put_html_into_the_page(self):
        filled = Filled(KEPT, shown=EVERY, wish=WISH, its_wishes=wishes(lambda all_: [wish.update(words="<script>x</script>") for wish in all_]))
        self.assertEqual(filled.code, 0, filled.said)
        self.assertNotIn("<script>x", filled.page)

    def test_a_run_of_a_wish_that_did_not_pass_is_told_as_one_that_did_not(self):
        for wish in (changed(WISH, "ended with: 0", "ended with: 1"),
                     re.sub(r"(?m)^(\d+) checks, 0 failed", r"\1 checks, 1 failed", WISH),
                     # The people in the browser have a sum of their own.
                     re.sub(r"(?m)^(\d+) checks in chromium, 0 failed", r"\1 checks in chromium, 1 failed", WISH),
                     changed(WISH, "    ok  the ledger says accepted", "FAILED  the ledger says accepted")):
            filled = Filled(KEPT, shown=EVERY, wish=wish)
            self.assertEqual(filled.code, 0, filled.said)
            page = html.unescape(filled.page)
            self.assertIn("<p>Our server can't build a new wish yet: one run on virtax tried to go from a sentence to the yes, and it did not pass.</p>", page)
            self.assertNotIn("has taken a new wish", page)

    def test_a_run_of_a_wish_that_is_of_another_script_or_has_no_head_writes_nothing(self):
        for wish, why in ((RUN_8, "has to be one of golden path 1, and this is: apps/control/tests/golden-2-live.sh"),
                          (re.sub(r"(?m)^virtax: .*\n", "", WISH), "the version of virtax in the wish's run"),
                          (re.sub(r"(?m)^date: .*\n", "", WISH), "the date of the wish's run")):
            with self.subTest(why):
                filled = Filled(KEPT, shown=EVERY, wish=wish)
                self.assertEqual((filled.code, filled.page), (2, None), filled.said)
                self.assertIn(why, filled.said)

    def test_what_the_run_of_a_wish_does_not_say_is_not_written(self):
        kept_by_nobody = wishes(lambda all_: all_[0].update(state="refused"))
        for wish, its_wishes, why in (
                (WISH, None, "the wishes of the wish's run can't be read"),
                (WISH, "[", "the wishes of the wish's run can't be read"),
                (WISH, wishes(lambda all_: all_[1].update(words="Something else.")), "the page has no words for these wishes: 2 sentences"),
                (WISH, wishes(lambda all_: all_[1].update(state="trying")), "the page has no words for these wishes"),
                (WISH, wishes(lambda all_: all_[1].update(author="parent-1")), "the page has no words for these wishes"),
                (WISH, kept_by_nobody, "the page has no words for these wishes"),
                # The stored wishes say that the second person kept it too, and the run saw them on the main app.
                (WISH, wishes(lambda all_: all_[1].update(state="accepted")), 'does not say 1 times "ok  after the yes: parent-2 has their version"'),
                (changed(WISH, "    ok  after the no: parent-2 has the normal app", "    ok  after the no: parent-2 was asked again"), WISHES,
                 'does not say 1 times "ok  after the no: parent-2 has the normal app"'),
                (WISH.replace("    ok  the AI wrote it\n", "", 1), WISHES, 'does not say 2 times "ok  the AI wrote it"')):
            with self.subTest(why):
                filled = Filled(KEPT, shown=EVERY, wish=wish, its_wishes=its_wishes)
                self.assertEqual((filled.code, filled.page), (2, None), filled.said)
                self.assertIn(why, filled.said)

    def test_every_stored_run_of_golden_path_1_is_told_whatever_its_result(self):
        red = changed(WISH, "ended with: 0", "ended with: 1")
        # Runs that did not pass, before and after the one that did.
        for beside, words in (({"golden-1-2026-12-24-120000": red}, " One other run did not pass. That is one run with one sentence"),
                              ({"golden-1-2026-12-24-120000": red, "golden-1-2026-12-25-090000": red}, " Two other runs did not pass. That is one run with one sentence")):
            filled = Filled(KEPT, shown=EVERY, wish=WISH, beside=beside)
            self.assertEqual(filled.code, 0, filled.said)
            self.assertIn(f"A test program made their clicks.{words}", html.unescape(filled.page))
        # A second run that passed, on the next day and with another sentence, in which both people kept the wish.
        second = "golden-1-2026-12-25-090000"
        both = changed(changed(WISH, "    ok  after the no: parent-2 has the normal app", "    ok  after the yes: parent-2 has their version"), "date:     2026-12-24T", "date:     2026-12-25T")
        its = wishes(lambda all_: [wish.update(words="Show me who is late.", state="accepted") for wish in all_])
        filled = Filled(KEPT, shown=EVERY, wish=WISH, beside={second: both, f"{second}-wishes.json": its, "golden-1-2026-12-26-090000": red})
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn("<p>Our server has taken a new wish from its sentence to the yes in two of three runs on virtax, from 24 December 2026 to 25 December 2026, with two sentences: "
                      "“Show me one page with everything for this week.” and “Show me who is late.” "
                      "Four wishes were made in them: three were kept, and one was refused by the person who had asked, who stayed on the main app. "
                      "An AI wrote each change, and test programs made the clicks. "
                      "None of them is the run of this page, and two runs say little about other wishes.</p>", html.unescape(filled.page))
        # The two runs that are stored.
        filled = Filled(KEPT, shown=EVERY, wish=WISH, beside={NAME_WISH_2: WISH_2, f"{NAME_WISH_2}-wishes.json": WISHES_2})
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn(BOTH_WISHES, html.unescape(filled.page))
        # The same sentence twice on one day is told once.
        same = "golden-1-2026-12-24-200000"
        filled = Filled(KEPT, shown=EVERY, wish=WISH, beside={same: WISH, f"{same}-wishes.json": WISHES})
        self.assertEqual(filled.code, 0, filled.said)
        self.assertIn("in two of two runs on virtax, all on 24 December 2026, each time with the sentence “Show me one page with everything for this week.” "
                      "In each run two people asked for the wish: one kept it, and one said no and stayed on the main app. An AI wrote each change, and test programs made the clicks. "
                      "None of them", html.unescape(filled.page))
        # A wish that our AI had to stop is no wish of this page: it stays as it is.
        stopped = wishes(lambda all_: all_.append(all_[0] | {"author": "pupil-3", "words": "Something bad.", "state": "not_built"}))
        self.assertEqual(Filled(KEPT, shown=EVERY, wish=WISH, its_wishes=stopped).page, Filled(KEPT, shown=EVERY, wish=WISH).page)
        # A second run that passed and has no stored wishes: nothing is written.
        filled = Filled(KEPT, shown=EVERY, wish=WISH, beside={same: WISH})
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("the wishes of the wish's run can't be read", filled.said)

    def test_a_wish_that_then_met_an_update_is_told_in_a_paragraph_of_its_own(self):
        without = html.unescape(Filled(KEPT, shown=EVERY, wish=WISH).page)
        self.assertNotIn("Once, on", without)
        filled = Filled(KEPT, shown=EVERY, wish=WISH, beside={NAME_THEN: THEN})
        self.assertEqual(filled.code, 0, filled.said)
        page = html.unescape(filled.page)
        self.assertIn(THEN_WORDS, page)
        # It is no fourth run from a sentence to a yes: everything else stays as it is.
        self.assertEqual(MACHINES.sub("  \n", page.replace(THEN_WORDS, "<p></p>")), without)
        # The day and the sentence are those of its file.
        other = changed(changed(THEN, "date:     2026-12-25T", "date:     2026-12-26T"),
                        '== three people, and the wish "Show me one page with what my child still has to hand in."', '== three people, and the wish "Show me <b>my</b> week."')
        filled = Filled(KEPT, shown=EVERY, wish=WISH, beside={NAME_THEN: other})
        self.assertIn("Once, on 26 December 2026, a wish that our server had built went on through an update in the same installation on virtax: “Show me &lt;b&gt;my&lt;/b&gt; week.” Its code", filled.page)

    def test_the_figure_with_every_machine_has_the_numbers_of_virtaxs_events_of_that_run(self):
        filled = Filled(KEPT, shown=EVERY, wish=WISH, beside={NAME_THEN: THEN})
        figure, = MACHINES.findall(html.unescape(filled.page))
        for words in ("One run with a wish and an update: 101 machines made, 3 left.", 'srcset="machines-narrow.svg"', '<img src="machines-wide.svg"',
                      "<figcaption>Each line is a machine that virtax told us of in one run, on 25 December 2026. It is not the run above; its story is further down. At “Begin” the owner starts the update. "
                      "Up to 16 ran at once, and the 3 at the end are those of our ledger. The lines stand in order, not in time. "
                      "virtax's events, which we counted, don't say what a machine was for, and can leave out one that was gone quickly.</figcaption>"):
            self.assertIn(words, figure)
        # Without that run there is no figure, and no picture of it is asked for.
        self.assertNotIn("machines-", Filled(KEPT, shown=EVERY, wish=WISH).page)

    def test_without_events_that_fit_the_ledger_or_with_drawings_of_another_run_nothing_is_written(self):
        first = next(line for line in EVENTS.splitlines(keepends=True) if '"what":"machine-removed"' in line)
        for name, events, why in ((NAME_THEN, changed(EVENTS, first, ""), "virtax still has this machine, and our ledger doesn't"),
                                  (NAME_THEN, EVENTS[:-1], "is cut off"),
                                  ("wish-update-2026-12-30-120000", None, f"is drawn from {NAME_THEN}, and the page tells wish-update-2026-12-30-120000")):
            with self.subTest(why):
                filled = Filled(KEPT, shown=EVERY, wish=WISH, beside={name: THEN}, events=events)
                self.assertEqual((filled.code, filled.page), (2, None), filled.said)
                self.assertIn(why, filled.said)

    def test_other_machines_left_than_those_that_the_drawings_name_write_nothing(self):
        """The counts still fit: only what the ledger calls the new main app is something else, here the app of the old release."""
        ledger = json.loads(LEDGER)
        app, = (machine["purpose"]["app"] for machine in ledger["machines"] if machine["purpose"] != "database" and machine["purpose"]["app"]["kind"] == "everyone")
        app["release"] = "release-1"
        filled = Filled(KEPT, shown=EVERY, wish=WISH, beside={NAME_THEN: THEN}, ledger=json.dumps(ledger))
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("the drawings name other machines than those that are left: the database; the app of everyone, release-1; the version of parent-1", filled.said)

    def test_a_wish_that_met_an_update_in_a_way_that_the_page_has_no_words_for_writes_nothing(self):
        def without(line):
            return changed(THEN, line, "")

        for beside, why in (
                ({NAME_THEN: changed(THEN, "ended with: 0", "ended with: 1")}, "that did not pass"),
                ({NAME_THEN: changed(THEN, "34 checks in chromium, 0 failed", "34 checks in chromium, 1 failed")}, "that did not pass"),
                ({NAME_THEN: THEN, "wish-update-2026-12-30-120000": THEN}, "there are 2"),
                ({NAME_THEN: changed(THEN, "what became of the wish: rebuilt by the AI", "what became of the wish: came along by itself")}, "no words for what became of the wish in the update: came along by itself"),
                ({NAME_THEN: changed(THEN, "evidence/golden-1/live.sh ", "evidence/golden-1/other.sh ")}, "has to be one of golden path 1"),
                ({NAME_THEN: without("We chose the sentence ourselves, and we knew release 2 when we chose it.")}, "who chose the sentence"),
                ({NAME_THEN: without(" The people are programs too.")}, "who the owner and the people were"),
                ({NAME_THEN: changed(THEN, "the update: done, nobody stopped it", "the update: done, the owner stopped it")}, "the end of the update after the wish"),
                ({NAME_THEN: without("rule 3: parent-1 opens their version, with all that was in the trial")}, "the version of its person after the update"),
                ({NAME_THEN: changed(THEN, '"status":502', '"status":200')}, "status 200, try 2, rebuilt"),
                ({NAME_THEN: changed(THEN, '"number":2,"parent"', '"number":3,"parent"')}, "status 502, try 3, rebuilt"),
                ({NAME_THEN: changed(THEN, '"how":"rebuilt"', '"how":"carried_over"')}, "status 502, try 2, carried_over"),
                ({NAME_THEN: changed(THEN, '"comparison":"looks_different"', '"comparison":"same"')}, "the record says: same, True"),
                ({NAME_THEN: changed(THEN, '"is_fine":true', '"is_fine":false')}, "the record says: looks_different, False"),
                ({NAME_THEN: changed(THEN, '"last_failure":', '"no_failure":')}, "can't be read")):
            with self.subTest(why):
                filled = Filled(KEPT, shown=EVERY, wish=WISH, beside=beside)
                self.assertEqual((filled.code, filled.page), (2, None), filled.said)
                self.assertIn(why, filled.said)

    def test_a_run_in_which_a_list_may_have_been_read_in_pieces_writes_nothing(self):
        """The page would say that the version looked different, and the two pages may have looked the same (H11, #260)."""
        run_13 = (EVIDENCE / "golden-2/results/golden-2-2026-12-24-210426.txt").read_text(encoding="utf-8")
        for name, text in (("filmed", FILMED), ("run 13", run_13)):
            with self.subTest(run=name):
                asked = re.search(r"^ +put-away: asked .*$", text, re.M)[0]
                more = "put-away: LOOKS DIFFERENT OR READS A LIST IN SMALLER PIECES, and our page can't say which"
                filled = Filled(changed(text, asked, f"{asked}\n            {more}"), "--draft")
                self.assertEqual((filled.code, filled.page), (2, None), filled.said)
                self.assertIn("put-away may only have read a list in smaller pieces", filled.said)

    def test_a_run_whose_two_lines_about_the_owner_do_not_fit_each_other_writes_nothing(self):
        mixed = changed(RUN_8, "    ok  it has begun\n", '    ok  the owner presses "Begin" on their page\n')
        filled = Filled(mixed, "--draft")
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("how the owner's buttons were pressed can't be read", filled.said)

    def test_a_run_that_is_not_golden_2_live_writes_nothing(self):
        other = RUN_8.replace("command:  apps/control/tests/golden-2-live.sh", "command:  apps/control/tests/another.sh")
        filled = Filled(other, "--draft")
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("a test program pressed the owner's buttons", filled.said)

    def test_the_same_script_called_with_a_dot_before_its_path_counts(self):
        """Run 14 was started like that. It is the same file of the same commit."""
        dotted = RUN_8.replace("command:  apps/", "command:  ./apps/")
        self.assertNotEqual(dotted, RUN_8)
        filled = Filled(dotted, "--draft")
        self.assertEqual(filled.code, 0, filled.said)

    def test_the_counts_of_the_attacks_are_those_of_the_cards_of_the_page(self):
        self.assertIn('data-attack="X9"', BREAK_IT.split("Recorded without virtax")[1])
        for page, counts in ((ONE_LESS, ("30", "25", "3", "2", "15 on virtax and 15")), (BREAK_IT, ("31", "26", "3", "2", "15 on virtax and 16")),
                             (BREAK_IT.replace("Recorded without virtax", "Recorded on virtax"), ("31", "26", "3", "2", "31 on virtax and 0"))):
            with self.subTest(scenes=counts[0], where=counts[-1]):
                filled = Filled(RUN_8, "--draft", page=page)
                self.assertEqual(filled.code, 0, filled.said)
                scenes, shown, not_shown, still, where = counts
                for words in (f"We attacked as one in {scenes} attack scenes, {where} without it.", f"For {shown} of them we", f"<b>{shown}</b> stopped, and each works again",
                              f"<b>{not_shown}</b> where no run shows what stops them", f'<li class="against"><b>{still}</b> still work</li>',
                              f"All {scenes} scenes, with their switches"):
                    self.assertIn(words, filled.page)

    def test_the_link_to_end_our_server_never_stands_without_what_is_a_stand_in_there(self):
        # That page shows nothing about virtax (docs/specs/09-evidence.md, "End our server"), so the link says so. It runs
        # a script of its own. This page still has none, as its last line says.
        for filled in (Filled(RUN_8, "--draft"), Filled(KEPT, shown=EVERY)):
            self.assertEqual(filled.code, 0, filled.said)
            around = re.findall(r"<p>(?:(?!</p>).)*</p>", filled.page, re.S)
            self.assertEqual([one for one in around if "/end-it/" in one],
                             ['<p><a href="/end-it/">End our server at any moment</a>: our update code in your browser, virtax and the database are stand-ins there.</p>'])
            self.assertEqual(filled.page.count("/end-it"), 1)
            # The same for "Try to get a mistake past us", which is no virtax either.
            self.assertEqual([one for one in around if "/past-us/" in one],
                             ['<p><a href="/past-us/">Try to get a mistake past us</a>: change a page or a save, and the comparison of our updates runs in your browser. '
                              'The pages are a recording from containers with a stand-in for the database, and nothing there is virtax.</p>'])
            self.assertEqual(filled.page.count("/past-us"), 1)
            self.assertNotIn("<script", filled.page)
            self.assertIn("This page has no script of ours.</footer>", filled.page)

    def test_a_card_of_the_template_that_the_page_does_not_have_so_writes_nothing(self):
        for page in (BREAK_IT.replace('data-attack="X11c" data-state="still-works"', 'data-attack="X11c" data-state="stopped"'), "<html></html>", BREAK_IT.replace("Recorded without virtax", "Recorded")):
            filled = Filled(RUN_8, "--draft", page=page)
            self.assertEqual((filled.code, filled.page), (2, None), filled.said)

    def test_a_template_with_a_mark_that_no_rule_fills_writes_nothing(self):
        filled = Filled(RUN_8, "--draft", template=TEMPLATE.replace("{{saves_count}}", "{{saves_cuont}}"))
        self.assertEqual((filled.code, filled.page), (2, None), filled.said)
        self.assertIn("{{saves_cuont}}", filled.said)


class Tree(unittest.TestCase):
    """The tree of run 8, and what stands at its red crosses."""

    def told(self, run=lambda text: text, steps=lambda text: text, drawing=lambda text: text):
        """What `tree` says of the stored files of run 8, each changed by one of these."""
        with tempfile.TemporaryDirectory(prefix="tree-") as name:
            golden = pathlib.Path(name)
            for file, change in ((f"results/{NAME_8}.txt", run), (f"results/{NAME_8}-steps.txt", steps), ("tree/tree.svg", drawing)):
                (golden / file).parent.mkdir(exist_ok=True)
                (golden / file).write_text(change((EVIDENCE / "golden-2" / file).read_text(encoding="utf-8")), encoding="utf-8")
            return fill.tree(golden)

    def test_each_red_cross_opens_the_reason_that_the_run_stored(self):
        page = html.unescape(Filled(KEPT, shown=EVERY).page)
        figure, = re.findall(r'<figure class="why">.*?</figure>', page, re.S)
        failures = json.loads(re.search(r'^\{"id":.*"versions":.*\}$', RUN_8, re.M)[0])["versions"]
        wanted = [failures[wish]["failures"][number]["check_failed"] for wish, number in (("missed-deadlines", "1"), ("this-week", "1"), ("this-week", "2"), ("this-week", "3"))]
        stored = [json.loads(one) for one in re.findall(r"<code>(\{.*?\})</code>", figure)]
        self.assertEqual(stored, [{name: one[name] for name in ("scene", "step", "operation", "reason")} | {"status": one["observed"]["status"]} for one in wanted])
        self.assertEqual(re.findall(r"</b> (.+?)</summary>", figure), [
            "Mira's wish, try 1: a page was unavailable", "Cai's wish, try 1: a page was unavailable",
            "Cai's wish, try 2: our check looked for an old name", "Cai's wish, try 3: our check looked for an old name"])
        # A letter in the drawing leads to the text with the same letter.
        self.assertEqual(re.findall(r'<a href="#cross-(\w)"[^>]*>(\w)</a>', figure), [(letter, letter) for letter in "abcd"])
        self.assertEqual(re.findall(r'<b class="letter">(\w)</b>.*?<p id="cross-(\w)">', figure, re.S), [(letter, letter) for letter in "abcd"])
        self.assertIn('<img src="tree.svg"', figure)
        # One text is open at a time, so that the one that a letter opens stays beside the tree.
        self.assertEqual(re.findall(r"<details([^>]*)>", figure), [' name="why" open'] + [' name="why"'] * 3)

    def test_the_page_says_that_the_tree_is_of_run_8_and_what_we_knew(self):
        page = html.unescape(Filled(KEPT, shown=EVERY).page)
        for words in ("Four tries failed in the update that this tree shows, and nobody was moved to one of them.", "Run 8, 24 December 2026: the first whole update that passed, and not the run of the four people above.",
                      "We had tried these wishes with this release before, and a test program began the update and gave the owner's yes, not through the owner's pages.",
                      "The letters are ours: the drawing doesn't say which cross is which try.",
                      "It would have stopped a right version too. That fault is ours.", "After three tries our server stops trying. The old version was tested with the new data, and Cai keeps it."):
            self.assertIn(words, page)
        self.assertEqual(page.count("Its next try passed."), 1)
        self.assertEqual(page.count("Its next try failed too."), 2)

    def test_each_letter_stands_beside_a_red_cross_of_its_wish(self):
        told, size = self.told(), (1320, 670)
        crosses = [(branch, float(x) + 60, float(y)) for branch, _, _, x, y in fill.CROSS.findall((EVIDENCE / "golden-2/tree/tree.svg").read_text(encoding="utf-8"))]
        near = []
        for letter in "abcd":
            place = [float(part) * whole / 100 for part, whole in zip(re.fullmatch(r"left:([\d.]+)%;top:([\d.]+)%", told[f"cross:{letter}:at"]).groups(), size)]
            far, cross = min((((x - place[0]) ** 2 + (y - place[1]) ** 2) ** 0.5, at) for at, (_, x, y) in enumerate(crosses))
            self.assertLess(far, 28)
            near.append(cross)
        self.assertEqual([crosses[at][0] for at in near], ["1", "2", "2", "2"])
        self.assertEqual(len(set(near)), 4)
        self.assertEqual(near[1:], sorted(near[1:], key=lambda at: crosses[at][1]), "the letters of a wish read from left to right")

    def test_what_the_page_has_no_words_for_writes_nothing(self):
        cross = fill.CROSS.search((EVIDENCE / "golden-2/tree/tree.svg").read_text(encoding="utf-8"))[0]
        last = re.search(r'"tries":\{"parent":null,"number":3,"last":\{"built":\{"version":"(\w+)"', (EVIDENCE / f"golden-2/results/{NAME_8}-steps.txt").read_text(encoding="utf-8"))[1]
        for why, files in {
            "the tree has its red crosses at the branches 2, 2, 2": {"drawing": lambda text: changed(text, cross, "")},
            "has a failed check": {"run": lambda text: changed(text, "    ok  control stopped cleanly", "FAILED  control stopped cleanly: wanted '0' and got '1'").replace("42 checks, 0 failed", "42 checks, 1 failed")},
            "did not end with 0": {"run": lambda text: changed(text, "\nended with: 0\n", "\nended with: 1\n")},
            "somebody is on try 3 of this-week": {"run": lambda text: changed(text, '"kind":"private","version":"this-week","person":"parent-2"', f'"kind":"private","version":"{last}","person":"parent-2"')},
            "don't say how try 1 of missed-deadlines was made": {"steps": lambda text: "".join(line for line in text.splitlines(keepends=True) if '"how":"carried_over"' not in line or " missed-deadlines " not in line)},
            "why try 1 of missed-deadlines failed: rebuilt": {"steps": lambda text: re.sub(r'(?m)^(\d+ missed-deadlines .*)"how":"carried_over"', r'\1"how":"rebuilt"', text)},
            "why try 1 of missed-deadlines failed: carried_over": {"run": lambda text: re.sub(r'("missed-deadlines":.*?"failures":\{"1":.*?"status":)502', r"\g<1>500", text, count=1)},
            "why try 2 of this-week failed": {"run": lambda text: changed(text, '"2":{"check_failed":{"version":1,"scene":4,"step":2', '"2":{"check_failed":{"version":1,"scene":4,"step":3')},
        }.items():
            with self.subTest(why):
                with self.assertRaises(fill.Missing) as said:
                    self.told(**files)
                self.assertIn(why, str(said.exception))


if __name__ == "__main__":
    unittest.main()
