"""Tests of the page "Try to break it" on the stored results: python3 evidence/break-it/test_page.py

The page is read by its marks (`data-...`, see docs/specs/09-evidence.md), never by its looks."""
import json
import os
import re
import subprocess
import tempfile
import unittest
from html.parser import HTMLParser
from pathlib import Path

HERE = Path(__file__).parent
ATTACKS = HERE.parent / "attacks"
OFFLINE = ATTACKS / "results/offline-2026-12-24-0539.json"
ON_VIRTAX = ATTACKS / "results/live-2026-12-24-0625.json"
GOLDEN = HERE.parent / "golden-3/results/golden-3-2026-12-24-054254.txt"
KILLS = HERE / "tests/kills-example.txt"
PLAIN = {key: value for key, value in os.environ.items() if key != "NO_COLOR"} | {"TERM": "dumb"}
EMPTY = ("area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr")


class Element:
    def __init__(self, tag, attributes, parent):
        self.tag, self.attributes, self.parent, self.children = tag, dict(attributes), parent, []

    def all(self, test=lambda element: True):
        """Every element inside this one that passes, in the order of the page."""
        for child in self.children:
            if isinstance(child, Element):
                if test(child):
                    yield child
                yield from child.all(test)

    def marked(self, mark, value=None):
        return [e for e in self.all(lambda e: mark in e.attributes) if value is None or e.attributes[mark] == value]

    def one(self, mark, value=None):
        found = self.marked(mark, value)
        if len(found) != 1:
            raise AssertionError(f"{len(found)} elements with {mark}={value!r}, and one was wanted")
        return found[0]

    @property
    def heading(self):
        """The text of its only `h3`."""
        found = self.tags("h3")
        if len(found) != 1:
            raise AssertionError(f"{len(found)} h3 in a card, and one was wanted")
        return found[0].text

    def tags(self, tag):
        return list(self.all(lambda element: element.tag == tag))

    @property
    def text(self):
        """What a reader sees, with every run of white space as one space. Styles are not text."""
        if self.tag == "style":
            return ""
        parts = (child if isinstance(child, str) else child.text for child in self.children)
        return " ".join(" ".join(parts).split())


class Reader(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.root = Element("", [], None)
        self.at = self.root

    def handle_starttag(self, tag, attributes):
        element = Element(tag, attributes, self.at)
        self.at.children.append(element)
        if tag not in EMPTY:
            self.at = element

    def handle_endtag(self, tag):
        if tag not in EMPTY and self.at.parent is not None:
            self.at = self.at.parent

    def handle_data(self, data):
        self.at.children.append(data)


class Made:
    """What one call of the program left: its exit code, what it said, and the page if it wrote one."""

    def __init__(self, *arguments, before=None):
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder, "break-it.html")
            if before is not None:
                out.write_text(before, encoding="utf-8")
            done = subprocess.run([HERE / "page", *arguments, "--out", out], capture_output=True, text=True, env=PLAIN)
            self.code, self.said = done.returncode, done.stderr
            self.html = out.read_text(encoding="utf-8") if out.exists() else None
        reader = Reader()
        reader.feed(self.html or "")
        self.page = reader.root

    def card(self, attack, sentence=None):
        """The only card of this attack, or the only one of it with this sentence."""
        found = [card for card in self.page.marked("data-attack", attack) if sentence is None or card.heading == sentence]
        if len(found) != 1:
            raise AssertionError(f"{len(found)} cards of {attack}, and one was wanted")
        return found[0]

    def count(self, what):
        return int(self.page.one("data-count", what).text.split()[0])


def everything():
    return Made("--golden", GOLDEN, "--attacks", ON_VIRTAX, "--attacks", OFFLINE, "--kills", KILLS)


def changed(path, change):
    """A copy of a stored JSON result after `change` did something to it. The caller removes it."""
    result = json.loads(path.read_text(encoding="utf-8"))
    change(result)
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False, encoding="utf-8") as file:
        json.dump(result, file)
    return Path(file.name)


def rewritten(path, *pairs):
    """A copy of a stored text result with each (old, new) replaced, which has to be there once. The caller removes it."""
    text = path.read_text(encoding="utf-8")
    for old, new in pairs:
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False, encoding="utf-8") as file:
        file.write(text)
    return Path(file.name)


ONE_FAILED = (("51 checks, 0 failed\n", "51 checks, 1 failed\n"), ("\nended with: 0\n", "\nended with: 1\n"))


def row(result, attack, *without):
    return next(row for row in result["rows"] if row["attack"] == attack and row["without"] == list(without))


def table(path):
    """What `evidence/attacks/show` says about a result: [(attack, its words, with every defence, without)]."""
    shown = subprocess.run([ATTACKS / "show", path], capture_output=True, text=True, env=PLAIN).stdout
    lines = [re.match(r"^(?:  |->|!!) (X\w+) +(.+?)  +(.+?)  +(.+)$", line) for line in shown.splitlines()]
    return [found.groups() for found in lines if found]


class Attacks(unittest.TestCase):
    def test_each_line_of_the_table_is_one_card_that_says_the_same(self):
        made = everything()
        self.assertEqual((made.code, made.said), (0, ""))
        for path, lines in ((OFFLINE, 13), (ON_VIRTAX, 9)):
            rows = table(path)
            self.assertEqual(len(rows), lines)
            part = made.page.one("data-source", path.name)
            self.assertEqual(len(part.marked("data-attack")), lines)
            for attack, words, held, _ in rows:
                with self.subTest(attack=attack, words=words):
                    cards = [c for c in part.marked("data-attack", attack) if c.heading == words]
                    self.assertEqual(len(cards), 1)
                    self.assertEqual(cards[0].one("data-with").text.lower(), held.lower())

    def test_a_card_says_whether_it_is_stopped_still_works_or_is_not_shown(self):
        made = everything()
        states = {"X3b": "stopped", "X9": "stopped", "X11b": "stopped", "X11c": "still-works", "X4b": "not-shown", "X7b": "not-shown"}
        for attack, state in states.items():
            cards = made.page.marked("data-attack", attack)
            self.assertTrue(cards, attack)
            for card in cards:
                self.assertEqual(card.attributes["data-state"], state, attack)
        self.assertIn("STILL WORKS", made.card("X11c").one("data-with").text)

    def test_a_stopped_attack_has_a_switch_that_shows_it_working_without_its_defence(self):
        made = everything()
        card = made.card("X3b")
        switches = [i for i in card.tags("input") if i.attributes.get("type") == "checkbox"]
        self.assertEqual(len(switches), 1)
        self.assertNotIn("checked", switches[0].attributes)
        labels = [label for label in card.tags("label") if label.attributes.get("for") == switches[0].attributes["id"]]
        self.assertEqual(len(labels), 1)
        self.assertTrue(labels[0].text)
        without = card.one("data-without").text
        self.assertTrue(without.startswith("Works without the time in the pass"), without)
        self.assertIn("test program", without)
        self.assertTrue(made.card("X9").one("data-without").text.startswith("Works without origin or form check"))
        ids = [i.attributes["id"] for i in made.page.tags("input")]
        self.assertEqual(len(ids), len(set(ids)))

    def test_only_a_stopped_attack_has_a_switch(self):
        made = everything()
        self.assertEqual(len(made.page.marked("data-attack")), 28)
        for card in made.page.marked("data-attack"):
            stopped = card.attributes["data-state"] == "stopped"
            with self.subTest(card=card.heading):
                self.assertEqual(len(card.tags("input")), int(stopped))
                self.assertEqual(len(card.marked("data-without")), int(stopped))

    def test_the_counts_are_those_of_the_cards(self):
        made = everything()
        cards = made.page.marked("data-attack")
        self.assertEqual(made.count("scenes"), len(cards))
        self.assertEqual(made.count("scenes"), 28)
        for state, number in (("stopped", 24), ("still-works", 1), ("not-shown", 3), ("not-as-expected", 0)):
            self.assertEqual(made.count(state), number, state)
            self.assertEqual(len([c for c in cards if c.attributes["data-state"] == state]), number, state)

    def test_it_says_that_x10_works_in_a_machine_that_people_share(self):
        note = everything().page.one("data-note", "shared").text
        self.assertIn("X10", note)
        self.assertIn("review", note)
        only_virtax = Made("--attacks", ON_VIRTAX)
        self.assertEqual(only_virtax.page.marked("data-note", "shared"), [])

    def test_an_attack_that_got_through_is_on_the_page_and_in_the_exit_code(self):
        path = changed(OFFLINE, lambda result: row(result, "X3b").update(seen="works"))
        try:
            made = Made("--attacks", path)
        finally:
            path.unlink()
        self.assertEqual(made.code, 1)
        card = made.card("X3b")
        self.assertEqual(card.attributes["data-state"], "not-as-expected")
        self.assertIn("GOT THROUGH", card.one("data-with").text)
        self.assertEqual(card.tags("input"), [])
        self.assertEqual((made.count("not-as-expected"), made.count("stopped")), (1, 10))

    def test_a_defence_that_is_not_shown_to_matter_is_no_longer_called_what_stops_it(self):
        path = changed(OFFLINE, lambda result: row(result, "X3b", "TimeInThePass").update(seen="stopped"))
        try:
            made = Made("--attacks", path)
        finally:
            path.unlink()
        self.assertEqual(made.code, 1)
        self.assertEqual(made.card("X3b").attributes["data-state"], "not-as-expected")
        self.assertNotIn("time in the pass", made.card("X3b").text)

    def test_a_file_that_show_refuses_makes_no_page_and_leaves_the_old_one(self):
        path = changed(OFFLINE, lambda result: result["rows"].remove(row(result, "X11c")))
        try:
            made = Made("--attacks", ON_VIRTAX, "--attacks", path, before="the page of yesterday")
        finally:
            path.unlink()
        self.assertEqual(made.code, 2)
        self.assertIn(path.name, made.said)
        self.assertEqual(made.html, "the page of yesterday")

    def test_without_any_attack_file_there_is_no_page(self):
        made = Made("--kills", KILLS)
        self.assertEqual((made.code, made.html), (2, None))


class Recorded(unittest.TestCase):
    def test_each_group_says_once_when_where_and_from_which_file(self):
        made = everything()
        for path, texts in ((OFFLINE, ("2026-12-24", "without virtax", "a fake", "09e1164e0af5")),
                            (ON_VIRTAX, ("2026-12-24", "on virtax", "vx 0.1.19", "1ee96c1636d8")),
                            (GOLDEN, ("2026-12-24", "on virtax", "vx 0.1.19", "0e88bc5a5570"))):
            part = made.page.one("data-source", path.name)
            recorded = part.one("data-recorded").text
            for text in (*texts, path.name, "Recorded"):
                self.assertIn(text, recorded)
            for card in part.marked("data-attack"):
                self.assertNotIn(path.name, card.text)
                self.assertNotIn(".json", card.text)

    def test_a_card_has_its_sentence_as_a_heading_and_nothing_from_the_file_s_long_text(self):
        card = everything().card("X3b")
        self.assertEqual(card.heading, "Save with a pass after its 60 seconds")
        self.assertNotIn("while its page is still open", card.text)

    def test_text_from_a_file_is_shown_as_text(self):
        path = changed(ON_VIRTAX, lambda result: result["versions"].update(virtax="vx <b>0.1.19</b> & more"))
        try:
            made = Made("--attacks", path)
        finally:
            path.unlink()
        self.assertEqual(made.code, 0)
        self.assertIn("vx &lt;b&gt;0.1.19&lt;/b&gt; &amp; more", made.html)
        self.assertEqual([b for b in made.page.tags("b") if "0.1.19" in b.text], [])

    def test_the_same_files_give_the_same_page_byte_for_byte(self):
        first, second = everything(), everything()
        self.assertEqual((first.code, second.code), (0, 0))
        self.assertEqual(first.html, second.html)

    def test_the_page_runs_nothing_and_loads_nothing(self):
        made = everything()
        self.assertEqual(made.code, 0)
        self.assertTrue(made.html.lower().startswith("<!doctype html>"))
        for tag in ("script", "link", "img", "iframe", "object", "embed", "form", "base", "audio", "video"):
            self.assertEqual(made.page.tags(tag), [], tag)
        for element in made.page.all():
            for name, value in element.attributes.items():
                self.assertFalse(name.startswith("on"), f"{element.tag} {name}")
                self.assertNotIn(name, ("style", "src", "srcset", "action", "formaction", "ping"), element.tag)
                if name == "href":
                    self.assertTrue(value.startswith("#"), value)
        self.assertEqual(len(made.page.tags("style")), 1)
        self.assertNotRegex(made.html, r"(?i)url\(|@import|https?://|javascript:")

    def test_it_says_that_it_is_a_recording_and_whose_page_it_is(self):
        page = everything().page
        self.assertIn("This page runs nothing", page.text)
        self.assertEqual([title.text for title in page.tags("title")], ["Try to break it · Wishtree"])
        self.assertEqual([heading.text for heading in page.tags("h1")], ["Try to break it"])


class GoldenPathThree(unittest.TestCase):
    SENTENCES = {
        "PassOfAnother": "Use Ben's pass while his page is open",
        "MadeUpPass": "Show a pass that we never signed",
        "MadeUpPassForItself": "Show a made-up pass that says Ben uses Ana's machine",
        "NoPass": "Ask for data without a pass",
        "DataOfAnother": "Ask for Ben's work with Ana's own good pass",
        "OldPass": "Use a pass after its page has ended",
    }

    def test_its_six_attacks_are_cards_with_what_stops_each(self):
        made = Made("--golden", GOLDEN, "--attacks", OFFLINE)
        part = made.page.one("data-source", GOLDEN.name)
        self.assertEqual([c.attributes["data-attack"] for c in part.marked("data-attack")], list(self.SENTENCES))
        for attack, sentence in self.SENTENCES.items():
            self.assertEqual(made.card(attack).heading, sentence)
        held = {"PassOfAnother": "the machine named in the pass", "NoPass": "the rule that no pass means no data",
                "DataOfAnother": "the app's rules in the data service", "OldPass": "the end of its page"}
        for attack, defence in held.items():
            card = made.card(attack)
            self.assertEqual(card.attributes["data-state"], "stopped")
            self.assertEqual(card.one("data-with").text, f"Stopped by {defence}")
            self.assertTrue(card.one("data-without").text.startswith(f"Works without {defence}"), attack)

    def test_two_defences_of_which_either_is_enough_are_named_with_or(self):
        card = Made("--golden", GOLDEN, "--attacks", OFFLINE).card("MadeUpPass")
        self.assertEqual(card.one("data-with").text, "Stopped by the machine named in the pass or our signature")
        self.assertTrue(card.one("data-without").text.startswith("Works without both"))

    def test_an_attack_that_never_works_is_not_called_stopped_by_anything(self):
        card = Made("--golden", GOLDEN, "--attacks", OFFLINE).card("MadeUpPassForItself")
        self.assertEqual(card.attributes["data-state"], "not-shown")
        self.assertEqual(card.one("data-with").text, "Gets nothing, also with every defence off")
        self.assertEqual(card.tags("input"), [])

    def test_a_failed_check_is_on_the_page_and_in_the_exit_code(self):
        path = rewritten(GOLDEN, ("    ok  PassOfAnother, all defences on: gets nothing\n", "FAILED  PassOfAnother, all defences on: gets nothing\n"),
                         *ONE_FAILED)
        try:
            made = Made("--golden", path, "--attacks", OFFLINE)
        finally:
            path.unlink()
        self.assertEqual(made.code, 1)
        card = made.card("PassOfAnother")
        self.assertEqual(card.attributes["data-state"], "not-as-expected")
        self.assertIn("GOT THROUGH", card.one("data-with").text)

    def test_an_attack_that_did_not_work_without_its_defence_is_not_called_stopped_by_it(self):
        path = rewritten(GOLDEN, ("    ok  OldPass, without [PageEnd]: works\n", "FAILED  OldPass, without [PageEnd]: works\n"), *ONE_FAILED)
        try:
            made = Made("--golden", path, "--attacks", OFFLINE)
        finally:
            path.unlink()
        self.assertEqual(made.code, 1)
        card = made.card("OldPass")
        self.assertEqual(card.attributes["data-state"], "not-as-expected")
        self.assertNotIn("the end of its page", card.text)

    def test_a_run_that_did_not_end_makes_no_page(self):
        path = rewritten(GOLDEN, ("\nended with: 0\n", "\n"))
        try:
            made = Made("--golden", path, "--attacks", OFFLINE)
        finally:
            path.unlink()
        self.assertEqual((made.code, made.html), (2, None))
        self.assertIn(path.name, made.said)

    def test_a_run_that_counts_no_failure_and_has_one_makes_no_page(self):
        path = rewritten(GOLDEN, ("    ok  OldPass, without [PageEnd]: works\n", "FAILED  OldPass, without [PageEnd]: works\n"))
        try:
            made = Made("--golden", path, "--attacks", OFFLINE)
        finally:
            path.unlink()
        self.assertEqual((made.code, made.html), (2, None))

    def test_a_run_with_fewer_lines_than_it_counted_makes_no_page(self):
        path = rewritten(GOLDEN, ("    ok  NoPass, without [Rules]: gets nothing\n", ""))
        try:
            made = Made("--golden", path, "--attacks", OFFLINE)
        finally:
            path.unlink()
        self.assertEqual((made.code, made.html), (2, None))


class Kills(unittest.TestCase):
    def test_each_kill_is_a_card_with_its_checks(self):
        made = everything()
        part = made.page.one("data-part", "kills")
        cards = part.marked("data-kill")
        self.assertEqual([card.heading for card in cards], [
            "Kill -9 before the switch, with the database changed already",
            "The same, and kill -9 again in the middle of going back",
            "Kill -9 right after the next switch, before anybody wrote it down"])
        self.assertEqual([card.attributes["data-state"] for card in cards], ["held", "held", "held"])
        checks = [item.text for item in cards[0].tags("li")]
        self.assertIn("after going back: each of 39 answered saves is there once", checks)
        self.assertEqual(len(checks), 7)
        self.assertEqual(made.count("kills"), 3)
        recorded = part.one("data-recorded").text
        for text in ("44 checks, 0 failed", "2026-12-24", "vx 0.1.19", "1272815", KILLS.name):
            self.assertIn(text, recorded)

    def test_no_time_of_the_run_is_on_the_page(self):
        text = everything().page.one("data-part", "kills").text
        for time in ("2063", "1721", "2293", "163 s", "752 ms", " ms"):
            self.assertNotIn(time, text)

    def test_a_failed_check_after_a_kill_is_on_the_page_and_in_the_exit_code(self):
        path = rewritten(KILLS, ("    ok  after two kills: each of 53 answered saves is there once\n",
                                 "FAILED  after two kills: each of 53 answered saves is there once: wanted '0', got '2'\n"),
                         ("44 checks, 0 failed, 163 s\n", "44 checks, 1 failed, 163 s\n"), ("\nended with: 0\n", "\nended with: 1\n"))
        try:
            made = Made("--attacks", OFFLINE, "--kills", path)
        finally:
            path.unlink()
        self.assertEqual(made.code, 1)
        states = [card.attributes["data-state"] for card in made.page.marked("data-kill")]
        self.assertEqual(states, ["held", "failed", "held"])
        self.assertIn("FAILED", made.page.marked("data-kill")[1].text)

    def test_a_kill_log_that_did_not_end_makes_no_page(self):
        path = rewritten(KILLS, ("\nended with: 0\n", "\n"))
        try:
            made = Made("--attacks", OFFLINE, "--kills", path)
        finally:
            path.unlink()
        self.assertEqual((made.code, made.html), (2, None))

    def test_without_a_stored_run_it_says_so(self):
        made = Made("--attacks", OFFLINE)
        self.assertEqual(made.code, 0)
        part = made.page.one("data-part", "kills")
        self.assertEqual(part.marked("data-kill"), [])
        self.assertIn("No run is stored", part.text)
        self.assertEqual(made.count("kills"), 0)


class Faults(unittest.TestCase):
    def test_it_says_that_no_planted_fault_was_measured(self):
        part = everything().page.one("data-part", "faults")
        self.assertIn("not measured yet", part.text)
        self.assertEqual(part.marked("data-attack"), [])


if __name__ == "__main__":
    unittest.main()
