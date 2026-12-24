"""Tests `keep_output` of in-the-vm.sh without a VM: `python3 apps/control/tests/test_keep_output.py`.

A live script that is cut off has to clean up, and it speaks while it does. If nobody listens any more, it dies at its
first word and leaves its machines behind. Git, vx and the VM are fakes here, so this says nothing about virtax.
"""
import os
import pathlib
import signal
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
SCRIPT = f"""#!/usr/bin/env bash
set -euo pipefail
ROOT=$(cd "$(dirname "$0")" && pwd) INFRA=$ROOT RESULTS=results
say() {{ printf '%s\\n' "$*" >&2; }}
use_our_vm() {{ :; }}
. "{HERE}/in-the-vm.sh"
keep_output cut-off
clean() {{
    local code=$?
    trap - EXIT
    nothing_stops_the_cleanup
    say "cleaning up"
    [ ! -e "$ROOT/twice" ] || {{ kill -INT $$; kill -TERM $$; kill -HUP $$; }}
    echo "still cleaning up"
    touch "$ROOT/removed"
    say "everything removed"
    [ "$code" = 0 ] && say "all checks passed" || say "FAILED"
    exit "$code"
}}
trap clean EXIT
# The one who says it is the one we wait for. So the signal finds it there, and nobody waits for a later one.
bash -c 'echo ready; exec sleep 1000'
"""


class KeepOutput(unittest.TestCase):
    def cut_off(self, how, twice=False):
        """The whole group gets the signal, as with ctrl+c. Gives what was kept, after everybody has ended.
        Twice: the script gets one of each kind again while it cleans up."""
        with tempfile.TemporaryDirectory() as folder:
            root = pathlib.Path(folder)
            for name, text in {"script": SCRIPT, "git": "#!/bin/sh\n", "vx": "#!/bin/sh\n", "vm.sh": "#!/bin/sh\n"}.items():
                (root / name).write_text(text)
                (root / name).chmod(0o755)
            if twice:
                (root / "twice").touch()
            run = subprocess.Popen([root / "script"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                   start_new_session=True, env={**os.environ, "PATH": f"{root}:{os.environ['PATH']}"})
            try:
                for line in run.stdout:
                    if line == "ready\n":
                        break
                os.killpg(run.pid, how)
                run.communicate(timeout=30)
            finally:
                try:
                    os.killpg(run.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
            self.assertTrue((root / "removed").exists(), "it never cleaned up")
            [kept] = (root / "results").iterdir()
            return kept.read_text()

    def test_whoever_cuts_it_off_the_cleanup_goes_to_its_end_and_its_words_are_kept(self):
        for how in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            with self.subTest(how.name):
                kept = self.cut_off(how)
                # Bash may put a line of its own between them, such as "Terminated".
                for words in ("ready", "cleaning up", "still cleaning up", "everything removed"):
                    self.assertIn(words, kept.splitlines())

    def test_a_run_that_was_cut_off_never_says_that_it_passed(self):
        for how in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            with self.subTest(how.name):
                kept = self.cut_off(how)
                self.assertNotIn("all checks passed", kept)
                self.assertIn("FAILED", kept.splitlines())

    def test_a_second_ctrl_c_does_not_end_the_cleanup(self):
        kept = self.cut_off(signal.SIGINT, twice=True)
        self.assertIn("everything removed", kept.splitlines())


if __name__ == "__main__":
    unittest.main()
