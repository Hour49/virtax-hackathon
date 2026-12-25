"""Tests demo/record/kill-take.sh on stand-ins: `python3 demo/record/test_kill_take.py`.

The script and pointer.sh are the real ones. The stage, the browsers, the terminal and the run are stand-ins, so this says
nothing about what a real browser shows, and nothing about virtax.
"""
import json
import os
import pathlib
import shutil
import signal
import subprocess
import tempfile
import unittest

from test_update_take import HERE, LIB, PATIENCE, together

MORE = r"""
win() { echo "win $1 $6 ${8:-1.5}" >>"$LOG"; echo 7 >"$STAGE_RUN/win-$1.pid"; }
term() { echo "term $1" >>"$LOG"; echo 7 >"$STAGE_RUN/win-$1.pid"; }
has_window() { :; }
to_term() { echo "to_term" >>"$LOG"; }
shut() { echo "shut $1" >>"$LOG"; }
key() {
    echo "key $1, held: $([ -e "$TAKE_FACTS/held" ] && echo yes || echo no)" >>"$LOG"
    # The run: it is dead as soon as Enter comes, and it starts again when the browser has shown its error.
    [ "$1" != Return ] || [ ! -e "$TAKE_FACTS/held" ] || touch "$TAKE_FACTS/dead"
}
"""
# What the pages show. `down` is while `control` is dead, and MESSAGES is how often the message is there after the new start.
NODE = r'''#!/usr/bin/env -S python3 -IS
import os, pathlib, sys
facts, last, wrote, broken = pathlib.Path(os.environ["TAKE_FACTS"]), "", False, False
def log(text):
    with open(os.environ["LOG"], "a") as out: out.write(text + "\n")
for line in sys.stdin:
    number, name, what, *words = line.rstrip("\n").split("\t")
    back, dead = (facts / "back").exists(), (facts / "dead").exists()
    word, answer = " ".join(words), ""
    if what == "reload": last, answer = "reload", "88 130"
    # Cai's message is below the end of his window until the wheel has turned BELOW times.
    elif what == "where" and name == "cai" and ".prose" in word and pathlib.Path(os.environ["LOG"]).read_text().count("wheel") < int(os.environ.get("BELOW", "0")):
        print(number, "no", "it is outside of the window", flush=True); continue
    elif what == "where": last, answer = word, "10 20"
    elif what == "pressed":
        log(f"press {last}")
        if last == "reload":
            broken = dead and not back and not os.environ.get("NO_ERROR")
            if dead and not broken and not back: log("a page without an error")
            if broken: (facts / "now").touch()
        if "Send message" in last: wrote = True
    elif what == "shows": answer = "yes" if (word == "#main-frame-error") == broken else "no"
    elif what == "count": answer = (os.environ.get("MESSAGES", "1") if back else "1") if wrote else "0"
    elif what == "tells": answer = "{}"
    print(number, "ok", answer, flush=True)
'''


def take(**env):
    """It films a run that answers at once. The code, what it did, and what it told the run."""
    folder = pathlib.Path(tempfile.mkdtemp(prefix="kill-take-"))
    try:
        for name in ("bin", "stage", "facts"):
            (folder / name).mkdir()
        for name in ("kill-take.sh", "pointer.sh"):
            shutil.copy(HERE / name, folder)
        (folder / "lib.sh").write_text(LIB + MORE)
        (folder / "strip-live.sh").write_text("")
        (folder / "bin/node").write_text(NODE)
        (folder / "bin/node").chmod(0o755)
        (folder / "bin/xdo").write_text('#!/bin/sh\n[ "$*" != "click 5" ] || echo wheel >>"$LOG"\n')
        (folder / "bin/xdo").chmod(0o755)
        (folder / "log").touch()
        facts = folder / "facts"
        (facts / "run.json").write_text(json.dumps({"public": "127.0.0.1:18180", "work": "/work", "mark": "kill-x", "control": "4711", "output": "/results/kill.txt"}))
        # The run holds the database when the film runs, and it starts `control` when the browser has shown its error.
        run = 'for one in ready:held dark:back; do until [ -e "$0/${one%:*}" ]; do [ -d "$0" ] || exit; sleep 0.02; done; [ -n "$NEVER" ] || touch "$0/${one#*:}"; done'
        helper = subprocess.Popen(["bash", "-c", run, facts], env=os.environ | {"NEVER": env.pop("NEVER", "")})
        environment = os.environ | {
            "PATH": f"{folder / 'bin'}:{os.environ['PATH']}", "STAGE": str(folder / "stage"), "TAKE_FACTS": str(facts), "PLAYWRIGHT": "/nowhere",
            "TEST": str(os.getpid()), "LOG": str(folder / "log"), "MODEL": str(folder)} | env
        script = subprocess.Popen(["bash", folder / "kill-take.sh"], env=environment, text=True, stdin=subprocess.DEVNULL,
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            said, _ = script.communicate(timeout=PATIENCE)
        except subprocess.TimeoutExpired:
            os.killpg(script.pid, signal.SIGKILL)
            raise AssertionError(f"it did not end: {script.communicate()[0][-2000:]}") from None
        finally:
            helper.kill()
            helper.wait()
        return script.returncode, (folder / "log").read_text().splitlines(), (facts / "filmed").read_text().strip(), sorted(one.name for one in facts.iterdir()), said
    finally:
        shutil.rmtree(folder, ignore_errors=True)


class TheTake(unittest.TestCase):
    def test_enter_comes_only_when_the_run_holds_the_database_and_the_message_is_there_before_and_after(self):
        code, does, filmed, _, said = take()
        self.assertEqual((code, filmed), (0, "complete"), said)
        typed = does.index("type kill -9 4711")
        film, enter = does.index("take kill"), does.index("key Return, held: yes")
        self.assertTrue(typed < film < enter, does)
        # Nothing is pressed or looked at between the sign and Enter, and nobody enters the kill before.
        self.assertNotIn("key Return, held: no", does[typed:])
        self.assertEqual([line for line in does[enter:] if line.startswith("press ")][:2], ["press reload"] * 2)
        sent = next(i for i, line in enumerate(does) if "Send message" in line and line.startswith("press"))
        self.assertLess(sent, does.index("win cai http://app.localhost:18180/ 1.5"))
        # At 150 % the form of the real app is higher than her window (containers, 25 December 2026).
        self.assertIn("win mira http://app.localhost:18180/ 1", does)
        self.assertLess(does.index("shut mira"), film)

    def test_a_message_below_the_window_is_scrolled_to_and_one_that_never_comes_is_a_failed_take(self):
        (code, does, _, _, said), (never, _, filmed, _, _) = together(lambda: take(BELOW="7"), lambda: take(BELOW="999"))
        self.assertEqual(code, 0, said)
        self.assertIn("9 turns of the wheel", said)
        self.assertGreaterEqual(does[:does.index("take kill")].count("wheel"), 7)
        self.assertEqual(never, 1)
        self.assertIn("more than 10 turns of the wheel below", filmed)

    def test_the_screen_says_in_one_line_that_our_script_holds_kills_moves_and_starts_again(self):
        _, does, _, _, said = take()
        self.assertIn('It counts only if the run ends with "all checks passed"', said)
        title = [line for line in does if line.startswith("back ")]
        self.assertEqual(title, ["back title=Our script holds the database here so the kill hits it, types the kill, moves the pointer and starts the server again"])
        self.assertLessEqual(len(title[0].removeprefix("back title=")), 118)

    def test_a_message_that_is_not_there_once_is_a_failed_take(self):
        for (code, _, filmed, _, said), times in zip(together(*(lambda n=n: take(MESSAGES=n) for n in "02")), "02"):
            self.assertEqual(code, 1, said)
            self.assertIn(f"the message is there {times} times, and not once", filmed)

    def test_without_the_browsers_error_page_the_run_is_not_told_that_it_was_seen(self):
        code, _, filmed, facts, said = take(NO_ERROR="1", PAGE_SECONDS="5")
        self.assertEqual(code, 1, said)
        self.assertIn("not in time: shows cai #main-frame-error", filmed)
        self.assertNotIn("dark", facts)

    def test_enter_never_comes_without_the_runs_sign(self):
        code, does, filmed, _, said = take(NEVER="1", MOST_SECONDS="2")
        self.assertEqual(code, 1, said)
        self.assertIn("not in time: told held", filmed)
        self.assertNotIn("key Return, held: no", does[does.index("type kill -9 4711"):])


if __name__ == "__main__":
    unittest.main()
