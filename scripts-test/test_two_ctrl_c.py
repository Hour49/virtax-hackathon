"""A second ctrl+c just after the first must not end a script without its cleanup: `python3 scripts-test/test_two_ctrl_c.py`.

If the trap of a signal only calls `exit`, a signal that comes when the cleanup has begun, but does not ignore signals
yet, ends the script right there. Here the signal is sent from exactly that gap: just before the first `trap` in the
cleanup. Each script's own cleanup and traps are cut out of its file. All that they call is a fake.
"""
import os
import pathlib
import re
import subprocess
import tempfile
import textwrap
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
# What the cleanup must have called, for each script: the function's name, and the call.
SCRIPTS = {
    "apps/control/tests/whole-update.sh": ("clean", "docker network rm mine"),
    "apps/control/tests/whole-wish.sh": ("clean", "docker network rm mine-wrong"),
    "crates/adapters/postgres/tests/run-postgres.sh": ("cleanup", "docker rm -fv one"),
    "crates/adapters/postgres/tests/run-postgres.sh, one part": ("remove_container", "docker rm -fv one"),
    "evidence/faults/run.sh": ("clean", "remove mine"),
    "demo/record/rehearse.sh": ("ends", "stage_down"),
}
FAKES = """
calls=$1/calls work=$1/work
mkdir "$work"
RUN=mine LABEL=mine CASES='right wrong' VX_PG_CONTAINER=one program='' part='a test' containers=(one) pids=()
for name in docker remove remove_images stage_down; do eval "$name() { echo \\"$name \\$*\\" >>\\"\\$calls\\"; }"; done
"""
GAP = """
gap=''
trap() {
    if [ -z "$gap" ]; then gap=seen; echo "in the gap"; kill -INT $$; fi
    builtin trap "$@"
}
"""
# The scripts for virtax have their traps from here, and their `clean` begins like this one.
IN_THE_VM = f"""
ROOT=$1 INFRA=$1 OUTPUT_IS_KEPT=yes
. "{ROOT}/apps/control/tests/in-the-vm.sh"
keep_output a-test
clean() {{
    local code=$?
    trap - EXIT
    nothing_stops_the_cleanup
    echo "clean_vm " >>"$calls"
    exit "$code"
}}
trap clean EXIT
"""


def cleanup_of(script, function):
    text = (ROOT / script.split(",")[0]).read_text(encoding="utf-8")
    found = re.search(rf"^( *){function}\(\) \{{.*?^\1\}}\n(?:\1(?:trap|#) [^\n]*\n)+", text, re.M | re.S)
    return textwrap.dedent(found[0])


class TwoCtrlC(unittest.TestCase):
    def check(self, cleanup, call):
        for begun_by in ("true", "false", "exit 1", "kill -INT $$"):
            with self.subTest(begun_by), tempfile.TemporaryDirectory() as folder:
                script = "set -euo pipefail\n" + FAKES + cleanup + GAP + begun_by + "\nexit\n"
                run = subprocess.run(["bash", "-c", script, "bash", folder], capture_output=True, text=True, timeout=30,
                                     stdin=subprocess.DEVNULL, start_new_session=True, cwd=folder, env=os.environ | {"TMPDIR": folder})
                calls = pathlib.Path(folder, "calls")
                called = [line.strip() for line in calls.read_text().splitlines()] if calls.exists() else []
                self.assertIn("in the gap", run.stdout, run.stderr)
                self.assertIn(call, called, "it ended without its cleanup")
                self.assertEqual(run.returncode, 130, run.stderr)

    def test_each_script_cleans_up(self):
        for script, (function, call) in SCRIPTS.items():
            with self.subTest(script):
                self.check(cleanup_of(script, function), call)

    def test_the_scripts_for_virtax_clean_up(self):
        self.check(IN_THE_VM, "clean_vm")

    def test_a_script_for_virtax_that_has_no_cleanup_yet_ends_with_the_code_of_the_signal(self):
        script = "set -euo pipefail\n" + IN_THE_VM.split("clean()")[0] + "kill -INT $$\necho 'it went on'\n"
        with tempfile.TemporaryDirectory() as folder:
            run = subprocess.run(["bash", "-c", script, "bash", folder], capture_output=True, text=True, timeout=30,
                                 stdin=subprocess.DEVNULL, start_new_session=True, cwd=folder, env=os.environ | {"TMPDIR": folder})
        self.assertEqual((run.returncode, run.stdout, run.stderr), (130, "", ""))


if __name__ == "__main__":
    unittest.main()
