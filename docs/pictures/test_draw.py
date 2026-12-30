"""Tests the README's pictures: `python3 docs/pictures/test_draw.py`. It needs only Python.

It says that the stored pictures are what draw.py draws, that their steps have the names of the lists in docs/RESULTS.md, that
what request.svg says about its runs is in the runs' own files, and that GitHub can show them. It says nothing about
how they look: somebody has to look. Whether shapes.json is still what the website's drawings give is not tested
here, because it needs node: `node docs/pictures/shapes.mjs --check`."""
import pathlib
import re
import sys
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import draw  # noqa: E402

RESULTS = (ROOT / "docs/RESULTS.md").read_text(encoding="utf-8")


class ThePictures(unittest.TestCase):
    def test_each_stored_picture_is_what_draw_writes_now(self):
        for name, make in draw.PICTURES.items():
            with self.subTest(name):
                self.assertEqual((HERE / name).read_text(encoding="utf-8"), make().svg())

    def test_the_results_show_each_drawing_and_the_readme_the_name_and_the_wish(self):
        self.assertEqual(sorted(re.findall(r"\]\(pictures/([\w-]+\.svg)\)", RESULTS)), sorted(draw.PICTURES))
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        self.assertEqual(re.findall(r"\]\(docs/pictures/([\w-]+\.svg)\)", readme), [*draw.FRONT_PAGE, "wishtree.svg"])

    def test_a_picture_needs_nothing_from_outside_and_has_its_words_for_a_screen_reader(self):
        # GitHub shows a picture of a README as an image: no font, no script and no other file is loaded for it.
        for name, make in draw.PICTURES.items():
            svg = make().svg()
            with self.subTest(name):
                self.assertNotRegex(svg, r"<text|<script|<image|<style|@font-face|font-family")
                self.assertEqual([link for link in re.findall(r'href="([^"]*)"', svg) if not link.startswith("#")], [])
                self.assertEqual([link for link in re.findall(r"url\(([^)]*)\)", svg) if not link.startswith("#")], [])
                self.assertRegex(svg, r'<title id="title">[^<]{20,}</title>')
                says = re.search(r'<desc id="says">([^<]+)</desc>', svg).group(1)
                self.assertGreater(len(says.split()), 40)
                self.assertNotRegex(says, r"[{}]")  # a number that was meant to be filled in
                # every letter that is used is there once, and so is the tree
                used = set(re.findall(r'<use href="#([^"]+)"', svg))
                self.assertEqual(sorted(used), sorted(re.findall(r'<(?:path|g) id="([^"]+)"', svg)))

    def test_no_picture_calls_a_person_she_or_he(self):
        # The README and the website go without pronouns for the people of the story.
        for name, make in draw.PICTURES.items():
            sheet = make()
            with self.subTest(name):
                self.assertNotRegex(sheet.says + " " + " ".join(sheet.texts), r"(?i)\b(she|her|hers|he|his|him)\b")

    def test_a_text_without_letters_is_named(self):
        sheet = draw.Sheet(10, 10, "a title", "words")
        with self.assertRaises(SystemExit) as refused:
            sheet.words(0, 0, "a text that no picture has", 10)
        self.assertIn("a text that no picture has", str(refused.exception))
        self.assertIn("letters.py", str(refused.exception))


def listed(heading):
    """The names of the numbered steps under a heading of docs/RESULTS.md, in their order."""
    part = RESULTS.split(f"\n### {heading}\n")[1].split("\n#")[0]
    return re.findall(r"(?m)^\d+\. \*\*([^*]+?)\.?\*\*", part)


class TheSteps(unittest.TestCase):
    """The pictures name the steps as the lists in docs/RESULTS.md do, with the same numbers."""

    def test_the_steps_of_both_pictures_are_those_of_the_lists(self):
        self.assertEqual(len(listed("A wish")), 6 if draw.OKAY else 5)
        self.assertEqual([name for _, name, _ in draw.steps("wish", draw.OKAY)], listed("A wish"))
        self.assertEqual([name for _, name, _ in draw.steps("update")], listed("An update"))
        for file, heading in (("wishtree.svg", "A wish"), ("update.svg", "An update")):
            sheet = draw.PICTURES[file]()
            for number, name in enumerate(listed(heading), 1):
                with self.subTest(file=file, step=name):
                    # the name stands in the picture, and its number with it in the words for a screen reader
                    self.assertIn(name, sheet.texts)
                    self.assertIn(f"{number} {name}", sheet.says)

    def test_the_fourth_tree_tells_of_sharing_as_the_results_do(self):
        # docs/RESULTS.md says that sharing ran once on virtax, with one joining. The picture may not say "not open yet"
        # then, and it shows Mira's branch, with which nobody joined: so it says that the run had another wish.
        self.assertIn("[It ran once on virtax](../evidence/shared-branch/README.md), with one test program joining", RESULTS)
        sheet = draw.wishtree()
        for words in ("Others can use it", "a shared branch", "ran once on virtax: one person joined,", "with another person’s wish"):
            with self.subTest(words=words):
                self.assertIn(words, sheet.texts)
        for words in ("not open yet", "Next:", "dashed"):
            with self.subTest(gone=words):
                self.assertNotIn(words, " ".join(sheet.texts) + " " + sheet.says)
        # one other person stands on the branch, as one joined in the run
        self.assertEqual(len(draw.shapes()["tree"]["stages"]["6"]["places"]["others"]), 1)

    def test_the_numbers_on_the_twig_are_those_of_the_list(self):
        for okay in (False, True):
            listed = {name: number for number, name, _ in draw.steps("wish", okay)}
            phases = draw.shapes()["tree"]["stages"]["4"]["places_okay" if okay else "places"]["phases"]
            with self.subTest(okay=okay):
                self.assertEqual({phase["name"]: phase["n"] for phase in phases}, {name: number for name, number in listed.items() if name not in ("Ask", "Keep")})
                under_the_tree = " ".join(draw.wishtree(okay=okay).texts)
                for phase in phases:
                    self.assertIn(f"{phase['n']} {phase['name']}", under_the_tree)

    def test_checking_your_wish_is_in_the_picture_only_with_its_setting(self):
        self.assertIs(draw.OKAY, True)  # as long as the list in docs/RESULTS.md has the step: this line and the setting change together
        off, on = draw.wishtree(okay=False), draw.wishtree(okay=True)
        self.assertEqual(draw.wishtree().svg(), on.svg())
        self.assertNotIn("checking", (off.says + " ".join(off.texts)).lower())
        self.assertIn("Checking your wish", on.texts)  # in the list
        # and at our server in the diagram: the words that the website's diagram has only with the setting
        drawn = draw.shapes()["diagram"]["wish"]
        words = lambda markup: re.findall(r"<text [^>]*>([^<]*)</text>", markup)
        only_with_it = [word for word in words(drawn["okay"]) if word not in words(drawn["plain"]) and not word.isdigit()]
        self.assertEqual([word.lower() for word in only_with_it], ["checking your wish"])
        self.assertEqual([word for word in only_with_it if word not in on.texts], [])
        self.assertIn("2 Checking your wish, 3 The test first, 4 Build, 5 Try, 6 Keep", on.says)
        self.assertIn("1 Ask, 2 The test first, 3 Build, 4 Try, 5 Keep", off.says)
        self.assertIn("step 5, Keep", off.says)
        self.assertIn("step 6, Keep", on.says)
        # with the phase, nothing is copied at Ask: the copy is named one panel later, under the steps that run on it
        self.assertIn("1 Ask · a thin twig: a copy (a fork)", off.texts)
        self.assertIn("1 Ask · a thin twig", on.texts)
        self.assertEqual(on.texts[on.texts.index("2 Checking your wish"):][:3], ["2 Checking your wish", "3 The test first · 4 Build · 5 Try", "on a copy (a fork)"])
        # letters.json has the letters of both, so the setting alone can be changed
        self.assertIn("6 Keep · a branch of its own", on.texts)


class TheDrawings(unittest.TestCase):
    """The tree and the diagrams are the website's, with their own words."""

    def test_the_words_of_the_websites_diagram_are_in_the_picture_as_outlines(self):
        drawn = draw.shapes()
        for name, markup in (("wishtree.svg", drawn["diagram"]["wish"]["plain"]), ("update.svg", drawn["diagram"]["update"])):
            words = re.findall(r"<text [^>]*>([^<]*)</text>", markup)
            sheet = draw.PICTURES[name]()
            with self.subTest(name):
                self.assertGreater(len(words), 10)
                self.assertEqual([word for word in words if word not in sheet.texts], [])
        self.assertIn("old + wish", draw.update().texts)  # the update is drawn at Compare
        # the person of an update is the owner, who decides at step 4: Mira's name stands at the app alone
        self.assertIn("the owner", draw.update().texts)
        self.assertNotIn("Mira", draw.update().texts)
        self.assertIn("Mira’s app", draw.update().texts)
        self.assertRegex(draw.update().says, r"3 Compare.*Compare is the step that the drawing shows")

    def test_shapes_json_says_which_two_files_it_was_made_from(self):
        made = draw.shapes()["from"]
        self.assertEqual(sorted(made), ["one-diagram.js", "one-tree.js"])
        for name, sha in made.items():
            self.assertTrue((ROOT / "site/src" / name).is_file())
            self.assertRegex(sha, r"^[0-9a-f]{64}$")

    def test_a_text_that_cannot_become_outlines_is_refused(self):
        sheet = draw.Sheet(10, 10, "a title", "words")
        for markup in ('<text x="1" y="2" font-size="9" font-weight="700" fill="#000" transform="rotate(9)">Ask</text>', '<text x="1" y="2"><tspan>Ask</tspan></text>'):
            with self.subTest(markup), self.assertRaises(SystemExit) as refused:
                draw.lettered(sheet, markup)
            self.assertIn("outlines", str(refused.exception))

    def test_a_diagram_with_other_grounds_is_refused(self):
        drawn = draw.shapes()
        sheet = draw.Sheet(10, 10, "a title", "words")
        with self.assertRaises(SystemExit) as refused:
            draw.diagram(sheet, drawn, drawn["diagram"]["update"].replace('fill="#dce8ee"', 'fill="#ffffff"', 1), 0, 0)
        self.assertIn("diagram()", str(refused.exception))


class TheRequest(unittest.TestCase):
    def test_the_hostile_version_got_nothing_in_as_many_runs_as_the_picture_says(self):
        says = re.search(r'<desc id="says">([^<]+)</desc>', draw.request().svg()).group(1)
        self.assertIn("51 of 51 checks, in each of two runs on 24 December 2026", says)
        # The picture is about that day. A later run is told in the README (evidence/check-readme).
        runs = sorted((ROOT / "evidence/golden-3/results").glob("golden-3-2026-12-24-*[0-9].txt"))
        self.assertEqual(len(runs), 2)
        for path in runs:
            with self.subTest(path.name):
                self.assertRegex(path.read_text(encoding="utf-8"), r"(?m)^51 checks, 0 failed$")
        self.assertIn("It tries six ways to get data that isn't theirs", (ROOT / "evidence/golden-3/README.md").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
