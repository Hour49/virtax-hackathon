"""Tests strip-live.sh without virtax: `python3 demo/record/test_strip.py` (no VM, no Docker, no browser).

strip-live.sh, infra/lib.sh and apps/control/tests/live-helpers.sh are the real ones. `vx` and the VM's settings are
fakes that keep their state in files: which machines there are, what the database in each says, whether it answers.
The tests wait for a line of the strip or for its end, never for a time.

So this says nothing about virtax: only what the strip shows when a database or virtax does not answer, when a
test world is there, when a save comes between its two looks, and that it ends with the script that started it.
"""
import json
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import time
import unittest
from unittest import mock

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
REAL = ("infra/lib.sh", "apps/control/tests/live-helpers.sh", "demo/record/strip-live.sh")
PATIENCE = 60  # seconds for something that has to come. Only a failing test waits that long.

VX = r'''#!/usr/bin/env python3
import json, os, pathlib, sys

STATE = pathlib.Path(os.environ["FOLDER"]) / "state"
words = sys.argv[1:]
if (STATE / "down").exists():
    print("vx: no answer from the cluster", file=sys.stderr)
    sys.exit(1)
machines = json.loads((STATE / "machines.json").read_text())
label = {"labels": {"yours": "the-mark.a-ledger"}}
if words[:2] == ["machine", "list"]:
    print(json.dumps({"machines": [{"id": one["id"], "phase": "running", "wanted": "running", **label} for one in machines]}))
elif words[0] in ("point", "disk", "network") and words[1] == "list":
    print(json.dumps({words[0] + "s": [{"id": f"{words[0]}-{n}", **label} for n in range(int((STATE / "points").read_text()))]}))
elif words[:2] == ["machine", "get"]:
    one = next(one for one in machines if one["id"] == words[2])
    print(json.dumps({"id": one["id"], "shape": {"memory": one["memory"]}}))
elif words[:2] == ["machine", "exec"]:
    one = next(one for one in machines if one["id"] == words[2])
    if not one.get("answers", True):
        sys.exit(1)
    people = pathlib.Path(os.environ["FOLDER"]) / "work/saves"
    print(f"now {one['release']} {one['open']}")
    # Whatever anybody heard as saved until now is there once.
    for line in people.read_text().splitlines():
        if line.endswith(" saved"):
            print(f"save {line.split()[2]}|1")
    if (STATE / "late").exists():
        # A save that gets its answer right after the database was asked.
        with people.open("a") as file:
            file.write(f"1 2 save-pupil-9-{len(people.read_text().splitlines())} saved\n")
else:
    print(f"the fake vx does not know: {words}", file=sys.stderr)
    sys.exit(64)
'''
DATABASE, APP = 536870912, 268435456
LIVE = {"id": "m-live", "memory": DATABASE, "release": "release-1", "open": "t"}
THE_APP = {"id": "m-app", "memory": APP}
# Its id comes before the live one's in every list.
TEST_WORLD = {"id": "a-test-world", "memory": DATABASE, "release": "release-2", "open": "t"}
HEARD = "1 2 save-pupil-1-1 saved\n1 2 save-pupil-1-2 saved\n1 2 save-pupil-1-3 refused\n1 2 save-teacher-1-1 saved\n"


class Strip:
    """One strip-live.sh beside a fake VM. `machines` is what virtax has at its start."""

    def __init__(self, machines, parent_ends=False):
        self.folder = pathlib.Path(tempfile.mkdtemp(prefix="strip-"))
        root = self.folder / "repo"
        for real in REAL:
            (root / real).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / real, root / real)
        (root / "infra/vm.sh").write_text('#!/usr/bin/env bash\n[ "$*" = env ] && echo "export VIRTAX_API_KEY=a-key"\n')
        (root / "infra/vm.sh").chmod(0o755)
        for name in ("bin", "state", "work", "frame", "tmp"):
            (self.folder / name).mkdir()
        (self.folder / "bin/vx").write_text(VX)
        (self.folder / "bin/vx").chmod(0o755)
        self.work, self.frame, self.state = self.folder / "work", self.folder / "frame", self.folder / "state"
        (self.work / "saves").write_text(HEARD)
        (self.state / "points").write_text("2")
        self.machines(machines)
        env = os.environ | {"PATH": f"{self.folder / 'bin'}:{os.environ['PATH']}", "FOLDER": str(self.folder),
                            "TMPDIR": str(self.folder / "tmp"), "TESTS": str(root / "apps/control/tests")}
        command = [str(root / "demo/record/strip-live.sh"), str(self.work), "the-mark", str(self.frame)]
        if parent_ends:
            # A script starts it in the background, says its number, waits for its first line, and is gone.
            starter = 'bash "$@" >/dev/null 2>&1 & echo $!; until [ -e "${@: -1}/status.json" ]; do sleep 0.05; done'
            self.run = None
            self.pid = int(subprocess.run(["bash", "-c", starter, "starter", *command], env=env, capture_output=True, text=True, check=True).stdout)
        else:
            self.run = subprocess.Popen(["bash", *command], env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
            self.pid = self.run.pid

    def machines(self, machines):
        (self.state / "machines.tmp").write_text(json.dumps(machines))
        (self.state / "machines.tmp").rename(self.state / "machines.json")

    def status(self):
        try:
            return json.loads((self.frame / "status.json").read_text())
        except (OSError, ValueError):
            return None

    def line(self, pattern):
        """The first line of the strip that fits, written after this call began."""
        since, end, last = int(time.time() * 1000), time.monotonic() + PATIENCE, None
        while time.monotonic() < end:
            now = self.status()
            if now and now["at"] >= since:
                last = now["words"]
                if re.search(pattern, last):
                    return last
            if self.run and self.run.poll() is not None:
                raise AssertionError(f"the strip ended with {self.run.returncode}: {self.run.stdout.read()}")
            time.sleep(0.05)
        raise AssertionError(f"no line like /{pattern}/ in {PATIENCE} s. The last one: {last}")

    def lines(self, count):
        """That many lines of rounds that began after this call."""
        found, since = [], int(time.time() * 1000)
        while len(found) < count:
            found.append(self.line("."))
            since = self.status()["at"]
            while self.status()["at"] == since:
                time.sleep(0.05)
        return found

    def alive(self):
        if self.run:
            return self.run.poll() is None
        try:
            os.kill(self.pid, 0)
            # Somebody still has to take its end: until then its number is there, and it runs nothing.
            return pathlib.Path(f"/proc/{self.pid}/stat").read_text().rsplit(")", 1)[1].split()[0] != "Z"
        except (ProcessLookupError, FileNotFoundError):
            return False

    def ends(self):
        end = time.monotonic() + PATIENCE
        while self.alive():
            if time.monotonic() > end:
                raise AssertionError(f"the strip still runs after {PATIENCE} s")
            time.sleep(0.05)
        return self.run.returncode if self.run else None

    def close(self):
        if self.alive():
            try:
                os.kill(self.pid, 9)
            except ProcessLookupError:
                pass  # it ended after it was asked: see test_a_strip_may_end_just_before_the_test_kills_it
        if self.run:
            self.run.communicate()
        shutil.rmtree(self.folder, ignore_errors=True)


class StripLive(unittest.TestCase):
    def strip(self, *arguments, **named):
        strip = Strip(*arguments, **named)
        self.addCleanup(strip.close)
        return strip

    def a_strip_that_is_only_a_number(self):
        """No process has it: it is above the highest number that Linux gives."""
        strip = object.__new__(Strip)
        strip.run, strip.pid, strip.folder = None, 2**22 + 1, pathlib.Path(tempfile.mkdtemp(prefix="strip-"))
        self.addCleanup(shutil.rmtree, strip.folder, True)
        return strip

    def test_a_strip_may_end_just_before_the_test_kills_it(self):
        """A strip whose starter is gone is nobody's child here, so it can end and be gone at any moment, also between the
        question if it is alive and the kill. test_stage.py was red by chance in this way on 25 December 2026."""
        for error, is_let_through in ((ProcessLookupError, True), (PermissionError, False)):
            with self.subTest(error.__name__):
                strip = self.a_strip_that_is_only_a_number()
                with mock.patch.object(strip, "alive", return_value=True), mock.patch("os.kill", side_effect=error):
                    if is_let_through:
                        strip.close()
                        self.assertFalse(strip.folder.exists(), "it goes on to the end of its clean-up")
                    else:
                        self.assertRaises(error, strip.close)

    def test_a_strip_that_ends_while_it_is_asked_is_not_alive(self):
        """Its number was still there, and its file in /proc is gone a moment later."""
        strip = self.a_strip_that_is_only_a_number()
        with mock.patch("os.kill"):
            self.assertFalse(strip.alive())

    def test_it_says_what_the_database_and_virtax_say_and_when_it_asked(self):
        strip = self.strip([LIVE, THE_APP])
        before = int(time.time() * 1000)
        line = strip.line(r"^release-1 ")
        self.assertRegex(line, r"^release-1 \| saves: open \| answered 3, found once 3 \| machines 2, points 2 \| asked \d\d:\d\d:\d\d$")
        self.assertGreaterEqual(strip.status()["at"], before)
        strip.machines([LIVE | {"open": "f"}, THE_APP])
        self.assertIn("release-1 | saves: held |", strip.line("held"))

    def test_it_writes_nothing_into_the_work_folder_and_ends_when_that_folder_is_gone(self):
        strip = self.strip([LIVE, THE_APP])
        strip.line(r"^release-1 ")
        self.assertEqual(sorted(one.name for one in strip.work.iterdir()), ["saves"])
        shutil.rmtree(strip.work)
        self.assertEqual(strip.ends(), 0)
        self.assertEqual(list((strip.folder / "tmp").iterdir()), [], "its own folder is removed")

    def test_it_ends_when_the_stop_file_is_there(self):
        strip = self.strip([LIVE, THE_APP])
        strip.line(r"^release-1 ")
        (strip.work / "strip.stop").touch()
        self.assertEqual(strip.ends(), 0)

    def test_it_ends_when_the_script_that_started_it_is_gone(self):
        strip = self.strip([LIVE, THE_APP], parent_ends=True)
        strip.ends()
        self.assertTrue(strip.work.is_dir(), "the work folder is still there: that is not why it ended")

    def test_a_test_world_is_never_shown_as_the_live_database(self):
        strip = self.strip([LIVE | {"open": "f"}, THE_APP])
        strip.line(r"^release-1 \| saves: held")
        strip.machines([TEST_WORLD, LIVE | {"open": "f"}, THE_APP, THE_APP | {"id": "m-app-2"}])
        for line in strip.lines(3):
            self.assertRegex(line, r"^release-1 \| saves: held \| answered 3, found once 3 \| machines 4,")

    def test_with_two_databases_at_its_start_it_says_that_it_does_not_know_the_live_one(self):
        strip = self.strip([TEST_WORLD, LIVE, THE_APP])
        for line in strip.lines(2):
            self.assertRegex(line, r"^\? \| saves: live database not known, 2 found \| answered 3, found once \? \|")
        strip.machines([LIVE, THE_APP])
        strip.line(r"^release-1 \| saves: open")

    def test_another_database_is_taken_only_when_the_known_one_is_gone_and_one_is_left(self):
        strip = self.strip([LIVE, THE_APP])
        strip.line(r"^release-1 ")
        # It does not answer, and it is still there: the strip waits for it and takes no other.
        strip.machines([TEST_WORLD, LIVE | {"answers": False}, THE_APP])
        for line in strip.lines(3):
            self.assertRegex(line, r"^\? \| saves: no answer \|")
        strip.machines([TEST_WORLD, THE_APP])
        strip.line(r"^release-2 \| saves: open")

    def test_no_answer_is_a_question_mark_and_never_a_zero(self):
        strip = self.strip([LIVE, THE_APP])
        strip.line(r"^release-1 ")
        strip.machines([LIVE | {"answers": False}, THE_APP])
        self.assertRegex(strip.line(r"^\? "), r"^\? \| saves: no answer \| answered 3, found once \? \| machines 2, points 2 \|")
        (strip.state / "down").touch()
        self.assertRegex(strip.line(r"machines \?"), r"^\? \| saves: no answer \| answered 3, found once \? \| machines \?, points \? \|")
        (strip.work / "saves").unlink()
        self.assertRegex(strip.line(r"answered \?"), r"\| answered \?, found once \? \|")

    def test_a_save_that_comes_between_its_two_looks_is_not_shown_as_lost(self):
        strip = self.strip([LIVE, THE_APP])
        strip.line(r"^release-1 ")
        (strip.state / "late").touch()
        counts = [re.search(r"answered (\d+), found once (\d+)", line).groups() for line in strip.lines(4)]
        for answered, once in counts:
            self.assertEqual(answered, once, counts)
        self.assertGreater(int(counts[-1][0]), int(counts[0][0]), "the fake people did save meanwhile")


if __name__ == "__main__":
    unittest.main()
