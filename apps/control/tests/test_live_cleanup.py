"""Does the cleanup of golden-2-live.sh leave an AI behind? `python3 apps/control/tests/test_live_cleanup.py`.

`control` gives `claude -p` a process group of its own and ends it itself. Whoever ends `control` with kill -9 leaves it
behind, and it goes on alone. This runs the script's own cleanup with a small program in the place of `control` that has
such a child. It says nothing about virtax.
"""
import os
import pathlib
import re
import signal
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
CLEAN = re.search(r"^clean\(\) \{\n.*?^\}\n", (HERE / "golden-2-live.sh").read_text(), re.M | re.S)[0]
# Ends its child after a SIGTERM, or at the end of its input, like `control` and the program in its place.
PROGRAM = """
import os, signal, subprocess, sys
nothing = subprocess.DEVNULL
child = subprocess.Popen(["sleep", "1000"], start_new_session=True, stdin=nothing, stdout=nothing, stderr=nothing)
def end(*_):
    child.kill()
    child.wait()
    os._exit(0)
signal.signal(signal.SIGTERM, end if sys.argv[1] == "control" else signal.SIG_DFL)
with open(sys.argv[2], "w") as file:
    file.write(str(child.pid))
print("ready", flush=True)
sys.stdin.read() if sys.argv[1] == "desk" else signal.pause()
end()
"""
SCRIPT = f"""set -euo pipefail
work=$1 RUN=run
control='' desk='' savers='' watcher='' waits=''
say() {{ :; }}
. "{HERE}/live-helpers.sh"
nothing_stops_the_cleanup() {{ :; }}; stop_probe() {{ :; }}; remove_ours() {{ :; }}; clean_vm() {{ :; }}
{CLEAN}
trap clean EXIT
mkfifo "$work/in" "$work/out"
if [ "$2" = desk ]; then
    python3 "$work/program" desk "$work/child" <"$work/in" >"$work/out" & desk=$!
    exec {{to_desk}}>"$work/in" {{from_desk}}<"$work/out"
    read -r _ <&"$from_desk"
else
    python3 "$work/program" control "$work/child" >"$work/out" & control=$!
    read -r _ <"$work/out"
fi
# They get every open file of the script, also the input of the program.
sleep 1000 & savers=$!
cp "$work/child" "$3"
exit 3
"""


def is_there(pid):
    try:
        return pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0] != "Z"
    except FileNotFoundError:
        return False


class Cleanup(unittest.TestCase):
    def test_the_ai_of_a_run_that_is_cut_off_ends_with_it(self):
        for who in ("control", "desk"):
            with self.subTest(who), tempfile.TemporaryDirectory() as folder:
                root = pathlib.Path(folder)
                (root / "work").mkdir()
                (root / "work/program").write_text(PROGRAM)
                run = subprocess.run(["bash", "-c", SCRIPT, "bash", root / "work", who, root / "child"], timeout=50,
                                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
                child = int((root / "child").read_text())
                try:
                    self.assertEqual(run.returncode, 3, run.stderr)
                    self.assertFalse(is_there(child), "it goes on alone")
                finally:
                    if is_there(child):
                        os.kill(child, signal.SIGKILL)


if __name__ == "__main__":
    unittest.main()
