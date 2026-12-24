"""Tests of `run` in small repositories that are made up: python3 scripts-test/test_run.py"""
import os
import signal
import subprocess
import tempfile
import unittest
from pathlib import Path

RUN = Path(__file__).with_name("run").read_text(encoding="utf-8")
PASSES = """import os, signal, subprocess, time, unittest
class One(unittest.TestCase):
    def test_it(self):
        {}
unittest.main()
"""
SIGNALS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)


def python(body="pass"):
    return PASSES.format(body)


class Command(unittest.TestCase):
    def runs(self, files, *arguments, known="", limit=300, ignored=(), **env):
        """(its exit code, what it said)"""
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            subprocess.run(["git", "init", "-q", folder], check=True)
            every = {"scripts-test/run": RUN.replace("MOST_SECONDS = 300", f"MOST_SECONDS = {limit}"), "scripts-test/tests.toml": known}
            for name, text in (every | files).items():
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text(text, encoding="utf-8")
            done = subprocess.run(["python3", root / "scripts-test/run", *arguments], capture_output=True, text=True, env=os.environ | env,
                                  preexec_fn=lambda: [signal.signal(one, signal.SIG_IGN) for one in ignored])
            return done.returncode, done.stdout + done.stderr

    def test_a_python_test_is_found_by_its_name_and_run(self):
        code, said = self.runs({"a/test_one.py": python(), "b/c/test-two.py": python()})
        self.assertEqual(code, 0, said)
        self.assertIn("2 files, 2 tests, 0 failed, 0 wrong", said)
        self.assertRegex(said, r"(?m)^ok +1 tests .* a/test_one\.py$")

    def test_one_that_fails_shows_why(self):
        code, said = self.runs({"test_one.py": python("self.fail('the reason')"), "test_two.py": python()})
        self.assertEqual(code, 1)
        self.assertRegex(said, r"(?m)^FAILED +1 tests .* test_one\.py: ended with 1$")
        self.assertIn("the reason", said)
        self.assertIn("2 files, 2 tests, 1 failed", said)

    def test_a_file_that_runs_no_test_is_not_green(self):
        code, said = self.runs({"test_one.py": "print('all is well')"})
        self.assertEqual(code, 1)
        self.assertIn("test_one.py: ran no test", said)

    def test_a_skipped_test_needs_a_reason_in_the_list(self):
        files = {"test_one.py": python("self.skipTest('not today')")}
        code, said = self.runs(files)
        self.assertEqual(code, 1)
        self.assertIn("test_one.py: skipped 1", said)
        known = '[may_skip]\n"test_one.py" = { tests = 1, why = "it needs the moon" }'
        code, said = self.runs(files, known=known)
        self.assertEqual(code, 0, said)
        self.assertIn("(1 skipped: it needs the moon)", said)
        # The reason is for one test, and not for the whole file.
        more = python("self.skipTest('not today')\n    def test_more(self):\n        self.skipTest('nor tomorrow')")
        code, said = self.runs({"test_one.py": more}, known=known)
        self.assertEqual(code, 1)
        self.assertIn("test_one.py: skipped 2", said)

    def test_a_script_that_says_that_some_failed_is_not_green(self):
        code, said = self.runs({"infra/test.sh": "echo '1 of 3 passed'"}, known='[run]\n"infra/test.sh" = "sh infra/test.sh"')
        self.assertEqual(code, 1)
        self.assertIn("infra/test.sh: only 1 of 3 passed", said)

    def test_docker_and_virtax_are_never_reached(self):
        for name in ("docker", "podman", "docker-compose", "vx", "claude"):
            with self.subTest(name):
                # The test itself does not look at the answer, and passes.
                code, said = self.runs({"test_one.py": python(f"subprocess.run(['{name}', 'network', 'create', 'x'])")})
                self.assertEqual(code, 1)
                self.assertIn(f"test_one.py: called {name} network create x", said)

    def test_only_a_test_with_a_reason_finds_the_real_program(self):
        with tempfile.TemporaryDirectory() as folder:
            real = Path(folder, "claude")
            real.write_text("#!/bin/sh\n")
            real.chmod(0o755)
            finds = python(f"import shutil; self.assertEqual(shutil.which('claude'), {str(real)!r})")
            path = f"{folder}:{os.environ['PATH']}"
            code, said = self.runs({"test_one.py": finds}, known='[may_call]\n"test_one.py" = { claude = "it calls no model" }', PATH=path)
            self.assertEqual(code, 0, said)
            code, said = self.runs({"test_one.py": finds}, PATH=path)
            self.assertEqual(code, 1, said)

    def test_no_key_gets_to_a_test(self):
        body = "self.assertEqual([one for one in os.environ if 'KEY' in one or 'TOKEN' in one], [])"
        code, said = self.runs({"test_one.py": python(body)}, SOME_API_KEY="k", A_TOKEN="t")
        self.assertEqual(code, 0, said)

    def test_one_that_hangs_is_ended_with_what_it_started(self):
        body = "subprocess.run(['sleep', '1000'])"
        code, said = self.runs({"test_one.py": python(body), "test_two.py": python()}, limit=2)
        self.assertEqual(code, 1)
        self.assertIn("test_one.py: was not done after 2 s", said)
        self.assertIn("2 files, 1 tests, 1 failed", said)

    def test_a_test_can_be_cut_off_also_if_run_can_not(self):
        """Under nohup and as `run &` in a script, signals are ignored, and whoever we start inherits that. A bash that
        begins so can't trap them. `run` itself still ignores them, or nohup would be for nothing."""
        body = "[self.assertNotEqual(signal.getsignal(one), signal.SIG_IGN) for one in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)]"
        body += "\n        [os.kill(os.getppid(), one) for one in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)]"
        code, said = self.runs({"test_one.py": python(body)}, ignored=SIGNALS)
        self.assertEqual(code, 0, said)
        self.assertIn("1 files, 1 tests, 0 failed", said)

    def test_a_test_that_nobody_runs_is_an_error(self):
        for name in ("infra/test.sh", "guests/app/test", "app/tests/live.sh", "wish/week.spec.mjs", "tests/browser.py"):
            with self.subTest(name):
                files = {"test_one.py": python(), name: "#!/bin/sh\n"}
                code, said = self.runs(files)
                self.assertEqual(code, 1)
                self.assertIn(f"WRONG  {name} is a test that nobody runs", said)
                code, said = self.runs(files, known=f'[not_here]\n"{name}" = "needs Docker: by hand"')
                self.assertEqual(code, 0, said)
                self.assertIn("1 more need", said)

    def test_a_package_with_a_test_that_nobody_runs_is_an_error(self):
        name = "web/package.json"
        files = {"test_one.py": python(), name: '{"scripts": {"test": "node run.js"}}'}
        code, said = self.runs(files)
        self.assertEqual(code, 1)
        self.assertIn(f"WRONG  {name} is a test that nobody runs", said)
        code, said = self.runs(files, "--list", known=f'[not_here]\n"{name}" = "needs browsers: by hand"')
        self.assertEqual(code, 0, said)
        self.assertIn(f"{name}\n    needs browsers: by hand", said)

    def test_what_is_no_test_is_left_alone(self):
        files = {"test_one.py": python(), "package.json": '{"scripts": {"build": "make"}}', "tests/package.json": "{}", "tests/README.md": "# Read me", "tests/page.json": "{}", "src/latest.py": "", "tests/one.rs": ""}
        code, said = self.runs(files)
        self.assertEqual(code, 0, said)

    def test_a_list_that_is_not_true_any_more_is_an_error(self):
        for part, entry in (("run", '"echo"'), ("not_here", '"echo"'), ("may_skip", '{ tests = 1, why = "x" }'), ("may_call", '{ claude = "x" }')):
            with self.subTest(part):
                code, said = self.runs({"test_one.py": python()}, known=f'[{part}]\n"infra/test.sh" = {entry}')
                self.assertEqual(code, 1)
                self.assertIn("tests.toml names infra/test.sh, and there is no such test", said)
        both = '[run]\n"test_one.py" = "echo"\n[not_here]\n"test_one.py" = "needs Docker"'
        code, said = self.runs({"test_one.py": python()}, known=both)
        self.assertEqual(code, 1)
        self.assertIn("test_one.py is in tests.toml twice", said)

    def test_the_list_says_how_a_file_is_run(self):
        files = {"infra/test.sh": "echo '3 of 3 passed'"}
        known = '[run]\n"infra/test.sh" = "sh infra/test.sh"'
        code, said = self.runs(files, known=known)
        self.assertEqual(code, 0, said)
        self.assertIn("1 files, 3 tests, 0 failed", said)
        code, said = self.runs(files, "--list", known=known)
        self.assertEqual(code, 0, said)
        self.assertIn("infra/test.sh\n    here: sh infra/test.sh", said)

    def test_only_the_files_that_are_named(self):
        files = {"test_one.py": python(), "test_two.py": python("self.fail()")}
        code, said = self.runs(files, "test_one.py")
        self.assertEqual(code, 0, said)
        self.assertIn("1 files, 1 tests", said)
        code, said = self.runs(files, "test_three.py")
        self.assertEqual(code, 1)
        self.assertIn("test_three.py is not run here", said)


if __name__ == "__main__":
    unittest.main()
