"""Tests evidence/film/draw-words without a browser: `python3 evidence/film/test_draw_words.py`.

The browser is a stand-in that writes a stored picture where it is told to. So this says nothing about what the
pictures look like: only which pages the browser is given, and what the command refuses.
"""
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
RUN = "evidence/golden-2/results/golden-2-2026-12-24-173307.txt"
PLANT = "evidence/golden-2/planted/plant.py"
RESTS_ON = ("README.md", "docs/DEMO.md", "evidence/golden-1/results/golden-1-2026-12-24-185024.txt", RUN, PLANT, "evidence/first-test-2/RESULT.md", "spikes/live/README.md", "evidence/ten-wishes/README.md", "evidence/faults/README.md")
FAULTS = "evidence/faults/results/2026-12-24-162200.json"
NAMES = ["title", "code-line", "code-line-checks", "stored-sentence", "four-lines-1", "four-lines-2", "four-lines-3", "four-lines-4", "end"]
BROWSER = """#!/usr/bin/env bash
echo "$*" >>"$CALLS"
for word; do case $word in --screenshot=*) cp "$STORED" "${word#--screenshot=}" ;; esac; done
exit "${BROWSER_ENDS:-0}"
"""


class TheWords(unittest.TestCase):
    def setUp(self):
        self.tree = pathlib.Path(tempfile.mkdtemp(prefix="film-words-"))
        self.addCleanup(shutil.rmtree, self.tree, True)
        for name in ("evidence/film/draw-words", "evidence/film/words.html", "evidence/film/five-copies.png", *RESTS_ON, FAULTS, "evidence/faults/show.py"):
            (self.tree / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / name, self.tree / name)
        self.film, self.calls = self.tree / "evidence/film", self.tree / "calls"
        browser = self.tree / "browser"
        browser.write_text(BROWSER)
        browser.chmod(0o755)
        self.env = {"PATH": "/usr/bin:/bin", "HOME": str(self.tree), "CHROME": str(browser), "CALLS": str(self.calls), "STORED": str(self.film / "five-copies.png")}

    def draw(self, out):
        return subprocess.run([sys.executable, "-B", self.film / "draw-words", out], env=self.env, capture_output=True, text=True, timeout=60)

    def change(self, name, old, new):
        file = self.tree / name
        text = file.read_text(encoding="utf-8")
        self.assertEqual(text.count(old), 1, f"{name} has not once: {old}")
        file.write_text(text.replace(old, new), encoding="utf-8")

    def refused_before_the_browser(self, sentence):
        done = self.draw(self.tree / "out")
        self.assertEqual(done.returncode, 1, done.stderr)
        self.assertIn(sentence, done.stderr)
        self.assertFalse(self.calls.exists())
        self.assertFalse((self.tree / "out").exists())

    def test_nine_pictures_of_one_page_with_one_word_changed(self):
        out = self.tree / "out"
        done = self.draw(out)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(done.stdout.split(), [f"{out}/{name}.png" for name in NAMES])
        page = (self.film / "words.html").read_text(encoding="utf-8")
        shots = []
        for name in NAMES:
            before, body, after = (out / f"{name}.html").read_text(encoding="utf-8").partition('<body class="')
            shot, _, rest = after.partition('">')
            self.assertEqual(before + body + 'SHOT">' + rest, page)
            shots.append(shot)
        self.assertEqual(shots, ["title", "code", "checks", "sentence", "n1", "n2", "n3", "n4", "end"])
        # Each word that is put into the body shows something: the page's style knows it.
        for shot in shots:
            self.assertIn(f"body.{shot} ", page)
        self.assertEqual(len(self.calls.read_text().splitlines()), 9)

    def test_a_number_on_the_page_that_its_file_does_not_have_is_refused(self):
        self.change("evidence/film/words.html", "6 did.", "7 did.")
        self.refused_before_the_browser("draw-words: the page does not say once: <b>Our target: 9 of 10 wishes survive an update. 6 did.</b>")

    def test_a_file_that_no_longer_says_what_the_page_rests_on_is_refused(self):
        for name, old, new in (("spikes/live/README.md", "14 MiB for one more, against 22 for a fork", "14 MiB for one more, against 19 for a fork"),
                               ("evidence/ten-wishes/README.md", "2 or 3 of 10 wishes in\nevery line", "4 of 10 wishes in\nevery line"),
                               ("evidence/first-test-2/RESULT.md", "# First test 2: 6 of 10 wishes survived the update", "# First test 2: 8 of 10 wishes survived the update"),
                               ("README.md", "**From a sentence to an app of your own,** with a real AI", "**From a sentence to an app of your own,** with a stand-in for the AI"),
                               ("docs/DEMO.md", '"Wishtree. You ask, and an AI writes your own version of the app."', '"Wishtree. Apps that become yours."'),
                               # The last card: the page's address, the version of virtax, and that agents wrote it.
                               ("README.md", "](https://wishtree.bogdantruta.com/) (stored pictures)", "](https://example.org/) (stored pictures)"),
                               ("README.md", "with virtax 0.1.19 in a VM", "with virtax 0.1.20 in a VM"),
                               ("README.md", "## Written by AI agents\n", "## Who wrote it\n"),
                               ("evidence/golden-1/results/golden-1-2026-12-24-185024.txt", "ok  the AI was asked for the code, and an answer has a cost", "FAILED  the AI was asked for the code, and an answer has a cost")):
            with self.subTest(name):
                self.setUp()
                self.change(name, old, new)
                self.refused_before_the_browser(f"draw-words: {name} does not say ")

    def test_the_fourth_result_is_counted_in_the_stored_run_of_its_day_and_not_in_the_readme(self):
        # A later run changes the README's sentence. The picture names the day of its run, so it is drawn as before.
        self.change("evidence/faults/README.md", "stops 11 of 20 harmless changes by mistake, and asks a person about 8 more", "stops 9 of 20 harmless changes by mistake, and asks a person about 10 more")
        done = self.draw(self.tree / "out")
        self.assertEqual(done.returncode, 0, done.stderr)

    def test_a_stored_run_that_counts_otherwise_or_is_of_another_day_or_is_gone_is_refused(self):
        def one_more_asked(result):
            with_journeys = (line["comparison_with_the_owners_journeys"]["overall"] for line in result["lines"] if line["id"].startswith("H"))
            next(overall for overall in with_journeys if overall["says"] in ("failed", "unsure"))["says"] = "asks"
        def one_fewer_stopped(result):
            with_journeys = (line["comparison_with_the_owners_journeys"]["overall"] for line in result["lines"] if line["id"].startswith("H"))
            next(overall for overall in with_journeys if overall["says"] == "failed")["says"] = "same"
        for name, change, says in (("one more asked", one_more_asked, "harmless changes stopped by mistake, 9 more asked of a person"),
                                   ("one fewer stopped", one_fewer_stopped, "<b>In a test on 24 December: 10 of 20 harmless changes stopped by mistake, 8 more asked"),
                                   ("one harmless change fewer", lambda result: result["lines"].remove(next(
                                       line for line in result["lines"]
                                       if line["id"].startswith("H") and line["comparison_with_the_owners_journeys"]["overall"]["says"] == "same")),
                                    "<b>In a test on 24 December: 11 of 19 harmless changes stopped by mistake, 8 more asked"),
                                   ("another day", lambda result: result.update(date="2026-12-23T16:22:00Z"), "<b>In a test on 23 December: 11 of 20"),
                                   ("gone", None, f"draw-words: {FAULTS} can't be read")):
            with self.subTest(name):
                self.setUp()
                file = self.tree / FAULTS
                if change:
                    result = json.loads(file.read_text(encoding="utf-8"))
                    change(result)
                    file.write_text(json.dumps(result), encoding="utf-8")
                else:
                    file.unlink()
                self.refused_before_the_browser(says)

    def test_a_last_card_with_one_more_line_is_refused(self):
        self.change("evidence/film/words.html", '<p class="by">Written by AI agents.</p>', '<p class="by">Written by AI agents.</p><p>Read by a person.</p>')
        self.refused_before_the_browser('draw-words: the page does not say once: <section class="end">')

    def test_checks_that_did_not_pass_in_the_stored_run_are_refused(self):
        self.change(RUN, 'try 2, {"own_check":"passed","owner_checks":"passed","comparison":"failed"}', 'try 2, {"own_check":"passed","owner_checks":"failed"}')
        self.refused_before_the_browser(f"draw-words: {RUN} does not say ")

    def test_a_sentence_that_the_run_did_not_store_for_that_try_is_refused(self):
        for name, old, new in (("evidence/film/words.html", "it saves something else (save 2)</code>", "it saves something else</code>"),
                               (RUN, '"comparison":"failed"}, old one not tested, last failure {"other_test":{"why":"journey day-of-teacher-2, step 12, on /messages: it saves something else (save 2)"}}',
                                '"comparison":"failed"}, old one not tested, last failure {"other_test":{"why":"journey day-of-teacher-2, step 13, on /messages: it saves something else (save 2)"}}')):
            with self.subTest(name):
                self.setUp()
                self.change(name, old, new)
                self.refused_before_the_browser(" does not say ")

    def test_a_line_that_is_not_the_planted_one_letter_by_letter_is_refused(self):
        for name, old, new in (("evidence/film/words.html", "'/messages', $errors);</code>", "'/messages', $error);</code>"),
                               ("evidence/film/words.html", 'id="file">pages/messages.php<', 'id="file">pages/message.php<'),
                               (PLANT, "$api->sendMessage($body)], '/messages', $errors);\"),", "$api->sendMessage($body)], '/messages', $errors, true);\"),")):
            with self.subTest(old):
                self.setUp()
                self.change(name, old, new)
                self.refused_before_the_browser(f"draw-words: the page's line is not the planted one of {PLANT}, in pages/messages.php: save_or_error(")

    def test_a_mark_on_another_call_than_the_second_is_refused(self):
        second = "[$api-&gt;sendMessage($body), <mark>$api-&gt;sendMessage($body)</mark>]"
        for new in ("[<mark>$api-&gt;sendMessage($body)</mark>, $api-&gt;sendMessage($body)]", "[$api-&gt;sendMessage($body), $api-&gt;sendMessage($body)]",
                    "[<mark>$api-&gt;sendMessage($body)</mark>, <mark>$api-&gt;sendMessage($body)</mark>]", "[$api-&gt;sendMessage($body), $api-&gt;<mark>sendMessage</mark>($body)]"):
            with self.subTest(new):
                self.setUp()
                self.change("evidence/film/words.html", second, new)
                self.refused_before_the_browser("draw-words: the page does not mark the second $api->sendMessage($body) of the line, and only that")

    def test_a_page_without_the_word_that_chooses_the_picture_is_refused(self):
        self.change("evidence/film/words.html", '<body class="SHOT">', '<body class="title">')
        self.refused_before_the_browser("draw-words: the page has not its one SHOT")

    def test_a_folder_that_is_there_is_refused_and_nothing_in_it_is_replaced(self):
        out = self.tree / "out"
        out.mkdir()
        (out / "title.png").write_text("an older picture")
        done = self.draw(out)
        self.assertEqual(done.returncode, 2, done.stderr)
        self.assertIn("is there already: nothing is replaced", done.stderr)
        self.assertEqual((out / "title.png").read_text(), "an older picture")
        self.assertFalse(self.calls.exists())

    def test_a_picture_of_another_size_is_refused(self):
        self.env["STORED"] = str(self.film / "words.html")
        done = self.draw(self.tree / "out")
        self.assertEqual(done.returncode, 1, done.stderr)
        self.assertIn("draw-words: title.png is None and not (1920, 1080)", done.stderr)

    def test_a_browser_that_fails_ends_the_command_at_that_picture(self):
        self.env["BROWSER_ENDS"] = "3"
        done = self.draw(self.tree / "out")
        self.assertEqual(done.returncode, 1, done.stderr)
        self.assertIn("draw-words: the browser failed at title", done.stderr)
        self.assertEqual((done.stdout, len(self.calls.read_text().splitlines())), ("", 1))

    def test_where_a_result_ran_is_compared_with_its_file_too(self):
        for name, old in (("spikes/live/README.md", "Containers ran with podman in the same VM"), ("evidence/faults/README.md", "both releases of the class app in containers"),
                          ("evidence/ten-wishes/README.md", "ran in one container"), ("evidence/first-test-2/RESULT.md", "It ran in Docker with stand-ins, not on virtax")):
            with self.subTest(name):
                self.setUp()
                self.change(name, old, "It ran somewhere")
                self.refused_before_the_browser(f"draw-words: {name} does not say ")

    def test_without_a_browser_nothing_is_made(self):
        self.env["CHROME"] = str(self.tree / "no-such-browser")
        self.refused_before_the_browser("draw-words: there is no Chromium, set CHROME")


if __name__ == "__main__":
    unittest.main()
