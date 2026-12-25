"""A script that the README tells people to start says what is missing before it builds for minutes: `python3 scripts-test/test_looks_first.py`.

Each script runs alone in a folder of its own, on a computer where one thing is wrong. All that it needs is a fake, and the
fake `cargo` writes down that it was called. So this says nothing about a real Docker or a real browser.
"""
import os
import pathlib
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
# Each script: the code with which it says that something is missing, and the programs that it needs.
SCRIPTS = {
    "demo/start": (1, ("cargo", "cc", "docker")),
    "evidence/attacks/run.sh": (1, ("cargo", "cc", "docker", "git", "jq", "node", "python3")),
    "evidence/faults/run.sh": (2, ("cargo", "cc", "docker", "git", "jq", "uv")),
}
# These say everything that is missing at once.
AT_ONCE = ("evidence/attacks/run.sh", "evidence/faults/run.sh")
DEMO_SAYS = {
    "cargo": "There is no Rust here.",
    "cc": "There is no C compiler here (`cc`), and the build needs one.",
    "docker": "There is no Docker here.",
}
# What each fake does. The others end with 0 and say nothing.
FAKES = {
    "cargo": 'touch "$BUILT"; exit 1',
    # Only the limit is another one: whoever waits for a silent program with `timeout` waits for a moment here.
    "timeout": 'shift; exec "$REAL_TIMEOUT" 0.2 "$@"',
    "uname": "echo Linux",
}


class LooksFirst(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        """Every program of this computer but those that a test puts in itself."""
        folder = tempfile.TemporaryDirectory(prefix="looks-first-")
        cls.addClassCleanup(folder.cleanup)
        cls.others = pathlib.Path(folder.name)
        ours = {"timeout", "uname"}.union(*(needed for _, needed in SCRIPTS.values()))
        for place in map(pathlib.Path, os.environ["PATH"].split(os.pathsep)):
            for program in place.iterdir() if place.is_dir() else ():
                link = cls.others / program.name
                if program.name not in ours and not link.is_symlink():
                    link.symlink_to(program)

    def start(self, script, without=(), browsers=True, **does):
        """The script on a computer without these programs, and with other fakes for those in `does`. How it ended, if it has built anything,
        and what it has left behind."""
        with tempfile.TemporaryDirectory(prefix="looks-first-") as name:
            folder = pathlib.Path(name)
            copy, fakes = folder / "repo" / script, folder / "fakes"
            copy.parent.mkdir(parents=True)
            shutil.copy(ROOT / script, copy)
            if browsers:
                (folder / "repo/evidence/browser/node_modules").mkdir(parents=True)
            fakes.mkdir()
            _, needed = SCRIPTS[script]
            for program in {*needed, "timeout", "uname"} - set(without):
                (fakes / program).write_text(f"#!/bin/sh\n{does.get(program, FAKES.get(program, ''))}\n", encoding="utf-8")
                (fakes / program).chmod(0o755)
            env = os.environ | {"PATH": f"{fakes}:{self.others}", "TMPDIR": name, "BUILT": str(folder / "built"),
                                "REAL_TIMEOUT": shutil.which("timeout")}
            done = subprocess.run([copy], env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=30)
            left = {path.name for path in folder.iterdir()} - {"repo", "fakes", "built"}
            return done, (folder / "built").exists(), left

    def is_said(self, script, sentence, **computer):
        """It ends with its code for this, has built and left nothing, and one line begins with the sentence."""
        done, built, left = self.start(script, **computer)
        self.assertEqual((done.returncode, built, left), (SCRIPTS[script][0], False, set()), done.stderr)
        self.assertTrue(any(line.startswith(sentence) for line in done.stderr.splitlines()), done.stderr)
        return done.stderr

    def test_with_everything_there_it_builds(self):
        """Else the tests below would prove nothing."""
        for script in SCRIPTS:
            with self.subTest(script):
                done, built, _ = self.start(script)
                self.assertTrue(built, done.stderr)

    def test_a_program_that_is_missing_is_named(self):
        for script, (_, needed) in SCRIPTS.items():
            for program in needed:
                with self.subTest(script=script, missing=program):
                    said = f"Missing here: {program}" if script in AT_ONCE else DEMO_SAYS[program]
                    self.assertIn(said, self.is_said(script, said, without=[program]).splitlines())

    def test_all_that_is_missing_is_named_at_once(self):
        for script in AT_ONCE:
            with self.subTest(script):
                said = self.is_said(script, "Missing here: ", without=["jq", "cc"])
                self.assertIn("Missing here: jq cc", said.splitlines())

    def test_a_docker_that_does_not_answer_is_said_with_its_reason(self):
        why = "permission denied while trying to connect to the docker API at unix:///var/run/docker.sock"
        for script in SCRIPTS:
            with self.subTest(script):
                self.assertIn(why, self.is_said(script, "Docker does not answer", docker=f"echo '{why}' >&2; exit 1"))

    def test_nobody_waits_for_ever_for_a_docker_that_takes_the_question_and_says_nothing(self):
        for script in AT_ONCE:
            with self.subTest(script):
                self.is_said(script, "Docker does not answer", docker="exec sleep 100")

    def test_another_system_than_linux_is_said(self):
        for script in SCRIPTS:
            with self.subTest(script):
                self.assertIn("runs on Linux only", self.is_said(script, "", uname="echo Darwin"))

    def test_the_faults_need_a_clone_because_their_result_names_its_commit(self):
        why = "fatal: not a git repository (or any of the parent directories): .git"
        said = self.is_said("evidence/faults/run.sh", "This needs a clone", git=f"echo '{why}' >&2; exit 128")
        self.assertIn(why, said)

    def test_the_attacks_say_how_to_get_the_browsers(self):
        self.is_said("evidence/attacks/run.sh", "first, in evidence/browser: npm ci", browsers=False)

    def test_the_attacks_start_the_browsers_once_before_they_build(self):
        """They are the last part. A browser that nobody has installed, or that misses a library of the system, would be found after minutes."""
        why = "chrome-headless-shell: error while loading shared libraries: libnspr4.so: cannot open shared object file"
        said = self.is_said("evidence/attacks/run.sh", "A browser does not start", node=f"echo '{why}' >&2; exit 1")
        for part in (why, "playwright-core install chromium firefox", "playwright-core install-deps chromium firefox"):
            self.assertIn(part, said)


if __name__ == "__main__":
    unittest.main()
