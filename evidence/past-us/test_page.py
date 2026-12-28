"""Tests of the page "Try to get a mistake past us" (docs/specs/09-evidence.md) that need no Rust: python3 evidence/past-us/test_page.py

The page is made with a program that does nothing (--wasm). What the real one says is tested by test_build.py, and the page in a
browser by `npm run past-us` in evidence/browser."""
import importlib.util
import json
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
RESULTS = ROOT / "evidence/faults/results"
FAULTS, BEFORE = RESULTS / "2026-12-25-084023.json", RESULTS / "2026-12-24-163244.json"
NOTHING = b"\0asm\1\0\0\0"
FILES = {"index.html", "familjen.woff2", "favicon.svg", "look.css", "page.css", "page.js", "wasi.js", "worker.js", "past-us.wasm"}


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    made = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(made)
    return made


OTHER = module("end_it_tests", ROOT / "evidence/end-it/test_build.py")
Page, rules = OTHER.Page, OTHER.rules


def git(*words):
    return subprocess.run(["git", *words], capture_output=True, text=True, cwd=ROOT).stdout.strip()


class Test(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        temp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(temp.cleanup)
        cls.temp = Path(temp.name)
        (cls.temp / "nothing.wasm").write_bytes(NOTHING)

    def make(self, faults=FAULTS, before=BEFORE, out=None, more=()):
        """The command's result, and the folder."""
        out = out or Path(tempfile.mkdtemp(dir=self.temp)) / "site"
        words = [HERE / "build", "--out", out, "--wasm", self.temp / "nothing.wasm", *more]
        words += ["--faults", faults] if faults else []
        words += ["--before", before] if before else []
        return subprocess.run([str(word) for word in words], capture_output=True, text=True, cwd=ROOT), out

    def page(self, **files):
        made, out = self.make(**files)
        self.assertEqual(made.returncode, 0, made.stderr[-1000:])
        return Page((out / "past-us/index.html").read_text(encoding="utf-8")), out / "past-us"

    def changed(self, file, change):
        """A copy of a stored result with this change."""
        result = json.loads(file.read_text(encoding="utf-8"))
        change({line["id"]: line for line in result["lines"]})
        copy = Path(tempfile.mkdtemp(dir=self.temp)) / file.name
        copy.write_text(json.dumps(result), encoding="utf-8")
        return copy


class ThePage(Test):
    def test_the_first_words(self):
        page, _ = self.page()
        title = "Try to get a mistake past us"
        self.assertEqual((page.text(tag="title").split(" · ")[0], page.text(tag="h1")), (title, title))
        text = page.text(tag="main")
        words = "the comparison of an update"
        self.assertEqual(text.count(words), 1)
        self.assertLess(text.index(words) - text.index(title), 200, "not in the first sentence")
        self.assertEqual([link["href"] for link in page.tags("a")][:2], ["/", "/#yours"])

    def test_it_has_every_part(self):
        page, _ = self.page()
        marks = [(name, value) for _, attributes in page.elements for name, value in attributes.items() if name.startswith("data-")]
        for name, values in {
            "data-step": ["1", "2"], "data-world": ["old", "old_again", "old_with_wish", "new", "new_with_wish"],
            "data-try": ["recorded", "twice", "harmless"], "data-engine": ["loading"],
        }.items():
            with self.subTest(mark=name):
                self.assertEqual([value for one, value in marks if one == name], values)
        for name in ("data-compare", "data-source", "data-open-source", "data-answer", "data-counts", "data-real", "data-commit", "data-recorded", "data-rule"):
            with self.subTest(mark=name):
                self.assertEqual([one for one, _ in marks].count(name), 1)
        [answer] = [attributes for _, attributes in page.elements if "data-answer" in attributes]
        self.assertIn("hidden", answer, "an answer before anybody asked")
        self.assertIn("script", page.text(tag="noscript"))
        self.assertIn("does not count how often something is read, or in which order", page.text("data-rule"))

    def test_a_frame_runs_no_script_and_goes_nowhere(self):
        page, _ = self.page()
        frames = [attributes for _, attributes in page.elements if "data-world" in attributes]
        self.assertEqual(len(frames), 5)
        for frame in frames:
            with self.subTest(world=frame["data-world"]):
                self.assertLessEqual(set(frame["sandbox"].split()), {"allow-same-origin"})
                self.assertNotIn("src", frame)
                self.assertTrue(frame["title"].strip())

    def test_it_says_what_is_real_and_whose_idea_it_is(self):
        page, _ = self.page()
        real = page.text("data-real")
        for words in ("What is real here", "crates/updates", "containers", "invented", "nothing on this page is virtax", "Diffy", "2015"):
            with self.subTest(words=words):
                self.assertIn(words.lower(), real.lower())

    def test_its_rule_stands_in_the_page_too(self):
        """Another server may send no header, and "nothing is sent anywhere" has to stay true."""
        page, folder = self.page()
        [rule] = [one["content"] for one in page.tags("meta") if one.get("http-equiv") == "Content-Security-Policy"]
        header = re.search(r"^\s+Content-Security-Policy: (.*)$", (folder.parent / "_headers").read_text(encoding="utf-8"), re.M)[1]
        # A page can't say for itself who may put it into a frame.
        self.assertEqual(rule.split("; "), [one for one in header.split("; ") if not one.startswith("frame-ancestors")])
        names = [tag for tag, _ in page.elements]
        self.assertLess(names.index("meta"), min(names.index("link"), names.index("script")))
        self.assertIn("http-equiv", next(attributes for tag, attributes in page.elements if tag == "meta" and "charset" not in attributes), "something stands before the rule")

    def test_it_names_its_commit_and_the_recording(self):
        page, _ = self.page()
        self.assertIn(git("rev-parse", "HEAD")[:12], page.text("data-commit"))
        self.assertEqual("changes that are not committed" in page.text("data-commit"), bool(git("status", "--short")))
        recorded = json.loads((HERE / "recorded.json").read_text(encoding="utf-8"))
        for words in (recorded["date"][:10], recorded["commit"][:12]):
            self.assertIn(words, page.text("data-recorded"))

    def test_every_reason_has_a_sentence(self):
        types = (ROOT / "crates/updates/src/compare/types.rs").read_text(encoding="utf-8")
        script = (HERE / "page.js").read_text(encoding="utf-8")
        names = []
        for kind in ("Look", "Gap", "Fault"):
            [body] = re.findall(rf"^pub enum {kind} \{{\n(.*?)^\}}", types, re.M | re.S)
            found = re.findall(r"^    ([A-Z]\w+),$", body, re.M)
            self.assertGreater(len(found), 1, kind)
            names += found
        for name in names:
            with self.subTest(reason=name):
                self.assertRegex(script, rf'\b{name}: "[^"\n]{{15,}}"')

    def test_it_has_no_script_and_no_style_inside_and_loads_only_its_own_files(self):
        page, folder = self.page()
        self.assertEqual((page.text(tag="script"), page.tags("style")), ("", []))
        for tag, attributes in page.elements:
            self.assertFalse([name for name in attributes if name == "style" or name.startswith("on")], tag)
            for name in ("src", "href", "action", "data", "poster", "srcset", "srcdoc"):
                value = attributes.get(name)
                if value is None or (tag == "a" and value in ("/", "/#yours", "/break-it", "https://github.com/twitter-archive/diffy")):
                    continue
                with self.subTest(tag=tag, value=value):
                    self.assertNotRegex(value, "[:/]")
                    self.assertTrue((folder / value).is_file())
        for name in ("page.js", "page.css", "look.css"):
            text = (folder / name).read_text(encoding="utf-8")
            with self.subTest(file=name):
                self.assertNotRegex(text, r"https?:|wss?:|@import|url\(\s*['\"]?//")
                self.assertNotRegex(text, r"\beval\(|new Function|sendBeacon|XMLHttpRequest|localStorage|document\.cookie")


class TheNumbers(Test):
    """How good and how bad the comparison is stands on the page, counted from the stored runs."""

    def counts(self, **files):
        return self.page(**files)[0].text("data-counts").replace("\N{NO-BREAK SPACE}", " ")

    def test_they_are_those_of_the_stored_runs(self):
        said = self.counts()
        for words in ("19 of 20 mistakes that we planted were noticed by all our tests together", "Before it: 17 of 20", "17 of 20 were noticed by the comparison alone",
                      "7 of 20 harmless changes were stopped by the comparison, by mistake", "asks a person about 12 more", "our tests stop only 18 of 20 faulty versions, and ask a person about 2 more",
                      "A version that forgets a piece of a list is only asked about, too"):
            with self.subTest(words=words):
                self.assertRegex(said, rf"\b{re.escape(words)}\b")
        self.assertRegex(said, r"\b2 of (them|these)\b")
        for words in ("by mistake", "comparison alone"):
            self.assertIn(words, said)

    def test_they_claim_no_rate_and_name_the_run_and_what_was_missed(self):
        """We chose the forty changes, so they say what kind of thing goes wrong, and not how often."""
        said = self.counts()
        stored = json.loads(FAULTS.read_text(encoding="utf-8"))
        for words in ("40 tries", "what kind of thing goes wrong, and not how often", "a person is asked", stored["date"][:10], stored["commit"][:12],
                      "One run", "stand-in", "Of two tasks with the same deadline, one is below work that is due later"):
            with self.subTest(words=words):
                self.assertIn(words, said)
        self.assertNotRegex(said, r"(?i)how often (it|we|our)\b")
        # Two of those that the comparison noticed alone come from the later rule, too.
        self.assertEqual(len(re.findall(r"\b2 of them\b", said)), 2, said)

        def also_missed(lines):
            for kind in ("comparison", "comparison_with_the_owners_journeys"):
                lines["F21"][kind] = lines["W02"][kind]
        words = json.loads((HERE.parent / "faults/words.json").read_text(encoding="utf-8"))
        said = self.counts(faults=self.changed(FAULTS, also_missed))
        for name in ("F17", "F21"):
            self.assertIn(words[name], said)

    def test_the_top_says_that_the_pages_are_a_recording(self):
        page, _ = self.page()
        self.assertIn("are a recording", page.text(tag="header"))
        self.assertIn("stand-in for the database", page.text("data-real"))

    def test_another_run_gives_other_numbers(self):
        def one_less(lines):
            # F21 is noticed by the comparison and by no other test, and H10 is stopped by it. Now both are like the right version.
            for kind in ("comparison", "comparison_with_the_owners_journeys"):
                lines["F21"][kind], lines["H10"][kind] = lines["W02"][kind], lines["W01"][kind]
        said = self.counts(faults=self.changed(FAULTS, one_less))
        for words in ("18 of 20 mistakes", "16 of 20 were noticed by the comparison alone", "6 of 20 harmless changes", "asks a person about 13 more",
                      "only 17 of 20 faulty versions, and ask a person about 3 more"):
            with self.subTest(words=words):
                self.assertRegex(said, rf"\b{re.escape(words)}\b")
        self.assertNotIn("19 of 20", said)

    def test_no_number_of_them_is_in_the_template(self):
        self.assertNotRegex((HERE / "index.html").read_text(encoding="utf-8"), r"\d+(\s|&nbsp;)+of(\s|&nbsp;)+\d+")

    def test_without_them_there_is_no_page(self):
        broken = self.temp / "broken.json"
        broken.write_text("{}")
        for files, word in (({"faults": None}, "--faults"), ({"before": None}, "--before"), ({"faults": broken}, "broken.json"), ({"before": FAULTS}, FAULTS.name)):
            with self.subTest(files=files):
                made, out = self.make(**files)
                self.assertEqual((made.returncode, out.exists()), (2, False), made.stderr[-500:])
                self.assertIn(word, made.stderr)


class TheFolder(Test):
    def test_it_has_the_page_and_its_rules_and_nothing_else(self):
        _, folder = self.page()
        self.assertEqual(sorted(path.name for path in folder.parent.iterdir()), ["_headers", "past-us"])
        names = {path.name for path in folder.iterdir()}
        self.assertLessEqual(FILES, names)
        styles = names - FILES
        self.assertTrue(styles, "the recorded pages have no style file")
        self.assertEqual({Path(name).suffix for name in styles}, {".css"})
        self.assertEqual((folder / "past-us.wasm").read_bytes(), NOTHING)

    def test_what_both_pages_need_is_in_git_once(self):
        _, folder = self.page()
        for name in ("look.css", "wasi.js", "worker.js"):
            self.assertFalse((HERE / name).exists(), name)
            self.assertEqual((folder / name).read_bytes(), (ROOT / "evidence/end-it" / name).read_bytes())

    def test_only_this_address_gets_another_rule(self):
        _, folder = self.page()
        found = rules((folder.parent / "_headers").read_text())
        self.assertEqual({address for address, _, _ in found}, {"/past-us/", "/past-us/*"})
        for address, taken, given in found:
            with self.subTest(address=address):
                self.assertEqual((taken, list(given)), (["content-security-policy"], ["content-security-policy"]))
                policy = {words[0]: words[1:] for words in (one.split() for one in given["content-security-policy"].split(";")) if words}
                self.assertEqual((policy["default-src"], policy["script-src"]), (["'none'"], ["'self'", "'wasm-unsafe-eval'"]))
                for name in ("base-uri", "form-action", "frame-ancestors"):
                    self.assertEqual(policy[name], ["'none'"], name)
                for name, values in policy.items():
                    self.assertLessEqual(set(values), {"'none'", "'self'"} | ({"'wasm-unsafe-eval'"} if name == "script-src" else set()), name)

    def test_its_colours_and_its_font_are_those_of_the_front_page(self):
        _, folder = self.page()
        look = (folder / "look.css").read_text(encoding="utf-8")
        [names] = re.findall(r"^:root\{(.*)\}$", look, re.M)
        tokens = (ROOT / "site/src/tokens.json").read_text(encoding="utf-8")
        colours = re.findall(r"#[0-9a-f]{6}", names)
        self.assertEqual((len(colours), [one for one in colours if one not in tokens]), (9, []))
        self.assertEqual((folder / "familjen.woff2").read_bytes(), (ROOT / "site/src/fonts/familjen-grotesk-latin-wght-normal.woff2").read_bytes())

    def test_a_folder_with_something_in_it_stays_as_it_is(self):
        folder = Path(tempfile.mkdtemp(dir=self.temp))
        (folder / "_headers").write_text("/*\n  X-Robots-Tag: noindex\n")
        made, _ = self.make(out=folder)
        self.assertEqual(made.returncode, 2)
        self.assertIn(str(folder), made.stderr)
        self.assertEqual([path.name for path in folder.iterdir()], ["_headers"])
        self.assertIn("noindex", (folder / "_headers").read_text())


class TheRecording(Test):
    def test_it_says_where_it_comes_from(self):
        recorded = json.loads((HERE / "recorded.json").read_text(encoding="utf-8"))
        self.assertIn("evidence/faults/run.sh H10", recorded["command"])
        self.assertRegex(recorded["date"], r"^2026-12-\d\dT|^2027-01-\d\dT")
        self.assertRegex(recorded["commit"], r"^[0-9a-f]{40}$", "from changes that are not committed")
        self.assertEqual(git("cat-file", "-t", recorded["commit"]), "commit")
        self.assertEqual({line: len(said) for line, said in recorded["said"].items()}, {"W01": 2, "H10": 2})


if __name__ == "__main__":
    unittest.main()
