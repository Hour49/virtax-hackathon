"""The clearing up of run.sh, with a docker that is not there. Needs no Docker."""
import os
import pathlib
import re
import subprocess
import tempfile
import unittest

RUN = pathlib.Path(__file__).with_name("run.sh").read_text(encoding="utf-8")

# Docker takes one "prune" of a kind at a time, from anybody on the computer.
DOCKER = """#!/usr/bin/env bash
echo "$*" >>"$CALLS"
case "$1 $2" in
*" prune") echo "Error response from daemon: a prune operation is already running" >&2; exit 1 ;;
"ps "* | "images "* | "network ls") echo one; echo two ;;
esac
"""


class ClearingUp(unittest.TestCase):
    def test_it_does_not_mind_that_somebody_else_clears_up_too(self):
        functions = re.findall(r"^(remove\w*\(\) \{.*?^\})", RUN, re.M | re.S)
        self.assertEqual(len(functions), 2)
        with tempfile.TemporaryDirectory() as folder:
            docker = pathlib.Path(folder, "docker")
            docker.write_text(DOCKER, encoding="utf-8")
            docker.chmod(0o755)
            calls = pathlib.Path(folder, "calls")
            script = "set -euo pipefail\n" + "\n".join(functions) + "\nremove faults=mine\nremove_images faults=mine\n"
            env = os.environ | {"PATH": f"{folder}:{os.environ['PATH']}", "CALLS": str(calls)}
            done = subprocess.run(["bash", "-c", script], env=env, capture_output=True, text=True, timeout=30)
            self.assertEqual((done.returncode, done.stderr), (0, ""))
            said = calls.read_text(encoding="utf-8").splitlines()
        self.assertIn("rm -f one two", said)
        self.assertIn("network rm one two", said)
        self.assertIn("rmi -f one two", said)
        for call in said:
            if not call.startswith(("rm ", "network rm ", "rmi ")):
                self.assertIn("label=faults=mine", call, "it would remove what others made")

    def test_a_docker_that_gives_no_list_does_not_say_that_no_container_is_left(self):
        clean = re.search(r"^clean\(\) \{.*?^\}", RUN, re.M | re.S)[0]
        for ps, code, word in (("exit 0", 0, ""), ("echo one", 1, "STILL THERE"), ("exit 1", 1, "NOBODY KNOWS")):
            with self.subTest(ps), tempfile.TemporaryDirectory() as folder:
                docker = pathlib.Path(folder, "docker")
                docker.write_text(f"#!/bin/sh\n{ps}\n", encoding="utf-8")
                docker.chmod(0o755)
                script = f"set -euo pipefail\nLABEL=faults=mine\nremove() {{ :; }}\nremove_images() {{ :; }}\n{clean}\ntrap clean EXIT\n"
                env = os.environ | {"PATH": f"{folder}:{os.environ['PATH']}"}
                done = subprocess.run(["bash", "-c", script], env=env, capture_output=True, text=True, timeout=30)
                self.assertEqual(done.returncode, code, done.stderr)
                self.assertIn(word, done.stderr)


if __name__ == "__main__":
    unittest.main()
