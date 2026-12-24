"""Tests what copy-switch-live.sh stores, without a VM: `python3 apps/control/tests/test_copy_switch_live.py`.

The script, its helpers and infra/lib.sh are the real ones. vx, the VM, docker, cargo and our programs are fakes, and a
few invented checks take the place of copy_switch/*.sh. So this says nothing about virtax: only that a run is kept, whole
and in the form of docs/specs/09-evidence.md ("A `--kills` file").
"""
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CHECKS = '''part "WHAT: kill -9 in the middle"
expect "each save is there once" 0 "${LOST:-0}"
part "at the end"
expect "nothing is left" 0 0
'''
FAKES = {
    "bin/vx": '''case "$*" in
version) echo "vx 0.0.0, a fake" ;;
*" list "*) echo '{"things": []}' ;;
"secret store create "*) cat >/dev/null; echo '{"id": "a-store"}' ;;
esac''',
    "bin/docker": "cat >/dev/null",
    "bin/curl": 'echo "docker-content-digest: sha256:0000"',
    "bin/cargo": '''[ "$1" != metadata ] || printf '{"target_directory": "%s"}' "$FOLDER/target"''',
    "target/debug/first-database": "",
    "target/debug/control": "trap 'exit 0' TERM; echo ready; while :; do sleep 0.02; done",
    "target/x86_64-unknown-linux-gnu/release/doorman": "",
    "repo/releases/make": "",
    "repo/infra/vm.sh": '''case "$*" in
env) echo "export VIRTAX_API_KEY=a-key VIRTAX_REGISTRY=r:1 VIRTAX_REGISTRY_PUSH=p:1" ;;
"ssh uname -r") echo a-fake-kernel ;;
"ssh bash -s -- "*) cat >/dev/null; echo ready ;;
"ssh bash -s") cat >/dev/null; echo removed ;;
*"cat >/dev/null") cat >/dev/null ;;
esac''',
}


class Run:
    """One run in a copy of the repo that has only what the script needs."""

    def __init__(self, *arguments, **settings):
        with tempfile.TemporaryDirectory(prefix="copy-switch-") as name:
            folder = pathlib.Path(name)
            root, tests = folder / "repo", folder / "repo/apps/control/tests"
            for real in ("infra/lib.sh", "apps/control/profiles/live.json",
                         *(f"apps/control/tests/{one}" for one in ("copy-switch-live.sh", "in-the-vm.sh", "live-helpers.sh", "saves-helpers.sh"))):
                (root / real).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(ROOT / real, root / real)
            (tests / "copy_switch").mkdir()
            for what in ("copy", "switch"):
                (tests / f"copy_switch/{what}.sh").write_text(CHECKS.replace("WHAT", what))
            for fake, text in FAKES.items():
                (folder / fake).parent.mkdir(parents=True, exist_ok=True)
                (folder / fake).write_text(f"#!/usr/bin/env bash\n{text}\n")
                (folder / fake).chmod(0o755)
            (folder / "tmp").mkdir()

            def git(*command):
                who = ("-c", "user.name=a test", "-c", "user.email=test@example.invalid")
                return subprocess.run(["git", "-C", root, *who, *command], check=True, capture_output=True, text=True,
                                      env={**os.environ, "GIT_CONFIG_GLOBAL": "/dev/null"}).stdout.strip()
            for command in (("init", "-q"), ("add", "."), ("commit", "-qm", "all")):
                git(*command)
            self.commit = git("rev-parse", "HEAD")
            # With CI set, the script doesn't put its builds into a scope of systemd.
            env = {key: value for key, value in os.environ.items() if key not in ("KEEP", "RESULTS", "OUTPUT_IS_KEPT")}
            env |= {"PATH": f"{folder / 'bin'}:{os.environ['PATH']}", "FOLDER": name, "TMPDIR": str(folder / "tmp"), "CI": "yes", **settings}
            done = subprocess.run([tests / "copy-switch-live.sh", *arguments], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                  stderr=subprocess.STDOUT, text=True, env=env, timeout=60)
            self.code, self.said = done.returncode, done.stdout
            self.stored = {str(path.relative_to(root)): path.read_text() for path in root.glob("evidence/**/*") if path.is_file()}


class Stored(unittest.TestCase):
    def the_file(self, run):
        self.assertEqual(len(run.stored), 1, run.said)
        return next(iter(run.stored.items()))

    def test_both_kinds_of_run_are_stored_with_a_head_and_everything_they_said(self):
        for what in ("copy", "switch"):
            with self.subTest(what):
                run = Run(what)
                self.assertEqual(run.code, 0, run.said)
                name, text = self.the_file(run)
                self.assertRegex(name, rf"^evidence/copy-switch/results/live-{what}-\d{{4}}-\d\d-\d\d-\d{{6}}\.txt$")
                head, body = text.split("\n\n", 1)
                self.assertIn(f"command:  apps/control/tests/copy-switch-live.sh {what}\ncommit:   {run.commit}\ndate:     20", head)
                self.assertIn("\nvirtax:   vx 0.0.0, a fake\n", head)
                self.assertRegex(head, r"\nfolder:   the run's own, with the ledger, was in /\S+/tmp \(\S+\)\n")
                self.assertIn(f"== {what}: kill -9 in the middle (after ", body)
                self.assertTrue(body.endswith("all checks passed, everything removed\n\nended with: 0\n"), body)
                # What the terminal got, and after it only the name of the file.
                self.assertEqual(run.said, body.removesuffix("\nended with: 0\n") + name + "\n")

    def test_its_checks_are_counted_once_and_as_many_as_there_are(self):
        for lost, code in ((0, 0), (2, 1)):
            with self.subTest(lost=lost):
                run = Run("switch", LOST=str(lost))
                _, text = self.the_file(run)
                good, bad = (len(re.findall(rf"^{word}  \S", text, re.M)) for word in ("    ok", "FAILED"))
                self.assertEqual(re.findall(r"^(\d+) checks, (\d+) failed", text, re.M), [(str(good + bad), str(bad))])
                self.assertEqual((good, bad), (3 - code, code))
                self.assertEqual((run.code, text.splitlines()[-1]), (code, f"ended with: {code}"))
                self.assertEqual("FAILED  each save is there once: wanted '0', got '2'\n" in text, bool(lost))

    def test_a_wrong_word_stores_nothing(self):
        for arguments in ((), ("both",)):
            run = Run(*arguments)
            self.assertEqual((run.code, run.stored), (1, {}))
            self.assertIn("usage: ", run.said)


if __name__ == "__main__":
    unittest.main()
