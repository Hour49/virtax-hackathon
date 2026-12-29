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
OFFLINE = ATTACKS / "results/offline-2026-12-24-2246.json"
ON_VIRTAX = ATTACKS / "results/live-2026-12-24-0625.json"
GOLDEN = HERE.parent / "golden-3/results/golden-3-2026-12-24-054254.txt"
KILLS = HERE / "tests/kills-example.txt"
FAULTS = HERE.parent / "faults/results/2026-12-24-125242.json"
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
    return Made("--golden", GOLDEN, "--attacks", ON_VIRTAX, "--attacks", OFFLINE, "--kills", KILLS, "--faults", FAULTS)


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
        for path, lines in ((OFFLINE, 16), (ON_VIRTAX, 9)):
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
        for button in ("sign out", "Use this"):
            card = made.card("X9", f'Press our "{button}" from an app page')
            self.assertTrue(card.one("data-without").text.startswith("Works without origin or form check"), button)
        ids = [i.attributes["id"] for i in made.page.tags("input")]
        self.assertEqual(len(ids), len(set(ids)))

    def test_only_a_stopped_attack_has_a_switch(self):
        made = everything()
        self.assertEqual(len(made.page.marked("data-attack")), 31)
        for card in made.page.marked("data-attack"):
            stopped = card.attributes["data-state"] == "stopped"
            with self.subTest(card=card.heading):
                self.assertEqual(len(card.tags("input")), int(stopped))
                self.assertEqual(len(card.marked("data-without")), int(stopped))

    def test_the_counts_are_those_of_the_cards(self):
        made = everything()
        cards = made.page.marked("data-attack")
        self.assertEqual(made.count("scenes"), len(cards))
        self.assertEqual(made.count("scenes"), 31)
        for state, number in (("stopped", 26), ("still-works", 2), ("not-shown", 3), ("not-as-expected", 0)):
            self.assertEqual(made.count(state), number, state)
            self.assertEqual(len([c for c in cards if c.attributes["data-state"] == state]), number, state)

    def test_it_says_at_the_top_how_many_attacks_were_not_tried(self):
        for made, says in ((everything(), "One attack was not tried in these runs."), (Made("--attacks", ON_VIRTAX), "")):
            lead = next(e for e in made.page.tags("p") if e.attributes.get("class") == "lead").text
            with self.subTest(says=says):
                self.assertIn(says, lead)
                self.assertEqual("not tried" in lead, bool(says))

    def test_it_says_that_x10_works_in_a_machine_that_people_share(self):
        note = everything().page.one("data-note", "shared").text
        self.assertIn("X10", note)
        # A branch can be shared, and a machine never is (docs/specs/13-shared-branch.md).
        self.assertIn("whoever uses another person's change gets a machine of their own.", note)
        self.assertNotIn("not open yet", note)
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
        self.assertEqual((made.count("not-as-expected"), made.count("stopped")), (1, 12))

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
        for path, texts in ((OFFLINE, ("2026-12-24", "without virtax", "a fake", "8eb954ade3cf")),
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
                    self.assertTrue(value.startswith("#") or (element.tag == "a" and value in ("/", "/end-it/", "/past-us/")), value)
        self.assertEqual(len(made.page.tags("style")), 1)
        self.assertNotRegex(made.html, r"(?i)url\(|@import|https?://|javascript:")

    def test_it_says_that_it_is_a_recording_and_whose_page_it_is(self):
        page = everything().page
        self.assertIn("This page runs nothing", page.text)
        self.assertIn("every card comes from a stored run, and each group says if that was on virtax", page.text)
        self.assertEqual([title.text for title in page.tags("title")], ["Try to break it · Wishtree"])
        self.assertEqual([heading.text for heading in page.tags("h1")], ["Try to break it"])

    def test_it_leads_to_the_front_page_and_to_the_two_pages_where_a_stranger_tries_something(self):
        past_us = ("/past-us/", "Try to get a mistake past us")
        for made, faults in ((everything(), [past_us]), (Made("--golden", GOLDEN, "--attacks", OFFLINE), [])):
            links = [(link.attributes["href"], link.text) for link in made.page.tags("a") if not link.attributes["href"].startswith("#")]
            self.assertEqual(links, [("/", "Wishtree"), ("/end-it/", "End our server at any moment"), *faults])
            self.assertIn("our update code in your browser, virtax and the database are stand-ins there", made.page.text)
            # Never the link without what is no virtax there.
            self.assertEqual(made.page.text.count("The pages are a recording from containers with a stand-in for the database, and nothing there is virtax."), len(faults))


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

    def test_the_page_says_that_a_test_program_was_killed(self):
        page = everything().page
        text = page.one("data-part", "kills").text
        self.assertIn("A test program with the same code moved everybody", text)
        self.assertIn("does not show a pause that our switch has since then", text)
        self.assertIn("On 28 December 2026 our script killed the real server on virtax in that pause, just before the backup was asked for. We chose that moment, and the script had stopped the server first. No AI took part. Each answered save was there once", text)
        self.assertNotIn("made without a run", text)
        self.assertNotIn("our controller", page.one("data-count", "kills").text)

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
        self.assertEqual(made.count("not-as-expected"), 1)

    LEFT_OVER = HERE.parent / "copy-switch/results/live-switch-2026-12-24-190446.txt"
    PLAIN_WORDS = ("In plain words: an app that nobody needed and its two snapshots were left over until the next start of our controller, because our test script "
                   "began updates before the last one was cleared up. Each of 90 answered saves was there.")

    def named(self, *pairs, name=None):
        """The page of the stored run in which an app was left over, with this text changed, under its own name or another one."""
        text = self.LEFT_OVER.read_text(encoding="utf-8")
        for old, new in pairs:
            self.assertEqual(text.count(old), 1, old)
            text = text.replace(old, new)
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder, name or self.LEFT_OVER.name)
            path.write_text(text, encoding="utf-8")
            return Made("--attacks", OFFLINE, "--kills", path)

    def test_the_run_that_left_an_app_over_says_so_in_plain_words(self):
        made = self.named()
        self.assertEqual(made.code, 1)
        self.assertEqual(made.page.one("data-plain").text, self.PLAIN_WORDS)
        self.assertEqual(made.count("not-as-expected"), 2)

    def test_no_other_run_gets_the_plain_words_of_that_one(self):
        self.assertEqual(everything().page.marked("data-plain"), [])
        self.assertEqual(self.named(name="live-switch-2026-12-31-120000.txt").page.marked("data-plain"), [])

    def test_the_plain_words_are_gone_if_something_else_failed_too(self):
        counted = ("49 checks, 2 failed", "49 checks, 3 failed")
        for text in ("at the end: each of 90 answered saves is there once", "after going back: every line of the people can be read"):
            with self.subTest(text=text):
                made = self.named((f"    ok  {text}: wanted and got '0'", f"FAILED  {text}: wanted '0', got '1'"), counted)
                self.assertEqual(made.page.marked("data-plain"), [])
                self.assertIn("FAILED", made.page.one("data-part", "kills").text)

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
        self.assertIn("This page was made without a run with kills", part.text)
        self.assertEqual(made.count("kills"), 0)


class OnNoCard(unittest.TestCase):
    """What a file says and no card can show is said by its group."""

    def group(self, path, *arguments):
        """The exit code, the text of the group of this file, and the states of its cards. Removes the file."""
        try:
            made = Made("--attacks", OFFLINE, *arguments, path)
        finally:
            path.unlink()
        group = made.page.one("data-source", path.name)
        cards = group.marked("data-attack") + group.marked("data-kill")
        self.assertEqual(made.count("not-as-expected"), group.text.count("NOT AS EXPECTED."))
        return made.code, group.text, {card.attributes["data-state"] for card in cards}

    def test_a_failure_that_is_on_no_card_is_said_by_its_group(self):
        path = rewritten(GOLDEN, ("    ok  Ana gets their own work", "FAILED  Ana gets their own work"), *ONE_FAILED)
        code, text, states = self.group(path, "--golden")
        self.assertEqual((code, states), (1, {"stopped", "not-shown"}))
        self.assertIn("NOT AS EXPECTED. FAILED: Ana gets their own work and nobody else's", text)

        path = rewritten(KILLS, ("    ok  people see the new app\n", "FAILED  people see the new app: wanted '1', got '0'\n"),
                         ("44 checks, 0 failed, 163 s\n", "44 checks, 1 failed, 163 s\n"), ("\nended with: 0\n", "\nended with: 1\n"))
        code, text, states = self.group(path, "--kills")
        self.assertEqual((code, states), (1, {"held"}))
        self.assertIn("NOT AS EXPECTED. FAILED: people see the new app", text)

    def test_a_run_that_ended_badly_after_good_checks_is_not_shown_as_a_good_one(self):
        for file, argument in ((GOLDEN, "--golden"), (KILLS, "--kills")):
            with self.subTest(argument):
                code, text, _ = self.group(rewritten(file, ("\nended with: 0\n", "\nended with: 1\n")), argument)
                self.assertEqual(code, 1)
                self.assertIn("NOT AS EXPECTED. Every check is as expected, but the run ended with 1.", text)

    def test_a_file_that_was_made_by_hand_says_so_on_the_page(self):
        note = "The file says about itself: a fixture for test_page.py. Nobody's run wrote this file"
        self.assertIn(note, everything().page.one("data-source", KILLS.name).text)
        code, text, _ = self.group(rewritten(GOLDEN, ("\nvirtax: ", "\nnote:     put together by hand\nvirtax: ")), "--golden")
        self.assertEqual(code, 0)
        self.assertIn("The file says about itself: put together by hand", text)


def forget(*names):
    """As if nobody had noticed these faults: each says the same as its wish does without the fault."""
    def change(result):
        wishes = {line["wish"]: line for line in result["lines"] if line["id"].startswith("W")}
        for line in result["lines"]:
            if line["id"] in names:
                line.update({key: value for key, value in wishes[line["wish"]].items() if key != "id"})
    return change


class Faults(unittest.TestCase):
    """The stored result 2026-12-24-125242.json never changes, so what it says can stand here."""

    def made(self, change=None):
        """The page with this result, after `change` did something to a copy of it."""
        if change is None:
            return Made("--attacks", OFFLINE, "--faults", FAULTS)
        path = changed(FAULTS, change)
        try:
            return Made("--attacks", OFFLINE, "--faults", path)
        finally:
            path.unlink()

    def line(self, made, name):
        found = made.page.one("data-line", name)
        return found.attributes["data-state"], found.one("data-with").text

    def test_both_halves_are_there_with_every_line_and_its_state(self):
        made = self.made()
        self.assertEqual((made.code, made.said), (0, ""))
        states = {half: {line.attributes["data-line"]: line.attributes["data-state"] for line in made.page.one("data-half", half).marked("data-line")}
                  for half in ("faults", "harmless")}
        self.assertEqual(states["faults"], {"F01": "noticed", "F02": "noticed", "F03": "noticed", "F04": "missed", "F05": "noticed"})
        self.assertEqual(states["harmless"], {"H01": "passed", "H02": "asked", "H03": "stopped", "H04": "asked", "H05": "stopped"})

    def test_the_two_counts_are_those_of_the_lines_and_stand_together(self):
        page = self.made().page
        self.assertTrue(page.one("data-count", "noticed").text.startswith("4 of 5 "))
        self.assertTrue(page.one("data-count", "false-alarms").text.startswith("2 of 5 "))
        self.assertIn("4 of 5 noticed by at least one test", page.one("data-half", "faults").text)
        self.assertIn("2 of 5 stopped by mistake. A person is asked about 2 more", page.one("data-half", "harmless").text)

        def two_less(result):
            result["lines"] = [line for line in result["lines"] if line["id"] not in ("F04", "H05")]
        page = self.made(two_less).page
        self.assertTrue(page.one("data-count", "noticed").text.startswith("4 of 4 "))
        self.assertTrue(page.one("data-count", "false-alarms").text.startswith("1 of 4 "))
        self.assertIn("1 of 4 stopped by mistake. A person is asked about 2 more", page.one("data-half", "harmless").text)

    def test_a_line_says_who_noticed_it_and_what_they_do(self):
        made = self.made()
        for name, verdict in {
            "F01": "Noticed by the check of the wish (stops it) and the comparison (asks a person)",
            "F02": "Noticed by the comparison with the owner's journeys (stops it)",
            "F03": "Noticed by the comparison (asks a person)",
            "F04": "NOBODY NOTICED IT. It is stopped, but so is the right version without the fault",
            "H01": "Let through",
            "H02": "A person is asked, also without this change",
            "H03": "STOPPED, a false alarm, by the comparison, also without this change",
        }.items():
            with self.subTest(name):
                self.assertEqual(self.line(made, name)[1], verdict)

    def test_a_check_that_stops_a_harmless_change_is_a_false_alarm_only_if_it_lets_the_right_version_through(self):
        def stop(*names):
            def change(result):
                for line in result["lines"]:
                    if line["id"] in names:
                        line["checks_of_the_app"][0] = {"passes": False, "failed": {"reason": "not_found", "scene": 1, "step": 1}}
            return change
        made = self.made(stop("H01"))
        self.assertEqual(self.line(made, "H01"), ("stopped", "STOPPED, a false alarm, by the app's own checks"))
        self.assertTrue(made.page.one("data-count", "false-alarms").text.startswith("3 of 5 "))
        # H01 is a change to the version of wish 6, and W06 is that version without it.
        made = self.made(stop("H01", "W06"))
        self.assertEqual(self.line(made, "H01"), ("passed", "Let through. The app's own checks stop the right version without this change, too"))
        self.assertTrue(made.page.one("data-count", "false-alarms").text.startswith("2 of 5 "))

    def test_each_line_has_the_sentence_of_the_list_and_every_line_of_the_list_has_one(self):
        words = json.loads((HERE.parent / "faults/words.json").read_text(encoding="utf-8"))
        lines = json.loads((HERE.parent / "faults/lines.json").read_text(encoding="utf-8"))
        self.assertLessEqual({line["id"] for line in lines}, set(words))
        for line in self.made().page.marked("data-line"):
            self.assertIn(words[line.attributes["data-line"]], line.text)

    def test_a_result_without_one_half_or_with_a_line_that_nobody_can_read_makes_no_page(self):
        def without(*names):
            return lambda result: result.update(lines=[line for line in result["lines"] if not line["id"].startswith(names)])
        for name, change, reason in (
            ("no harmless change", without("H"), "harmless"),
            ("no fault", without("F"), "fault"),
            ("without what it is compared with", without("W01"), "W01"),
            ("a line twice", lambda result: result["lines"].append(result["lines"][0]), "F01"),
            ("no sentence", lambda result: result["lines"][0].update(id="F99"), "F99"),
            ("no lines", lambda result: result.pop("lines"), "lines"),
        ):
            with self.subTest(name):
                made = self.made(change)
                self.assertEqual((made.code, made.html), (2, None))
                self.assertIn(reason, made.said)

    def test_it_says_when_where_and_whether_the_run_was_the_usual_one(self):
        usual = self.made().page.one("data-source", FAULTS.name)
        recorded = usual.one("data-recorded").text
        for text in ("Recorded without virtax", "2026-12-24", "a fake", "commit 3c0d3e18978b,", FAULTS.name):
            self.assertIn(text, recorded)
        self.assertNotIn("run.sh", usual.text)
        for name, text in (("2026-12-24-125739.json", "OLD_LABEL=1 evidence/faults/run.sh"),
                           ("2026-12-24-124114.json", "commit 40d9c25c3ee7 with changes that are not committed,")):
            made = Made("--attacks", OFFLINE, "--faults", FAULTS.parent / name)
            self.assertIn(text, made.page.one("data-source", name).text)

    def test_without_a_file_the_part_says_so_and_nothing_is_counted(self):
        made = Made("--attacks", OFFLINE)
        self.assertEqual(made.code, 0)
        self.assertIn("made without a result", made.page.one("data-part", "faults").text)
        self.assertEqual([made.page.marked("data-count", name) for name in ("noticed", "false-alarms")], [[], []])

    LATER = "of them only by a rule that we wrote after we had seen them slip through. Before it: "

    def with_before(self, change, now=lambda result: None):
        """The page with this result, and with a changed copy of it as the run before a rule. `now` changes the newer one."""
        path, newer = changed(FAULTS, change), changed(FAULTS, now)
        try:
            return Made("--attacks", OFFLINE, "--faults", newer, "--before", path), path.name
        finally:
            path.unlink()
            newer.unlink()

    def test_faults_that_only_a_later_rule_notices_are_named_beside_the_count(self):
        for slipped, words in ((["F01"], f"1 {self.LATER}3 of 5"), (["F01", "F03"], f"2 {self.LATER}2 of 5")):
            with self.subTest(slipped=slipped):
                made, name = self.with_before(forget(*slipped))
                self.assertEqual((made.code, made.said), (0, ""))
                top, half = made.page.one("data-count", "noticed").text, made.page.one("data-half", "faults").text
                self.assertTrue(top.startswith("4 of 5 "), top)
                self.assertIn(words, top)
                self.assertIn(words, half)
                self.assertIn(name, half)
                self.assertNotIn("a rule that we wrote", made.page.one("data-half", "harmless").text)
                self.assertEqual(len(made.page.marked("data-line")), 10)

    def test_a_fault_that_was_noticed_before_and_slips_through_now_is_said_too(self):
        for lost, count, words in ((["F01"], "3 of 5 ", ". Noticed then, and no longer: 1"), ([], "4 of 5 ", None)):
            with self.subTest(lost=lost):
                made, _ = self.with_before(forget("F03"), now=forget(*lost))
                self.assertEqual(made.code, 0, made.said)
                top, half = made.page.one("data-count", "noticed").text, made.page.one("data-half", "faults").text
                self.assertTrue(top.startswith(count), top)
                for text in (top, half):
                    self.assertIn(f"1 {self.LATER}3 of 5{words or ''}", text)
                    self.assertEqual("and no longer" in text, words is not None)

    def test_without_a_run_before_nobody_speaks_of_a_later_rule(self):
        self.assertNotIn("a rule that we wrote", self.made().page.text)

    def test_a_run_before_that_says_nothing_about_a_rule_makes_no_page(self):
        def one_fault_less(result):
            result["lines"] = [line for line in result["lines"] if line["id"] != "F02"]
        def not_the_usual_run(result):
            forget("F01")(result)
            result["command"] = "OLD_LABEL=1 evidence/faults/run.sh"
        for name, change, reason in (
            ("other faults", one_fault_less, "has not the same faults"),
            ("nothing slipped through that is noticed now", lambda result: None, "no fault is noticed only now"),
            ("not a result", lambda result: result.pop("lines"), "has not the form of a result"),
            ("not the usual run", not_the_usual_run, "OLD_LABEL=1 evidence/faults/run.sh"),
        ):
            with self.subTest(name):
                made, file = self.with_before(change)
                self.assertEqual((made.code, made.html), (2, None))
                self.assertIn(reason, made.said)
                self.assertIn(file, made.said)
        made = Made("--attacks", OFFLINE, "--before", FAULTS)
        self.assertEqual((made.code, made.html), (2, None))
        self.assertIn("--before needs a --faults file", made.said)

    def test_a_page_takes_one_result_only(self):
        made = Made("--attacks", OFFLINE, "--faults", FAULTS, "--faults", FAULTS)
        self.assertEqual((made.code, made.html), (2, None))


if __name__ == "__main__":
    unittest.main()
