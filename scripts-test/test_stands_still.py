"""stands-still.sh, cut off twice, still removes its containers and ends what it started: `python3 scripts-test/test_stands_still.py`.

The script itself runs, with a fake docker: its servers never start, so all nine tries wait. The first signal comes then. The
second one comes when the cleanup asks which containers are left, so before it removes them.
"""
import os
import signal
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CODES = {signal.SIGHUP: 129, signal.SIGINT: 130, signal.SIGTERM: 143}
DOCKER = """#!/bin/sh
echo "$*" >>"$SAID"
case $1 in
exec) exit 1 ;;
ps) until [ -e "$GO" ]; do sleep 0.05; done; echo one ;;
esac
"""


class CutOffTwice(unittest.TestCase):
    def until(self, what, is_so):
        end = time.monotonic() + 60  # only for one that hangs
        while not is_so():
            self.assertLess(time.monotonic(), end, what)
            time.sleep(0.02)

    def check(self, by, code):
        with tempfile.TemporaryDirectory() as folder:
            said, go, tmp = Path(folder, "said"), Path(folder, "go"), Path(folder, "tmp")
            said.touch()
            tmp.mkdir()
            Path(folder, "docker").write_text(DOCKER, encoding="utf-8")
            Path(folder, "docker").chmod(0o755)
            env = os.environ | {"PATH": f"{folder}:{os.environ['PATH']}", "SAID": str(said), "GO": str(go), "TMPDIR": str(tmp)}
            script = subprocess.Popen(["bash", "apps/control/tests/stands-still.sh"], cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
                                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
            calls = lambda begin: [line for line in said.read_text(encoding="utf-8").splitlines() if line.startswith(begin)]
            try:
                self.until("not every try began", lambda: len({line.split()[1] for line in calls("exec ")}) == 9)
                script.send_signal(by)
                self.until("the cleanup did not begin", lambda: calls("ps "))
                script.send_signal(by)
                go.touch()
                self.assertEqual(script.wait(60), code)
                self.assertEqual(calls("rm "), ["rm -fv one"])
                self.assertEqual(list(tmp.iterdir()), [], "its folder is left")
                left = subprocess.run(["pgrep", "-s", str(script.pid)], capture_output=True, text=True).stdout.split()
                self.assertEqual(left, [], "processes of it are left")
            finally:
                go.touch()
                subprocess.run(["pkill", "-KILL", "-s", str(script.pid)])
                script.wait()

    def test_its_containers_and_processes_are_gone(self):
        for by, code in CODES.items():
            with self.subTest(by.name):
                self.check(by, code)


if __name__ == "__main__":
    unittest.main()
