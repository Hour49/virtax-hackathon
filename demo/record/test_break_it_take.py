"""Tests break-it-take.sh without a screen: `python3 demo/record/test_break_it_take.py` (no Xvfb, no browser, no network).

break-it-take.sh is the real one. lib.sh, xdotool and curl are stand-ins that write down what they were asked. No pause
is waited for: the stand-in for `sleep` writes down how long it was asked to wait, and returns. So this says what is
moved, in which order and for which moment of the film, and nothing about where a card is on the real page.
"""
import hashlib
import os
import pathlib
import shutil
import signal
import subprocess
import tempfile
import time
import unittest

HERE = pathlib.Path(__file__).resolve().parent
PATIENCE = 120  # seconds, on a busy computer too. Only a test that hangs waits that long, and scripts-test/run ends a file after 300.
ONLINE = "https://wishtree.bogdantruta.com/break-it"
LIB = r"""
# A shell that bash has just forked can lose a TERM: 2 of 861 did on 28 December 2026, and the next TERM ended them.
# Nobody can hold that moment, so with TERM_IS_LOST no TERM of the script arrives.
kill() { if [ -n "${TERM_IS_LOST:-}" ] && [ "$1" != -0 ]; then echo "a TERM is lost" >>"$LOG"; else builtin kill "$@"; fi; }
stage_up() { STAGE_RUN=$STAGE/run.x; mkdir -p "$STAGE_RUN/takes"; export STAGE_RUN; echo stage_up >>"$LOG"; }
# With DOWN_WAITS it begins, and goes on only when the test has made the file beside the log.
stage_down() {
    if [ -n "${DOWN_WAITS:-}" ]; then
        echo "stage_down begins" >>"$LOG"
        until [ -e "$LOG.go" ]; do read -rt 0.01 -u "$nothing"; done
    fi
    echo stage_down >>"$LOG"
}
stage_die() { echo "record: $*" >&2; exit 1; }
win() { echo "win $*" >>"$LOG"; }
point() { echo "point $1 $2" >>"$LOG"; }
click() { echo "click $1 $2" >>"$LOG"; }
SCREEN=:0 XDO=xdo STAGE_TAKE=''
exec {nothing}<><(:)
forever() { read -r -u "$nothing"; }
# FILM: "dies" before its file is there, "dies later" when the moves wait for their first moment, "waits" and never begins.
# "forks": a shell that the script started ends with the script's own traps still on it. bash leaves them on a new shell
# for a moment after the fork, and a shell that is ended in that moment runs them. Nobody can hold that moment, so
# here such a shell runs what the script's trap runs.
take() {
    echo "take $1 $2" >>"$LOG"
    [ "${FILM:-}" != forks ] || (ends)
    case ${FILM:-} in dies) stage_die "the take $1 failed" ;; waits) forever ;; esac
    echo film >"$STAGE_RUN/takes/$1.part.mp4"
    if [ "${FILM:-}" = "dies later" ]; then
        until grep -Eq '^sleep [0-9]+\.[0-9]{3}$' "$LOG"; do read -rt 0.01 -u "$nothing"; done
        stage_die "the take $1 failed"
    fi
    until [ -e "$3" ]; do read -rt 0.01 -u "$nothing"; done
    echo "the sign" >>"$LOG"
    mv "$STAGE_RUN/takes/$1.part.mp4" "$STAGE_RUN/takes/$1.mp4"
    STAGE_TAKE=$STAGE_RUN/takes/$1.mp4
    echo "take:    $1.mp4" >"$STAGE_RUN/takes/$1.txt"
}
# No pause is waited for. The look for the film's file (0.05) lets the others work for a moment. With "dies later" the
# wait for a moment of the film never ends by itself, so only the script can end the moves.
sleep() {
    case $1 in 0.05) read -rt 0.001 -u "$nothing"; return 0 ;; esac
    echo "sleep $1" >>"$LOG"
    [ "${FILM:-}" != "dies later" ] || [[ ! $1 =~ ^[0-9]+\.[0-9]{3}$ ]] || forever
    return 0
}
"""
XDO = '#!/bin/sh\n[ "$1 $2" = "click 5" ] && echo "wheel down" >>"$LOG" || echo "xdotool $*" >>"$LOG"\n'
CURL = '#!/bin/sh\n[ -z "$NO_PAGE" ] || { echo "curl: (6) no such host" >&2; exit 6; }\nfor last; do :; done\necho "curl $last" >>"$LOG"\nprintf %s "the page"\n'
# What is moved, and the moment of the film that each move belongs to, in thousandths of a second.
MOVES = ([("wheel down", 7000 + 250 * turn) for turn in range(7)] + [("point 1320 553", 9600), ("click 1320 553", 10500), ("point 1260 700", 12600)]
         + [("wheel down", 12750 + 250 * turn) for turn in range(17)])


class Take:
    """break-it-take.sh beside the stand-ins, in a folder of its own. `ended` is false if the script was left running."""

    def __init__(self, *arguments, wait=True, **env):
        self.folder = pathlib.Path(tempfile.mkdtemp(prefix="break-it-"))
        (self.folder / "bin").mkdir()
        shutil.copy(HERE / "break-it-take.sh", self.folder)
        (self.folder / "lib.sh").write_text(LIB)
        for name, text in (("xdo", XDO), ("curl", CURL)):
            (self.folder / "bin" / name).write_text(text)
            (self.folder / "bin" / name).chmod(0o755)
        self.log = self.folder / "log"
        self.log.touch()
        environment = os.environ | {"PATH": f"{self.folder / 'bin'}:{os.environ['PATH']}", "STAGE": str(self.folder / "stage"), "LOG": str(self.log),
                                    "NO_PAGE": ""} | env
        began = time.monotonic()
        # With ctrl+c as a new program has it: a test that a script started with & has it ignored, and bash can't trap what
        # it was given as ignored (found in review).
        self.script = subprocess.Popen(["bash", self.folder / "break-it-take.sh", *arguments], env=environment, text=True, stdin=subprocess.DEVNULL,
                                       stdout=subprocess.PIPE if wait else subprocess.DEVNULL, stderr=subprocess.STDOUT, start_new_session=True,
                                       preexec_fn=lambda: signal.signal(signal.SIGINT, signal.SIG_DFL))
        if not wait:
            return
        try:
            # It returns when nobody has the script's output any more: a move that lives on keeps us here.
            self.said, _ = self.script.communicate(timeout=PATIENCE)
        except subprocess.TimeoutExpired:
            did = self.does()
            self.close()
            raise AssertionError(f"it did not end, or something that it started did not: {did}") from None
        self.took = int((time.monotonic() - began) * 1000) + 1
        self.code = self.script.returncode
        notes = self.folder / "stage/run.x/takes/try-to-break-it.txt"
        self.notes = notes.read_text().splitlines() if notes.exists() else []
        self.done = self.does()
        self.close()

    def does(self):
        return self.log.read_text().splitlines()

    def alive(self):
        """Is anything left of the script and of what it started? They are a session of their own."""
        try:
            os.killpg(self.script.pid, 0)
        except ProcessLookupError:
            return False
        return True

    def close(self):
        # Without asking first whether anything is left: the last of them can end between the question and the kill.
        try:
            os.killpg(self.script.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        self.script.wait()
        shutil.rmtree(self.folder, ignore_errors=True)


def without_pauses(lines):
    return [line for line in lines if not line.startswith("sleep ")]


class TheTake(unittest.TestCase):
    def test_one_browser_with_its_bar_then_the_moves_in_their_order_all_inside_the_film(self):
        take = Take()
        self.assertEqual(take.code, 0, take.said)
        self.assertEqual(without_pauses(take.done), [
            f"curl {ONLINE}", "stage_up", f"win page 0 0 1920 1080 {ONLINE} bar 1.5", "point 1260 700", "take try-to-break-it 60",
            *(move for move, _ in MOVES), "the sign", "stage_down"])

    def test_each_move_waits_for_its_own_moment_of_the_film_and_not_for_the_move_before_it(self):
        take = Take()
        self.assertEqual(take.code, 0, take.said)
        film = take.done[take.done.index("take try-to-break-it 60") + 1:take.done.index("the sign")]
        asked, pause = [], None
        for line in film:
            if line.startswith("sleep "):
                pause = round(float(line.removeprefix("sleep ")) * 1000)
            else:
                asked.append((line, pause))
                pause = None
        self.assertEqual([move for move, _ in asked], [move for move, _ in MOVES])
        # Nothing was waited for, so each pause that was asked for is what was left until the move's moment. The whole
        # script took `took`, so no more than that can be missing. A move without a pause was late already.
        for (move, pause), (_, moment) in zip(asked + [("the end of the take", pause)], MOVES + [("", 22500)]):
            with self.subTest(move=move, moment=moment):
                if pause is None:
                    self.assertGreaterEqual(take.took, moment, "it did not wait for its moment")
                else:
                    self.assertLessEqual(pause, moment)
                    self.assertGreaterEqual(pause, moment - take.took)

    def test_the_notes_name_the_script_its_sum_the_address_and_the_sum_of_the_page(self):
        script = hashlib.sha256((HERE / "break-it-take.sh").read_bytes()).hexdigest()
        page = hashlib.sha256(b"the page").hexdigest()
        for arguments, address in (((), ONLINE), (("http://127.0.0.1:1/other",), "http://127.0.0.1:1/other")):
            with self.subTest(address=address):
                take = Take(*arguments)
                self.assertEqual(take.code, 0, take.said)
                self.assertEqual(take.notes, [
                    "take:    try-to-break-it.mp4", "script:  break-it-take.sh", f"sha256:  {script}", f"page:    {address}",
                    f"fetched: {page} (sha256 of the page as curl got it right before the take)"])
                self.assertIn(f"win page 0 0 1920 1080 {address} bar 1.5", take.done)

    def test_without_the_page_no_stage_and_no_film(self):
        take = Take(NO_PAGE="1")
        self.assertEqual(take.code, 1, take.said)
        self.assertIn("can't be fetched: nothing is filmed", take.said)
        # Only the look for something to end, which finds nothing.
        self.assertEqual(take.done, ["stage_down"])

    def test_a_film_that_dies_at_its_begin_moves_nothing_and_the_stage_goes_down(self):
        take = Take(FILM="dies")
        self.assertEqual(take.code, 1, take.said)
        # The stage goes down once: the moves are ended in their first moment here, and they do not take it down too.
        self.assertEqual(without_pauses(take.done), [
            f"curl {ONLINE}", "stage_up", f"win page 0 0 1920 1080 {ONLINE} bar 1.5", "point 1260 700", "take try-to-break-it 60", "stage_down"])

    def test_the_moves_end_with_the_script_also_when_their_term_is_lost(self):
        # Until we have read all that it says the script is a zombie, and moves that take that for a script that runs never end.
        take = Take(FILM="dies", TERM_IS_LOST="1")
        self.assertEqual(take.code, 1, take.said)
        self.assertEqual(without_pauses(take.done)[-3:], ["take try-to-break-it 60", "a TERM is lost", "stage_down"])

    def test_a_shell_that_the_script_started_does_not_take_the_stage_down_or_end_the_moves(self):
        take = Take(FILM="forks")
        self.assertEqual(take.code, 0, take.said)
        self.assertEqual(without_pauses(take.done)[-2:], ["the sign", "stage_down"])
        self.assertEqual(take.done.count("stage_down"), 1)

    def test_a_film_that_dies_later_ends_the_moves_with_it(self):
        # The moves wait for their first moment then, and that wait does not end by itself.
        take = Take(FILM="dies later")
        self.assertEqual(take.code, 1, take.said)
        self.assertEqual(without_pauses(take.done)[-2:], ["take try-to-break-it 60", "stage_down"])
        self.assertEqual(take.notes, [])

    def test_the_moves_end_by_themselves_when_the_script_is_killed_before_the_film(self):
        take = Take(wait=False, FILM="waits")
        try:
            self.until(lambda: "take try-to-break-it 60" in take.does())
            os.kill(take.script.pid, signal.SIGKILL)
            take.script.wait()
            self.until(lambda: not take.alive(), "the moves live on, and wait for a film that never comes")
            self.assertNotIn("wheel down", take.does())
        finally:
            take.close()

    def test_a_second_ctrl_c_does_not_end_the_clean_up_in_its_middle(self):
        take = Take(wait=False, FILM="waits", DOWN_WAITS="1")
        try:
            self.until(lambda: "take try-to-break-it 60" in take.does())
            os.kill(take.script.pid, signal.SIGINT)
            self.until(lambda: "stage_down begins" in take.does())
            os.kill(take.script.pid, signal.SIGINT)
            take.log.with_name("log.go").touch()
            self.assertEqual(take.script.wait(timeout=PATIENCE), 130)
            self.assertEqual(take.does()[-2:], ["stage_down begins", "stage_down"])
        finally:
            take.close()

    def until(self, asks, otherwise="not in time"):
        end = time.monotonic() + PATIENCE
        while not asks() and time.monotonic() < end:
            time.sleep(0.01)
        self.assertTrue(asks(), otherwise)


if __name__ == "__main__":
    unittest.main()
