"""The clearing up of run.sh, and what it says about the new labels, with a docker that is not there. Needs no Docker."""
import json
import os
import pathlib
import re
import shutil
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

# What run.sh starts, for a plan with one line. `uv` stands for versions.py, and `docker run` for the test program.
PROGRAMS = {
    "uv": """#!/usr/bin/env bash
[ -n "$SAYS" ] || { echo "the texts don't fit" >&2; exit 1; }
echo '[{"id": "W01", "wish": 1, "old_with_wish": "old-01", "new": "new", "new_with_wish": "w01"}]' >"$4/plan.json"
[ -z "$WRITES" ] || { mkdir -p "$(dirname "$WRITES")"; echo new >"$WRITES"; }
echo "$SAYS"
""",
    "cargo": """#!/usr/bin/env bash
touch "$BUILT"
echo '{"reason": "compiler-artifact", "target": {"name": "faults"}, "executable": "/bin/sh"}'
""",
    # Only looked for, never called.
    "cc": "#!/bin/sh\n",
    "docker": """#!/usr/bin/env bash
for one in "$@"; do case $one in *:/said) echo '{"id": "W01"}' >"${one%:/said}/lines" ;; esac; done
""",
}


def whole_run(says, writes=""):
    """All of run.sh in a repository of its own. versions.py says this, or ends with an error if it is empty, and it writes this file. What
    run.sh did, its results, and if it has built anything."""
    with tempfile.TemporaryDirectory(prefix="faults-") as name:
        folder = pathlib.Path(name)
        repo, programs = folder / "repo", folder / "bin"
        here = repo / "evidence/faults"
        here.mkdir(parents=True)
        shutil.copy(pathlib.Path(__file__).with_name("run.sh"), here)
        shutil.copy(pathlib.Path(__file__).parents[2] / ".gitignore", repo)
        programs.mkdir()
        for program, text in PROGRAMS.items():
            (programs / program).write_text(text, encoding="utf-8")
            (programs / program).chmod(0o755)
        git = ["git", "-C", str(repo), "-c", "user.name=a test", "-c", "user.email=test@example.invalid"]
        for command in (["init", "-q"], ["add", "."], ["commit", "-qm", "all"]):
            subprocess.run(git + command, check=True, env=os.environ | {"GIT_CONFIG_GLOBAL": "/dev/null"})
        env = os.environ | {"PATH": f"{programs}:{os.environ['PATH']}", "TMPDIR": name, "SAYS": says, "WRITES": writes, "BUILT": str(folder / "built")}
        done = subprocess.run(["bash", here / "run.sh"], env=env, capture_output=True, text=True, timeout=60)
        results = [json.loads(file.read_text(encoding="utf-8")) for file in here.glob("results/*.json")]
        return done, results, (folder / "built").exists()


class NewLabels(unittest.TestCase):
    def test_the_run_says_whose_entry_it_has_and_so_does_its_result(self):
        said = "Deadline -> Due date and time. Signed by owner-1 at 2026-12-26T09:30:00Z"
        done, results, _ = whole_run(said)
        self.assertIn(said, done.stdout, done.stderr)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual([result["new_labels"] for result in results], [said])

    def test_if_the_release_and_the_run_do_not_fit_nothing_is_built_and_there_is_no_result(self):
        done, results, built = whole_run("")
        self.assertEqual((done.returncode, done.stderr, results, built), (1, "the texts don't fit\n", [], False))


class ItsCommit(unittest.TestCase):
    def test_a_result_says_that_files_were_changed_only_if_somebody_changed_one(self):
        """versions.py imports contracts/rules.py, and Python keeps a compiled one beside it."""
        for writes, changed in (("contracts/__pycache__/rules.cpython-312.pyc", False), ("contracts/rules.py", True)):
            with self.subTest(writes):
                done, results, _ = whole_run("a text", writes)
                self.assertEqual(["with changes that are not committed" in result["commit"] for result in results], [changed], done.stderr)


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
