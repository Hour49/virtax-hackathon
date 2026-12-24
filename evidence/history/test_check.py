"""Tests of check.py: python3 evidence/history/test_check.py

The rules are in docs/specs/09-evidence.md, "One history, one checker"."""
import json
import random
import re
import subprocess
import sys
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

CHECK = Path(__file__).parent / "check.py"
LAST = re.compile(r"(\d+) looks, (\d+) times a finished save had to be there, (\d+) of them across the switch")
A, B = "save-pupil-1-1", "save-pupil-1-2"


def look(asked, had, who, release, *saves):
    return {"asked": asked, "had": had, "who": who, "release": release, "saves": list(saves)}


def away(asked, had, who, text):
    return {"asked": asked, "had": had, "who": who, "away": text}


def check(saves, looks):
    """Its exit code, the broken rules as (rule, who, text), the three numbers, and all that it said."""
    with tempfile.TemporaryDirectory() as folder:
        files = [Path(folder, "saves"), Path(folder, "looks")]
        lines = [one if isinstance(one, str) else " ".join(map(str, one)) for one in saves]
        files[0].write_text("".join(f"{line}\n" for line in lines), encoding="utf-8")
        lines = [one if isinstance(one, str) else json.dumps(one) for one in looks]
        files[1].write_text("".join(f"{line}\n" for line in lines), encoding="utf-8")
        ran = subprocess.run([sys.executable, CHECK, *files], capture_output=True, text=True, timeout=60)
    said = ran.stdout + ran.stderr
    wrong = [tuple(line.split()[1:4]) for line in ran.stdout.splitlines() if line.startswith("WRONG ")]
    numbers = LAST.search(ran.stdout)
    return ran.returncode, wrong, tuple(map(int, numbers.groups())) if numbers else None, said


# One save before the switch, and pages of the same person on both sides of it.
SAVES = [(1000, 1100, A, "saved")]
LOOKS = [look(1200, 1300, "pupil-1", "old", A), look(5000, 5100, "pupil-1", "new", A)]


def setUpModule():
    # Python ends with 2 if there is no such file, and that would look like "it proves nothing".
    if not CHECK.is_file():
        raise FileNotFoundError(CHECK)


class Rules(unittest.TestCase):
    def says(self, saves, looks, code, wrong=()):
        found = check(saves, looks)
        self.assertEqual((found[0], sorted(found[1])), (code, sorted(wrong)), found[3])
        return found

    def test_a_good_run(self):
        self.assertEqual(self.says(SAVES, LOOKS, 0)[2], (2, 2, 1))

    def test_other_fields_mean_nothing(self):
        self.says(SAVES, [{**one, "wish": False} for one in LOOKS], 0)

    def test_an_answered_save_is_missing(self):
        for release, at in (("old", 0), ("new", 1)):
            looks = list(LOOKS)
            looks[at] = {**looks[at], "saves": []}
            with self.subTest(release):
                self.says(SAVES, looks, 1, [("missing", "pupil-1", A)])

    def test_what_overlaps_is_no_mistake(self):
        # The answer came in the same millisecond in which the page was asked for, or while it was made.
        for asked in (1050, 1100):
            with self.subTest(asked):
                self.says(SAVES, [look(asked, 1150, "pupil-1", "old"), *LOOKS], 0)
        self.says(SAVES, [look(1101, 1150, "pupil-1", "old"), *LOOKS], 1, [("missing", "pupil-1", A)])
        # A page can have a save before its answer has come.
        self.says(SAVES, [look(1010, 1050, "pupil-1", "old", A), *LOOKS], 0)

    def test_whoever_has_seen_it_has_to_see_it_always(self):
        # Also before they saw it for the first time, if it was answered by then.
        seen = look(1500, 1600, "parent-1", "old", A)
        for looks in ([seen, look(1700, 1800, "parent-1", "old")], [look(1200, 1300, "parent-1", "old"), seen]):
            self.says(SAVES, LOOKS + looks, 1, [("missing", "parent-1", A)])

    def test_nobody_else_has_to_see_it(self):
        self.says(SAVES, [*LOOKS, look(1700, 1800, "teacher-2", "old")], 0)

    def test_the_longest_name_is_the_person(self):
        # `save-pupil-1-10` is the tenth of pupil-1 and not the first of somebody else, and not `save-pupil-1-1` either.
        ten = "save-pupil-1-10"
        saves = [*SAVES, (1000, 1100, ten, "saved")]
        looks = [look(1200, 1300, "pupil-1", "old", ten), look(5000, 5100, "pupil-1", "new", A, ten)]
        self.says(saves, looks, 1, [("missing", "pupil-1", A)])

    def test_a_save_that_nobody_knows_about(self):
        saves = [*SAVES, (1000, 1100, B, "unknown")]
        first, last = LOOKS
        self.says(saves, LOOKS, 0)
        shows = look(1400, 1500, "pupil-1", "old", A, B)
        self.says(saves, [first, shows, {**last, "saves": [A, B]}], 0)
        self.says(saves, [first, shows, last], 1, [("missing", "pupil-1", B)])
        # Somebody else has seen it, and so had whoever sent it to.
        shows = look(1400, 1500, "teacher-1", "old", B)
        self.says(saves, [first, shows, last], 1, [("missing", "pupil-1", B)])

    def test_a_save_that_was_not_done(self):
        for heard in ("nothing", "refused"):
            saves = [*SAVES, (1000, 1100, B, heard)]
            with self.subTest(heard):
                self.says(saves, LOOKS, 0)
                self.says(saves, [LOOKS[0], look(5000, 5100, "pupil-1", "new", A, B)], 1, [("refused", "pupil-1", B)])

    def test_one_is_there_twice(self):
        self.says(SAVES, [LOOKS[0], look(5000, 5100, "pupil-1", "new", A, A)], 1, [("twice", "pupil-1", A)])

    def test_the_old_release_comes_back(self):
        old = look(6000, 6100, "pupil-1", "old", A)
        self.says(SAVES, [*LOOKS, old], 1, [("back", "pupil-1", "-")])
        # Both pages were asked for at the same time, so either can have been made first.
        for asked in (5050, 5100):
            self.says(SAVES, [*LOOKS, look(asked, 6100, "pupil-1", "old", A)], 0)
        # Somebody else stays on their old version.
        self.says(SAVES, [*LOOKS, {**old, "who": "parent-2", "saves": []}], 0)

    def test_a_save_from_nowhere(self):
        self.says(SAVES, [*LOOKS, look(6000, 6100, "pupil-1", "new", A, B)], 1, [("nowhere", "pupil-1", B)])
        saves = [*SAVES, (7000, 7100, B, "saved")]
        self.says(saves, [*LOOKS, look(6000, 6100, "pupil-1", "new", A, B)], 1, [("nowhere", "pupil-1", B)])
        self.says(saves, [*LOOKS, look(6000, 7000, "pupil-1", "new", A, B)], 0)

    def test_a_message_that_somebody_put_away(self):
        parent = [look(1500, 1600, "parent-1", "old", A), away(1700, 1800, "parent-1", A)]
        gone = look(1750, 1900, "parent-1", "old")
        # The normal app shows it again, if their wish could not come along.
        again = look(6000, 6100, "parent-1", "new", A)
        self.says(SAVES, [*LOOKS, *parent, gone, again], 0)
        # Asked for before that, and made after it.
        self.says(SAVES, [*LOOKS, *parent, {**gone, "asked": 1650}], 0)
        self.says(SAVES, [*LOOKS, *parent, look(1650, 1690, "parent-1", "old")], 1, [("missing", "parent-1", A)])
        self.says(SAVES, [*LOOKS, *parent, {**gone, "who": "pupil-1"}], 1, [("missing", "pupil-1", A)])

    def test_only_missing_ends_when_a_message_is_put_away(self):
        parent = [look(1500, 1600, "parent-1", "old", A), away(1700, 1800, "parent-1", A)]
        self.says(SAVES, [*LOOKS, *parent, look(6000, 6100, "parent-1", "new", A, A)], 1, [("twice", "parent-1", A)])
        saves = [*SAVES, (1000, 1100, B, "refused")]
        parent = [away(1700, 1800, "parent-1", B), look(6000, 6100, "parent-1", "new", B)]
        self.says(saves, [*LOOKS, *parent], 1, [("refused", "parent-1", B)])
        parent = [away(1700, 1800, "parent-1", "save-pupil-1-9"), look(6000, 6100, "parent-1", "new", "save-pupil-1-9")]
        self.says(SAVES, [*LOOKS, *parent], 1, [("nowhere", "parent-1", "save-pupil-1-9")])

    def test_the_order_of_the_lines_means_nothing(self):
        looks = [LOOKS[1], look(1700, 1800, "pupil-1", "old"), LOOKS[0]]
        self.says(SAVES, looks, 1, [("missing", "pupil-1", A)])

    def test_every_mistake_is_named(self):
        saves = [*SAVES, (1000, 1100, B, "refused")]
        looks = [look(1200, 1300, "pupil-1", "old"), look(5000, 5100, "pupil-1", "new", A, A, B)]
        self.says(saves, looks, 1, [("missing", "pupil-1", A), ("twice", "pupil-1", A), ("refused", "pupil-1", B)])

    def test_the_reason_has_its_times(self):
        said = check(SAVES, [LOOKS[0], look(5000, 5100, "pupil-1", "new")])[3]
        line = next(line for line in said.splitlines() if line.startswith("WRONG "))
        for time in ("1100", "5000"):
            self.assertIn(time, line)


class ProvesNothing(unittest.TestCase):
    def test_nothing_had_to_be_there(self):
        for name, saves, looks in (
            ("no looks", SAVES, []),
            ("no saves", [], [look(1200, 1300, "pupil-1", "old"), look(5000, 5100, "pupil-1", "new")]),
            ("nobody looked after a save", SAVES, [look(100, 200, "pupil-1", "old"), look(1000, 1100, "pupil-1", "new", A)]),
            ("nobody looked after the switch", SAVES, LOOKS[:1]),
            ("only a save after the switch", [(5200, 5300, A, "saved")], [look(5000, 5100, "pupil-1", "new"), look(5400, 5500, "pupil-1", "new", A)]),
        ):
            with self.subTest(name):
                code, wrong, _, said = check(saves, looks)
                self.assertEqual((code, wrong), (2, []), said)

    def test_a_mistake_counts_more_than_that(self):
        self.assertEqual(check(SAVES, [look(1200, 1300, "pupil-1", "old", A, A)])[0], 1)

    def test_a_line_that_nobody_can_read(self):
        good = json.dumps(LOOKS[0])
        for name, saves, looks in (
            ("a cut line", SAVES, [*LOOKS, good[:40]]),
            ("no JSON", SAVES, [*LOOKS, "page"]),
            ("no release", SAVES, [*LOOKS, {"asked": 1, "had": 2, "who": "pupil-1", "saves": []}]),
            ("another release", SAVES, [*LOOKS, {**LOOKS[0], "release": "newer"}]),
            ("it ended before it began", SAVES, [*LOOKS, {**LOOKS[0], "had": 1}]),
            ("a time is a text", SAVES, [*LOOKS, {**LOOKS[0], "had": "1300"}]),
            ("another word", [*SAVES, (1, 2, B, "perhaps")], LOOKS),
            ("too few words", [*SAVES, "1 2 save-pupil-1-2"], LOOKS),
            ("not from a person", [*SAVES, (1, 2, "save-7", "saved")], LOOKS),
            ("one text twice", [*SAVES, *SAVES], LOOKS),
        ):
            with self.subTest(name):
                code, wrong, _, said = check(saves, looks)
                self.assertEqual((code, wrong), (2, []), said)

    def test_a_file_that_is_not_there(self):
        ran = subprocess.run([sys.executable, CHECK, "/no/saves", "/no/looks"], capture_output=True, text=True, timeout=60)
        self.assertEqual(ran.returncode, 2, ran.stderr)
        self.assertNotIn("Traceback", ran.stderr)


SEES = {"pupil-1": ("pupil-1", "teacher-1", "parent-1"), "pupil-2": ("pupil-2", "teacher-1"), "teacher-1": ("teacher-1", "pupil-1", "parent-1")}


def a_run(seed):
    """An app that does everything right. Each save and each look happens at one moment between its two times, and a page
    has all that happened before its own moment."""
    chance = random.Random(seed)
    switch, saves, moments, looks = 50_000, [], {}, []
    for person in SEES:
        for number in range(1, 16):
            sent = chance.randrange(1_000, 95_000)
            answered = sent + chance.randrange(1, 3_000)
            heard = chance.choices(("saved", "nothing", "refused", "unknown"), (8, 1, 1, 2))[0]
            if number == 1:
                heard = "refused"  # so that each run has some
            text = f"save-{person}-{number}"
            if heard == "saved":
                moments[text] = chance.randint(sent, answered)
            elif heard == "unknown" and chance.random() < 0.5:
                moments[text] = sent + chance.randrange(6_000)  # also after everybody has given up
            saves.append((sent, answered, text, heard))
    for person in ("pupil-1", "pupil-2", "teacher-1", "parent-1"):
        for _ in range(25):
            asked = chance.randrange(0, 100_000)
            had = asked + chance.randrange(1, 4_000)
            at = chance.randint(asked, had)
            may = [text for text in moments if person in SEES[text.removeprefix("save-").rsplit("-", 1)[0]]]
            shown = [text for text in may if moments[text] <= at]
            chance.shuffle(shown)
            # The parent stays on their old version.
            release = "new" if at >= switch and person != "parent-1" else "old"
            looks.append(look(asked, had, person, release, *shown))
    chance.shuffle(looks)
    return saves, looks


def many(work):
    with ThreadPoolExecutor(8) as pool:
        return list(pool.map(work, range(25)))


class WholeRuns(unittest.TestCase):
    """An app that does everything right is never blamed, and one mistake among a hundred pages is found."""

    def test_an_app_that_does_everything_right(self):
        for seed, (code, _, numbers, said) in enumerate(many(lambda seed: check(*a_run(seed)))):
            self.assertEqual(code, 0, f"seed {seed}: {said}")
            self.assertGreater(numbers[1], 100)

    def finds(self, rule, plant):
        def one(seed):
            saves, looks = a_run(seed)
            planted = plant(saves, looks)
            self.assertIsNotNone(planted, f"seed {seed}: there is no place for it")
            return planted, check(saves, looks)

        for seed, (planted, (code, wrong, _, said)) in enumerate(many(one)):
            self.assertEqual(code, 1, f"seed {seed}: {said}")
            self.assertIn((rule, *planted), wrong, f"seed {seed}: {said}")

    def test_a_page_without_an_answered_save(self):
        def plant(saves, looks):
            answered = {text: at for _, at, text, heard in saves if heard == "saved"}
            for page in looks:
                for text in page["saves"]:
                    # Its sender, because for anybody else this could be the only page that had it.
                    if answered.get(text, page["asked"]) < page["asked"] and text.startswith(f"save-{page['who']}-"):
                        page["saves"].remove(text)
                        return page["who"], text

        self.finds("missing", plant)

    def test_a_page_with_a_refused_save(self):
        def plant(saves, looks):
            for sent, _, text, heard in saves:
                for page in looks:
                    if heard == "refused" and sent < page["had"]:
                        page["saves"].append(text)
                        return page["who"], text

        self.finds("refused", plant)

    def test_a_page_with_one_save_twice(self):
        def plant(_, looks):
            page = next(page for page in looks if page["saves"])
            page["saves"].append(page["saves"][0])
            return page["who"], page["saves"][0]

        self.finds("twice", plant)

    def test_a_page_of_the_old_release_after_the_new_one(self):
        def plant(_, looks):
            new = [page for page in looks if page["who"] == "pupil-1" and page["release"] == "new"]
            first, last = min(new, key=lambda page: page["had"]), max(new, key=lambda page: page["asked"])
            if first["had"] < last["asked"]:
                last["release"] = "old"
                return "pupil-1", "-"

        self.finds("back", plant)

    def test_a_page_with_a_save_of_later(self):
        def plant(saves, looks):
            for sent, _, text, heard in saves:
                for page in looks:
                    if heard == "saved" and page["had"] < sent:
                        page["saves"].append(text)
                        return page["who"], text

        self.finds("nowhere", plant)


if __name__ == "__main__":
    unittest.main()
