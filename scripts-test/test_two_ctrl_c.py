"""A second ctrl+c must not end a script without its cleanup: `python3 scripts-test/test_two_ctrl_c.py`.

If the trap of a signal only calls `exit`, a signal that comes when the cleanup has begun, but does not ignore signals
yet, ends the script right there. Here a signal is sent from exactly that gap: just before the first `trap` in the
cleanup. One more comes in the middle of the cleanup, which must not notice it.
Each script's own cleanup and traps are cut out of its file. All that they call is a fake.
"""
import os
import pathlib
import re
import subprocess
import tempfile
import textwrap
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
CODES = {"HUP": 129, "INT": 130, "TERM": 143}
# What the cleanup must have called, for each script: the function's name, and the call.
SCRIPTS = {
    "apps/control/tests/stands-still.sh": ("clean", "docker ps -aq --filter name=^mine-"),
    "apps/control/tests/whole-update.sh": ("clean", "docker network rm mine"),
    "apps/control/tests/whole-wish.sh": ("clean", "docker network rm mine-wrong"),
    "crates/adapters/postgres/tests/run-postgres.sh": ("cleanup", "docker rm -fv one"),
    "crates/adapters/postgres/tests/run-postgres.sh, one part": ("remove_container", "docker rm -fv one"),
    "demo/record/break-it-take.sh": ("ends", "stage_down"),
    "demo/record/pointer.sh": ("ends", "stage_down"),
    "demo/record/rehearse.sh": ("ends", "stage_down"),
    "demo/record/switch-take.sh": ("ends", "stage_down"),
    "evidence/empty-container/run.sh": ("clean", "docker rm -f -v mine"),
    "evidence/faults/run.sh": ("clean", "remove mine"),
    "evidence/golden-1/rehearse-update.sh": ("clean", "stop_both"),
    "experiments/pixelfed/vm/shared.sh": ("at_the_end", "remove_labelled mine"),
}
# Each writes down that it was called. The first one sends the signal in the middle of the cleanup.
FAKES = """
folder=$1 signal=$2 work=$1/work
mkdir "$work"
RUN=mine LABEL=mine NAME=mine CASES='right wrong' VX_PG_CONTAINER=one program='' part='a test' containers=(one) pids=() tries=()
machines=(one) remove_label=mine RAW=a-file KEEP='' film='' moves='' said='' step='a step' STAGE_RUN=$1
called() {
    echo "$*" >>"$folder/calls"
    [ -e "$folder/middle" ] || { touch "$folder/middle"; kill "-$signal" $$; }
}
for name in clean_vm docker look_at_server look_into remove remove_images remove_labelled say stage_down stop_both take_hears tells; do
    eval "$name() { called $name \\"\\$@\\"; }"
done
"""
GAP = """
gap=''
trap() {
    if [ -z "$gap" ]; then gap=seen; echo "in the gap"; kill "-$signal" $$; fi
    builtin trap "$@"
}
"""
# The scripts for virtax have their traps from here. This `clean` is like those that don't ignore signals themselves.
IN_THE_VM = f"""
ROOT=$1 INFRA=$1 OUTPUT_IS_KEPT=yes
. "{ROOT}/apps/control/tests/in-the-vm.sh"
clean_vm() {{ called clean_vm; }}
keep_output a-test
"""
CLEAN = """
clean() {
    local code=$?
    trap - EXIT
    clean_vm
    exit "$code"
}
trap clean EXIT
"""


def cleanup_of(script, function):
    text = (ROOT / script.split(",")[0]).read_text(encoding="utf-8")
    found = re.search(rf"^( *){function}\(\) \{{.*?^\1\}}\n(?:\1(?:trap|#) [^\n]*\n)+", text, re.M | re.S)
    return textwrap.dedent(found[0])


def run(script, folder, signal):
    return subprocess.run(["bash", "-c", "set -euo pipefail\n" + script, "bash", folder, signal], capture_output=True, text=True,
                          timeout=30, stdin=subprocess.DEVNULL, start_new_session=True, cwd=folder, env=os.environ | {"TMPDIR": folder})


class TwoCtrlC(unittest.TestCase):
    def check(self, cleanup, call):
        for signal, code in CODES.items():
            for begun_by in ("true", "false", "exit 1", f"kill -{signal} $$"):
                with self.subTest(signal=signal, begun_by=begun_by), tempfile.TemporaryDirectory() as folder:
                    ended = run(FAKES + cleanup + GAP + begun_by + "\nexit\n", folder, signal)
                    calls = pathlib.Path(folder, "calls")
                    called = calls.read_text().splitlines() if calls.exists() else []
                    self.assertIn("in the gap", ended.stdout, ended.stderr)
                    self.assertIn(call, called, "it ended without its cleanup")
                    self.assertEqual(sorted(called), sorted(set(called)), "the signal in the middle was noticed")
                    self.assertEqual(ended.returncode, code, ended.stderr)

    def test_each_script_cleans_up(self):
        for script, (function, call) in SCRIPTS.items():
            with self.subTest(script):
                self.check(cleanup_of(script, function), call)

    def test_a_shell_that_a_take_has_just_started_ends_and_cleans_up_nothing(self):
        """For a moment after the fork such a shell still has the script's traps. A TERM must end it, or its moves go on."""
        for script in ("demo/record/break-it-take.sh", "demo/record/pointer.sh", "demo/record/switch-take.sh"):
            with self.subTest(script), tempfile.TemporaryDirectory() as folder:
                just_started = '(ends 143; echo "it went on") || echo "ended with $?"\ntrap - EXIT\n'
                ended = run(FAKES + cleanup_of(script, "ends") + just_started, folder, "TERM")
                self.assertEqual((ended.stdout, ended.stderr), ("ended with 143\n", ""))
                self.assertFalse(pathlib.Path(folder, "calls").exists(), "it cleaned up too")

    def test_the_scripts_for_virtax_clean_up(self):
        self.check(IN_THE_VM + CLEAN, "clean_vm")

    def test_a_script_for_virtax_that_has_no_cleanup_yet_ends_with_the_code_of_the_signal(self):
        for signal, code in CODES.items():
            with self.subTest(signal), tempfile.TemporaryDirectory() as folder:
                ended = run(IN_THE_VM + 'kill "-$2" $$\necho "it went on"\n', folder, signal)
                self.assertEqual((ended.returncode, ended.stdout, ended.stderr), (code, "", ""))

    def test_no_other_script_has_a_trap_that_only_calls_exit(self):
        """A new script has to let its traps call the cleanup, as the ones above do."""
        files = subprocess.run(["git", "-C", ROOT, "ls-files", "-z", "*.sh"], check=True, capture_output=True, text=True).stdout.split("\0")
        self.assertIn("apps/control/tests/in-the-vm.sh", files)
        found = [f"{file}: {line.strip()}" for file in files if file for line in (ROOT / file).read_text(encoding="utf-8").splitlines()
                 if re.match(r"""\s*trap (['"])exit (129|130|143)\1 """, line)]
        self.assertEqual(found, [])


if __name__ == "__main__":
    unittest.main()
