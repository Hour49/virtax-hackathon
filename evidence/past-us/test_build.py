"""Tests of evidence/past-us/build with the real program: python3 evidence/past-us/test_build.py

They need Rust with the target wasm32-wasip1, and Node. They build the program twice, for this computer and for the
browser, and compare what both say. test_page.py has the tests that need no Rust."""
import importlib.util
import json
import os
import subprocess
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
NATIVE = TARGET / "release/examples/past-us"
RUNNER = ROOT / "evidence/end-it/run.js"
MOST_BYTES = 6_000_000
spec = importlib.util.spec_from_file_location("page_tests", HERE / "test_page.py")
page_tests = importlib.util.module_from_spec(spec)
spec.loader.exec_module(page_tests)
STORED = ["--faults", page_tests.FAULTS, "--before", page_tests.BEFORE]


def run(*command, **more):
    return subprocess.run([str(word) for word in command], capture_output=True, text=True, cwd=ROOT, **more)


class Built(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        temp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(temp.cleanup)
        cls.temp = Path(temp.name)
        cls.before = page_tests.git("status", "--short", "--untracked-files=all")
        made = run(HERE / "build", "--out", cls.temp / "site", *STORED)
        assert made.returncode == 0, made.stderr[-2000:]
        native = run("cargo", "build", "--release", "--locked", "-p", "yours-updates", "--example", "past-us")
        assert native.returncode == 0, native.stderr[-2000:]
        cls.folder = cls.temp / "site/past-us"
        cls.wasm = cls.folder / "past-us.wasm"
        cls.shown = json.loads(run(NATIVE, "shown").stdout)

    def commands(self):
        """The three buttons, and changes of each kind."""
        [first, second] = self.shown["steps"]
        every = [{"recorded": one["number"]} for one in first["operations"]]
        [save] = [one["number"] for one in first["operations"] if one["kind"] == "write"]
        other = [one | {"set": {"text": "Is it ice, Ana Mără? \"No\""}} if one["recorded"] == save else one for one in every]
        word = second["html"]["new_with_wish"].replace("</main>", "<p>ăé\N{CHRISTMAS TREE}</p></main>")
        changes = [
            [], [{"step": 1, "operations": [*every, {"recorded": save}]}], [{"step": 1, "operations": other}], [{"step": 1, "operations": []}],
            [{"step": 2, "html": word}], [{"step": 1, "html": "x" * 119_000}], [{"step": 1, "html": ""}, {"step": 2, "operations": []}],
        ]
        return [["shown"], ["compare"], ["compare", "harmless"], *(["compare", json.dumps(one, ensure_ascii=False)] for one in changes)]

    def test_the_program_says_the_same_here_and_in_the_browser(self):
        def both(words):
            return words, run(NATIVE, *words), run("node", RUNNER, self.wasm, *words)
        with ThreadPoolExecutor(4) as pool:
            for words, here, there in pool.map(both, self.commands()):
                with self.subTest(words=str(words)[:80]):
                    self.assertEqual((here.returncode, there.returncode), (0, 0), there.stderr[-500:])
                    self.assertEqual(len(here.stdout.splitlines()), 1)
                    self.assertTrue(here.stdout == there.stdout, "they say something else")

    def test_other_words_end_with_2_and_say_nothing(self):
        for command in ([NATIVE], ["node", RUNNER, self.wasm]):
            too_long = json.dumps([{"step": 1, "html": "x" * 120_000}])
            for words in ([], ["compare", "nothing"], ["compare", '[{"step": 3, "html": ""}]'], ["compare", too_long]):
                with self.subTest(command=str(command[0]), words=str(words)[:60]):
                    said = run(*command, *words)
                    self.assertEqual((said.returncode, said.stdout), (2, ""))
                    self.assertIn("usage", said.stderr)

    def test_it_is_small_and_nothing_of_it_is_in_git(self):
        self.assertLess(sum(path.stat().st_size for path in self.folder.iterdir()), MOST_BYTES)
        self.assertEqual(page_tests.git("ls-files", "*.wasm"), "")
        self.assertEqual(page_tests.git("status", "--short", "--untracked-files=all"), self.before)

    def test_without_the_target_it_says_what_to_do_and_installs_nothing(self):
        """A rustc that knows no such target, and a rustup that writes down each call."""
        folder = Path(tempfile.mkdtemp(dir=self.temp))
        for name, text in {
            "rustc": "case \"$*\" in *wasm32-wasip1*) echo /nowhere/wasm32-wasip1/lib ;; *) echo rustc 0 ;; esac",
            "rustup": f"echo \"$*\" >> {folder}/calls",
            "cargo": f"echo cargo \"$*\" >> {folder}/calls; exit 1",
        }.items():
            (folder / name).write_text(f"#!/bin/sh\n{text}\n")
            (folder / name).chmod(0o755)
        made = run(HERE / "build", "--out", folder / "site", *STORED, env=os.environ | {"PATH": f"{folder}:{os.environ['PATH']}"})
        self.assertEqual(made.returncode, 2)
        self.assertIn("rustup target add wasm32-wasip1", made.stderr)
        self.assertFalse((folder / "calls").exists(), "it called rustup or cargo")
        self.assertFalse((folder / "site").exists())


if __name__ == "__main__":
    unittest.main()
