"""Tests of evidence/end-it/build and of the program in it: python3 evidence/end-it/test_build.py

They need Rust with the target wasm32-wasip1, and Node. They build the program twice, for this computer and for the
browser, and compare what both say. The page in a browser is tested by `npm run end-it` in evidence/browser."""
import json
import os
import re
import subprocess
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from html.parser import HTMLParser
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
KILLS = HERE.parent / "break-it/tests/kills-example.txt"
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
NATIVE = TARGET / "release/examples/end-it"
MOST_BYTES = 6_000_000


def run(*command, **more):
    return subprocess.run([str(word) for word in command], capture_output=True, text=True, cwd=ROOT, **more)


def git(*words):
    return run("git", *words).stdout.strip()


class Page(HTMLParser):
    """The elements as (tag, attributes), and the text that a reader sees with the marks around it."""

    EMPTY = ("br", "canvas", "hr", "img", "input", "link", "meta")

    def __init__(self, text):
        super().__init__()
        self.elements, self.open, self.texts = [], [], []
        self.feed(text)

    def handle_starttag(self, tag, attributes):
        self.elements.append((tag, dict(attributes)))
        if tag not in self.EMPTY or tag == "canvas":
            self.open.append((tag, dict(attributes)))

    def handle_endtag(self, tag):
        while self.open and self.open.pop()[0] != tag:
            pass

    def handle_data(self, data):
        self.texts.append(([one for one in self.open], data))

    def text(self, mark=None, tag=None):
        """All text, or only that inside of the elements with this mark or this name."""
        def inside(around):
            return any((mark is None or mark in marks) and (tag is None or name == tag) for name, marks in around)
        return " ".join("".join(data for around, data in self.texts if inside(around)).split())

    def tags(self, name):
        return [attributes for tag, attributes in self.elements if tag == name]


def rules(text):
    """`_headers` as Cloudflare reads it: [(address, [taken away], {name: value})]."""
    found = []
    for line in text.splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        if not line.startswith((" ", "\t")):
            found.append((line.strip(), [], {}))
        elif line.strip().startswith("! "):
            found[-1][1].append(line.strip()[2:].lower())
        else:
            name, value = line.strip().split(":", 1)
            found[-1][2][name.lower()] = value.strip()
    return found


class Built(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.temp.cleanup)
        cls.before = git("status", "--short", "--untracked-files=all")
        cls.site = Path(cls.temp.name) / "site"
        made = run(HERE / "build", "--out", cls.site)
        assert made.returncode == 0, made.stderr[-2000:]
        native = run("cargo", "build", "--release", "--locked", "-p", "yours-updates", "--example", "end-it")
        assert native.returncode == 0, native.stderr[-2000:]
        cls.folder = cls.site / "end-it"
        cls.page = Page((cls.folder / "index.html").read_text(encoding="utf-8"))
        [cls.wasm] = cls.folder.glob("*.wasm")

    def scripts(self):
        return {path.name: path.read_text(encoding="utf-8") for path in self.folder.glob("*.js")}

    # The program.

    def test_the_program_says_the_same_here_and_in_the_browser(self):
        places = len(run(NATIVE, "places").stdout.splitlines())
        self.assertGreater(places, 100)
        commands = [["places"], ["places", "off"], ["at", str(places + 1)]]
        commands += [["at", str(place), *rule] for place in range(1, places, places // 9) for rule in ([], ["off"])]
        commands += [["from", str(first), "4", *rule] for first in range(1, 5) for rule in ([], ["off"])]

        def both(words):
            return words, run(NATIVE, *words), run("node", HERE / "run.js", self.wasm, *words)
        with ThreadPoolExecutor(4) as pool:
            for words, here, there in pool.map(both, commands):
                with self.subTest(words=words):
                    self.assertEqual((here.returncode, there.returncode), (0, 0), there.stderr[-500:])
                    self.assertTrue(here.stdout)
                    self.assertTrue(here.stdout == there.stdout, "they say something else")

    def test_other_words_end_with_2_and_say_nothing(self):
        for command in ([NATIVE], ["node", HERE / "run.js", self.wasm]):
            for words in ([], ["at", "0"], ["from", "1"]):
                with self.subTest(command=str(command[0]), words=words):
                    said = run(*command, *words)
                    self.assertEqual((said.returncode, said.stdout), (2, ""))
                    self.assertIn("usage", said.stderr)

    # The files.

    def test_the_folder_has_the_page_and_its_rules_and_nothing_else(self):
        self.assertEqual(sorted(path.name for path in self.site.iterdir()), ["_headers", "end-it"])
        files = [path for path in self.folder.rglob("*")]
        self.assertTrue(all(path.is_file() for path in files))
        self.assertLessEqual({path.suffix for path in files}, {".html", ".js", ".css", ".wasm", ".woff2", ".svg"})
        self.assertLess(sum(path.stat().st_size for path in files), MOST_BYTES)

    def test_nothing_that_is_built_is_in_git(self):
        self.assertEqual(git("ls-files", "*.wasm"), "")
        self.assertEqual(git("status", "--short", "--untracked-files=all"), self.before)

    # The page.

    def test_it_has_no_script_and_no_style_of_its_own_inside(self):
        for script in self.page.tags("script"):
            self.assertIn("src", script)
        self.assertEqual(self.page.text(tag="script"), "")
        self.assertEqual(self.page.tags("style"), [])
        for tag, attributes in self.page.elements:
            self.assertNotIn("style", attributes, tag)
            self.assertFalse([name for name in attributes if name.startswith("on")], tag)

    def test_it_loads_only_files_of_its_own_folder(self):
        for tag, attributes in self.page.elements:
            for name in ("src", "href", "action", "data", "poster", "srcset"):
                value = attributes.get(name)
                if value is None or value.startswith("#") or (tag, value) in (("a", "/break-it"), ("a", "/"), ("a", "/#kill")):
                    continue
                with self.subTest(tag=tag, value=value):
                    self.assertNotIn(":", value)
                    self.assertNotIn("/", value.removeprefix("./"))
                    self.assertTrue((self.folder / value).is_file())
        for name, text in self.scripts().items() | {(p.name, p.read_text()) for p in self.folder.glob("*.css")}:
            with self.subTest(file=name):
                self.assertNotRegex(text, r"https?:|wss?:|@import|url\(\s*['\"]?//")
                self.assertNotRegex(text, r"\beval\(|new Function|sendBeacon|XMLHttpRequest|localStorage|document\.cookie")

    def test_the_first_words(self):
        self.assertEqual(self.page.text(tag="title").split(" · ")[0], "End our server at any moment")
        self.assertEqual(self.page.text(tag="h1"), "End our server at any moment")
        text = self.page.text()
        words = "the part of our server that carries out updates"
        self.assertEqual(text.count(words), 1)
        strip = next(i for i, (_, marks) in enumerate(self.page.elements) if "data-strip" in marks)
        self.assertLess(text.index(words) - text.index("End our server at any moment", 30), 200, "not in the first sentence")
        self.assertGreater(strip, 0)

    def test_it_says_what_is_real_and_what_is_not(self):
        real = self.page.text("data-real")
        for words in ("What is real here", "crates/updates", "virtax", "fakes", "nothing about virtax", "60"):
            with self.subTest(words=words):
                self.assertIn(words, real)

    def test_it_has_the_words_of_the_front_page(self):
        """The front page says the old and the new app, a snapshot, and copies. The engine's own names stay in page.js."""
        self.assertNotRegex(self.page.text(), r"(?i)\brelease\b|\bworlds?\b|\bbackups?\b|\bthe point\b|\brouter\b")

    def test_without_scripts_it_says_so(self):
        self.assertIn("script", self.page.text(tag="noscript"))

    def test_it_names_its_commit(self):
        said = self.page.text("data-commit")
        self.assertIn(git("rev-parse", "HEAD")[:12], said)
        self.assertEqual("changes that are not committed" in said, bool(git("status", "--short")))

    # The rules for its address.

    def test_only_this_address_gets_another_rule(self):
        found = rules((self.site / "_headers").read_text())
        self.assertEqual({address for address, _, _ in found}, {"/end-it/", "/end-it/*"})
        for address, taken, given in found:
            with self.subTest(address=address):
                self.assertEqual((taken, list(given)), (["content-security-policy"], ["content-security-policy"]))
                policy = {words[0]: words[1:] for words in (one.split() for one in given["content-security-policy"].split(";")) if words}
                self.assertEqual(policy["default-src"], ["'none'"])
                self.assertEqual(policy["script-src"], ["'self'", "'wasm-unsafe-eval'"])
                for name in ("base-uri", "form-action", "frame-ancestors"):
                    self.assertEqual(policy[name], ["'none'"], name)
                for name, values in policy.items():
                    allowed = {"'none'", "'self'"} | ({"'wasm-unsafe-eval'"} if name == "script-src" else set())
                    self.assertLessEqual(set(values), allowed, name)

    def test_its_name_at_the_top_leads_to_the_front_page(self):
        self.assertEqual([link["href"] for link in self.page.tags("a")], ["/", "/#kill"])
        self.assertEqual(self.page.text(tag="a"), "WishtreeBack to the story")

    # The run on virtax.

    def test_without_a_stored_run_it_says_so(self):
        self.assertIn("This page was made without a run with real kills on virtax", self.page.text("data-virtax"))
        self.assertNotIn({"href": "/break-it"}, self.page.tags("a"))

    def kills(self, text):
        """The page with this file as its stored run: its exit code, its line about virtax, and what it said."""
        folder = Path(tempfile.mkdtemp(dir=self.temp.name))
        (folder / "run.txt").write_text(text, encoding="utf-8")
        made = run(HERE / "build", "--out", folder / "site", "--kills", folder / "run.txt")
        index = folder / "site/end-it/index.html"
        page = Page(index.read_text(encoding="utf-8")) if index.exists() else None
        return made, page

    def test_a_stored_run_is_named_with_its_date_its_checks_and_its_note(self):
        text = KILLS.read_text(encoding="utf-8")
        made, page = self.kills(text)
        self.assertEqual(made.returncode, 0, made.stderr[-500:])
        said = page.text("data-virtax")
        [counts] = re.findall(r"^\s*(\d+ checks, \d+ failed)", text, re.M)
        for words in ("This part of our server", "virtax", "2026-12-24", counts, "a fixture for test_page.py", "does not show a pause that our switch has since then", "On 28 December 2026 our script killed the real server on virtax in that pause, just before the snapshot was asked for. We chose that moment, and the script had stopped the server first. No AI took part. Each answered save was there once"):
            with self.subTest(words=words):
                self.assertIn(words, said)
        self.assertIn("/break-it", [link.get("href") for link in page.tags("a")])
        self.assertNotIn("was made without a run", page.text())

    def test_a_stored_run_with_a_failed_check_is_shown_as_that(self):
        text = KILLS.read_text(encoding="utf-8")
        [count] = re.findall(r"(\d+) checks, 0 failed", text)
        text = text.replace(f"{count} checks, 0 failed", f"{count} checks, 1 failed").replace("    ok  ", "FAILED  ", 1)
        made, page = self.kills(text)
        self.assertEqual(made.returncode, 1, made.stderr[-500:])
        self.assertIn(f"{count} checks, 1 failed", page.text("data-virtax"))

    def test_text_of_a_file_is_shown_as_text(self):
        text = KILLS.read_text(encoding="utf-8").replace("note:     a fixture", "note:     <b onclick=x>a fixture</b>")
        _, page = self.kills(text)
        self.assertIn("<b onclick=x>a fixture</b>", page.text("data-virtax"))

    def test_a_file_that_the_other_page_refuses_is_refused_here(self):
        text = KILLS.read_text(encoding="utf-8")
        for name, broken in (("no end", text[:text.index("ended with:")]), ("no run", "hello\n"), ("wrong count", re.sub(r"\d+ checks, 0", "3 checks, 0", text))):
            with self.subTest(name=name):
                made, page = self.kills(broken)
                self.assertEqual((made.returncode, page), (2, None))
                self.assertIn("run.txt", made.stderr)

    # The command.

    def test_a_folder_with_something_in_it_stays_as_it_is(self):
        folder = Path(tempfile.mkdtemp(dir=self.temp.name))
        (folder / "_headers").write_text("/*\n  X-Robots-Tag: noindex\n")
        made = run(HERE / "build", "--out", folder)
        self.assertEqual(made.returncode, 2)
        self.assertIn(str(folder), made.stderr)
        self.assertEqual([path.name for path in folder.iterdir()], ["_headers"])
        self.assertIn("noindex", (folder / "_headers").read_text())

    def test_without_the_target_it_says_what_to_do_and_installs_nothing(self):
        """A rustc that knows no such target, and a rustup that writes down each call."""
        folder = Path(tempfile.mkdtemp(dir=self.temp.name))
        for name, text in {
            "rustc": "case \"$*\" in *wasm32-wasip1*) echo /nowhere/wasm32-wasip1/lib ;; *) echo rustc 0 ;; esac",
            "rustup": f"echo \"$*\" >> {folder}/calls",
            "cargo": f"echo cargo \"$*\" >> {folder}/calls; exit 1",
        }.items():
            (folder / name).write_text(f"#!/bin/sh\n{text}\n")
            (folder / name).chmod(0o755)
        made = run(HERE / "build", "--out", folder / "site", env=os.environ | {"PATH": f"{folder}:{os.environ['PATH']}"})
        self.assertEqual(made.returncode, 2)
        self.assertIn("rustup target add wasm32-wasip1", made.stderr)
        calls = (folder / "calls").read_text() if (folder / "calls").exists() else ""
        self.assertNotRegex(calls, r"\badd\b|\binstall\b|cargo")
        self.assertFalse((folder / "site").exists())

    def test_the_rust_version_is_the_one_of_the_repository(self):
        """Nobody chooses another one in the command: `+stable`, or a variable for rustup."""
        self.assertNotRegex((HERE / "build").read_text(), r"RUSTUP_TOOLCHAIN|['\"]\+|rustup['\", ]+run")
        self.assertNotIn("wasm32", (ROOT / "rust-toolchain.toml").read_text())


if __name__ == "__main__":
    unittest.main()
