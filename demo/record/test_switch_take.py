"""Tests switch-take.sh without a screen: `python3 demo/record/test_switch_take.py` (no Xvfb, no terminal, no ffmpeg).

switch-take.sh and switch-lines are the real ones, and so is the stored run. lib.sh is a stand-in that writes down what
it was asked, and runs the terminal's command with its output in a file. `sleep` returns at once.
"""
import hashlib
import os
import pathlib
import shutil
import signal
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
RUN = "evidence/copy-switch/results/live-switch-2026-12-24-231213.txt"
PATIENCE = 120  # seconds, on a busy computer too. Only a test that hangs waits that long, and scripts-test/run ends a file after 300.
LIB = r"""
# A shell that bash has just forked can lose a TERM: 2 of 861 did on 28 December 2026, and the next TERM ended them.
# Nobody can hold that moment, so with TERM_IS_LOST no TERM of the script arrives.
kill() { if [ -n "${TERM_IS_LOST:-}" ] && [ "$1" != -0 ]; then echo "a TERM is lost" >>"$LOG"; else builtin kill "$@"; fi; }
stage_up() { STAGE_RUN=$STAGE/run.x; mkdir -p "$STAGE_RUN/takes"; export STAGE_RUN; echo stage_up >>"$LOG"; }
# As the real one: it ends what the script let it remember, the strip's writer and the terminal.
stage_down() { echo stage_down >>"$LOG"; [ ! -s "${STAGE_RUN:-/none}/pids" ] || kill $(cat "$STAGE_RUN/pids") 2>/dev/null || true; }
stage_die() { echo "record: $*" >&2; exit 1; }
remember() { echo "$1" >>"$STAGE_RUN/pids"; }
back() { echo "back $1" >>"$LOG"; }
# As the real one, whole or not at all: its writer is ended in the middle of a line when the stage goes down.
status() { printf '%s' "$1" >"$LOG.strip.tmp" && mv "$LOG.strip.tmp" "$LOG.strip"; }
term() { local name=$1; echo "$STAGE_TERM_POINTS points, pointer $STAGE_POINTER" >"$LOG.looks"; shift 5; echo "term $name" >>"$LOG"; "$@" >"$LOG.terminal" 2>&1 & remember $!; }
STAGE_TAKE=''
take() {
    echo "take $1 $2" >>"$LOG"
    [ -z "${FILM_DIES:-}" ] || stage_die "the take $1 failed"
    until [ -e "$LOG.strip" ]; do sleep 0.05; done # the strip has its line before the film begins
    echo film >"$STAGE_RUN/takes/$1.part.mp4"
    until [ -e "$3" ]; do sleep 0.05; done
    # As in the real film, where the last line comes seconds before the end: without this the stage can end the terminal before it has printed.
    until grep -q " checks, 0 failed$" "$LOG.terminal" 2>/dev/null; do sleep 0.05; done
    echo "the sign" >>"$LOG"
    mv "$STAGE_RUN/takes/$1.part.mp4" "$STAGE_RUN/takes/$1.mp4"
    STAGE_TAKE=$STAGE_RUN/takes/$1.mp4
    echo "take:    $1.mp4" >"$STAGE_RUN/takes/$1.txt"
}
"""


class Take:
    """switch-take.sh in a small copy of the repository: demo/record with the stand-in lib.sh, and the stored run."""

    def __init__(self, run_text=None, **env):
        self.folder = pathlib.Path(tempfile.mkdtemp(prefix="switch-take-"))
        record = self.folder / "repo/demo/record"
        record.mkdir(parents=True)
        (self.folder / "bin").mkdir()
        (self.folder / "repo" / RUN).parent.mkdir(parents=True)
        (self.folder / "repo" / RUN).write_text((ROOT / RUN).read_text() if run_text is None else run_text)
        for name in ("switch-take.sh", "switch-lines"):
            shutil.copy(HERE / name, record)
        (record / "lib.sh").write_text(LIB)
        # It returns at once, and writes down what it was asked.
        (self.folder / "bin/sleep").write_text('#!/bin/sh\necho "$*" >>"$LOG.sleeps"\nexit 0\n')
        (self.folder / "bin/sleep").chmod(0o755)
        self.log = self.folder / "log"
        self.log.touch()
        environment = os.environ | {"PATH": f"{self.folder / 'bin'}:{os.environ['PATH']}", "STAGE": str(self.folder / "stage"), "LOG": str(self.log)} | env
        self.script = subprocess.Popen(["bash", record / "switch-take.sh"], env=environment, text=True, stdin=subprocess.DEVNULL,
                                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            self.said, _ = self.script.communicate(timeout=PATIENCE)
        except subprocess.TimeoutExpired:
            did = self.log.read_text()
            self.close()
            raise AssertionError(f"it did not end, or something that it started did not: {did}") from None
        self.code, self.done = self.script.returncode, self.log.read_text().splitlines()

    def read(self, *path):
        file = self.folder.joinpath(*path)
        return file.read_text().splitlines() if file.exists() else []

    def close(self):
        # The terminal's command may still wait for a film that never began.
        try:
            os.killpg(self.script.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        self.script.wait()
        shutil.rmtree(self.folder, ignore_errors=True)


class TheTake(unittest.TestCase):
    def take(self, *arguments, **env):
        take = Take(*arguments, **env)
        self.addCleanup(take.close)
        return take

    def test_a_terminal_prints_the_command_and_the_seven_lines_under_the_limits_of_the_run(self):
        take = self.take()
        self.assertEqual(take.code, 0, take.said)
        limits = [line.removeprefix("back ") for line in take.done if line.startswith("back ")]
        self.assertEqual(take.done, ["stage_up", f"back {limits[0]}", "term lines", "take switch-terminal 60", "the sign", "stage_down"])
        # The words above the terminal are the plan's line for this shot, whole and in its order.
        # The page behind the windows hides its clock at these last words (test_stage.py). Without them the picture has a
        # running clock beside lines that come at our pace, and a viewer reads from it a time that nobody measured.
        self.assertTrue(limits[0].endswith("&clock=no"), limits[0])
        heads, the_run, its_saves = limits[0].partition("&s1=")[0], limits[0].partition("&s1=")[2].partition("&n2=")[0], limits[0].partition("&s2=")[2].removesuffix("&clock=no")
        self.assertEqual(heads, "n1=The run")
        self.assertEqual((ROOT / "docs/DEMO.md").read_text(encoding="utf-8").count(f"{the_run} {its_saves}"), 1)
        self.assertNotRegex(limits[0], r"[+%]", "the page behind the windows would change these")
        self.assertEqual(limits[0].count("&"), 4)
        self.assertEqual(take.read("log.looks"), ["24 points, pointer 0"])
        lines = subprocess.run(["bash", HERE / "switch-lines", ROOT / RUN], capture_output=True, text=True, check=True).stdout.splitlines()
        self.assertEqual(len(lines), 7)
        self.assertEqual(take.read("log.terminal"), [f"$ demo/record/switch-lines {RUN}", *lines])
        self.assertIn("stored file", take.read("log.strip")[0])
        sums = [hashlib.sha256(file.read_bytes()).hexdigest() for file in (HERE / "switch-take.sh", ROOT / RUN)]
        self.assertEqual(take.read("stage/run.x/takes/switch-terminal.txt"), [
            "take:    switch-terminal.mp4", "script:  switch-take.sh", f"sha256:  {sums[0]}", f"run:     {RUN}", f"sha256:  {sums[1]}",
            "moments: 5.7 9 10 10.9 12.3 13.5 15", "printed:", *lines])

    def test_no_word_from_outside_brings_the_clock_the_pointer_or_the_smaller_letters_back(self):
        take = self.take(STAGE_TERM_POINTS="18", STAGE_POINTER="1", CLOCK="yes", clock="yes")
        self.assertEqual(take.code, 0, take.said)
        self.assertEqual([line[-9:] for line in take.done if line.startswith("back ")], ["&clock=no"])
        self.assertEqual(take.read("log.looks"), ["24 points, pointer 0"])

    def test_moments_from_outside_are_not_waited_for_before_the_stage_is_up(self):
        # The film dies, so the terminal never prints: every pause that was asked for is one of the script's own waits.
        take = self.take(FILM_DIES="1", MOMENTS="3.111 4.111 5.111 6.111 7.111 8.111 9.111")
        self.assertEqual(take.code, 1, take.said)
        self.assertEqual(take.done[:1], ["stage_up"])
        self.assertEqual(sorted(set(take.read("log.sleeps")) - {"0.05", "1", "2"}), [])

    def test_moments_that_the_terminal_or_the_film_can_not_keep_are_refused_before_the_stage(self):
        for env, why in (({"MOMENTS": "1 2 3"}, "MOMENTS has 3 numbers, and there are 7 lines"),
                         ({"MOMENTS": "1 2 3 4 5 6 7 8"}, "MOMENTS has 8 numbers, and there are 7 lines"),
                         ({"MOMENTS": "1 2 3 4 5 6 soon"}, "a moment is a number of seconds like 12 or 12.5, not soon"),
                         ({"MOMENTS": "1 2 3 4 5 6 30"}, "the line at 30 s would not be in a film of 18 s"),
                         ({"MOMENTS": "1 2 3 4 5 6 18"}, "the line at 18 s would not be in a film of 18 s"),
                         ({"SECONDS_OF_IT": "12"}, "the line at 12.3 s would not be in a film of 12 s"),
                         ({"SECONDS_OF_IT": "long"}, "SECONDS_OF_IT is a number of seconds like 18 or 18.5, not long")):
            with self.subTest(**env):
                take = self.take(**env)
                self.assertEqual(take.code, 1, take.said)
                self.assertIn(why, take.said)
                self.assertEqual(take.done, ["stage_down"])
                self.assertEqual(take.read("log.sleeps"), [])

    def test_a_run_that_failed_a_check_is_not_filmed(self):
        take = self.take((ROOT / RUN).read_text().replace("51 checks, 0 failed", "51 checks, 1 failed"))
        self.assertEqual(take.code, 1, take.said)
        self.assertIn("nothing is filmed", take.said)
        self.assertEqual(take.done, ["stage_down"])

    def test_a_film_that_dies_prints_nothing_and_the_stage_goes_down(self):
        take = self.take(FILM_DIES="1")
        self.assertEqual(take.code, 1, take.said)
        self.assertEqual(take.done[-2:], ["take switch-terminal 60", "stage_down"])
        self.assertEqual(take.read("log.terminal"), [])
        self.assertEqual(take.read("stage/run.x/takes/switch-terminal.txt"), [])

    def test_what_it_started_ends_with_it_also_when_its_term_is_lost(self):
        # We read what it says to the end before we ask how it ended, so until then the script is a zombie. A loop that
        # takes that for a script that runs never ends, and it holds the script's output: this would wait for PATIENCE.
        take = self.take(FILM_DIES="1", TERM_IS_LOST="1")
        self.assertEqual(take.code, 1, take.said)
        self.assertEqual(take.done[-3:], ["a TERM is lost", "stage_down", "a TERM is lost"])


if __name__ == "__main__":
    unittest.main()
