"""Tests update-take.sh without a screen: `python3 demo/record/test_update_take.py` (no Xvfb, no browser, no virtax).

update-take.sh is the real one. lib.sh and node are stand-ins: a click presses what pages.mjs was asked about last, and
a small model of our pages says what comes then. A thread is the run, and speaks with it through TAKE_FACTS as
apps/control/tests/take-hooks.sh does. So this says nothing about where a button is on a real page.
"""
import json
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import threading
import time
import unittest

HERE = pathlib.Path(__file__).resolve().parent
PATIENCE = 20  # seconds. Only a failing test waits that long.
LIB = r"""
stage_up() { STAGE_RUN=$STAGE/run.x; mkdir -p "$STAGE_RUN/takes" "$STAGE_RUN/frame"; export STAGE_RUN; echo stage_up >>"$LOG"; }
stage_down() {
    echo stage_down >>"$LOG"
    [ -d "${STAGE_RUN:-/none}" ] || return 0
    touch "$STAGE_RUN/screen-is-gone"
    [ ! -s "$STAGE_RUN/pids" ] || kill $(cat "$STAGE_RUN/pids") 2>/dev/null || true
}
stage_die() { echo "record: $*" >&2; exit 1; }
remember() { echo "$1" >>"$STAGE_RUN/pids"; }
own() { exec "$@"; }
status() { :; }
back() { echo "back $1" >>"$LOG"; }
win() { echo "win $1 $6" >>"$LOG"; }
point() { :; }
type_in() { echo "type $1" >>"$LOG"; printf %s "$1" >"$MODEL/typed"; }
click() { node pages.mjs - pressed; }
take() {
    echo "take $1" >>"$LOG"; echo film >"$STAGE_RUN/takes/$1.part.mp4"
    [ -z "${FILM_DIES:-}" ] || stage_die "the take $1 failed"
    until [ -e "$3" ]; do [ ! -e "$STAGE_RUN/screen-is-gone" ] || exit 1; command sleep 0.02; done
    mv "$STAGE_RUN/takes/$1.part.mp4" "$STAGE_RUN/takes/$1.mp4"
}
sleep() { command sleep 0.005; }
"""
# The pages: what is shown in each window, and what a press does there.
NODE = r'''#!/usr/bin/env -S python3 -IS
import json, os, pathlib, sys
model = pathlib.Path(os.environ["MODEL"])
file, what, *words = sys.argv[2:]
last = model / "last"
def log(text):
    with open(os.environ["LOG"], "a") as out: out.write(text + "\n")
def fails(text):
    print(text, file=sys.stderr); sys.exit(1)
if what == "pressed":
    name, selector = json.loads(last.read_text())
else:
    name = pathlib.Path(file).parent.name.removeprefix("profile-")
state = model / name
page = json.loads(state.read_text()) if state.exists() else {"at": "door", "born": 1}
facts = pathlib.Path(os.environ["TAKE_FACTS"])
def seen():
    at = page["at"]
    if at == "door": return ['button[value="']
    if at == "app": return ["app"] + (['a:text-is("Open again")'] if page.get("more") else ["button.more"])
    if at == "begin": return ["#release", "/updates/begin"]
    if at == "look": return ["/updates/fine"]
    if at == "busy": return ['h1:text-is("One moment")', "Look again", 'main a[href="/updates"]']
    asks = (facts / "asks").read_text().split() if (facts / "asks").exists() else []
    return ["Look again", 'main a[href="/updates"]'] + [f"look?version={one}\"" for one in asks if one not in page["answered"]]
shown = lambda selector: any(one in selector for one in seen()) and not (page["at"] != "busy" and "One moment" in selector)
if what == "where":
    found = [one for one in words if shown(one)]
    if not found: fails(f"nobody can see {words}")
    last.write_text(json.dumps([name, found[0]])); print("10 20")
elif what == "shows": print("yes" if any(map(shown, words)) else "no")
elif what == "value": print((model / "typed").read_text() if (model / "typed").exists() else "", end="")
elif what == "born": print(page["born"])
elif what == "tells": print(json.dumps(page))
elif what == "goes": page.update(at="begin", born=page["born"] + 1); print(words[0])
elif what == "pressed":
    log(f"press {name} {selector}")
    page["born"] += 1
    if page["at"] == "door": page["at"] = "app"
    elif "button.more" in selector: page.update(more=True, born=page["born"] - 1)
    elif "Open again" in selector: page.update(more=False)
    elif selector == "#release": page["born"] -= 1
    elif "/updates/begin" in selector: page.update(at="updates", answered=[]); (model / "begun").touch()
    elif "look?version" in selector: page.update(at="look", about=selector.split('version=')[1].strip('"]'))
    elif "/updates/fine" in selector:
        if os.environ.get("BUSY") and not (model / "was-busy").exists():
            (model / "was-busy").touch(); page["at"] = "busy"
        else: page.update(at="updates", answered=page["answered"] + [page["about"]])
    else: page["at"] = "updates"
state.write_text(json.dumps(page))
'''
FACTS = {"public": "127.0.0.1:18180", "owner": "teacher-2", "release": "release-2", "mark": "golden2-x", "work": "/work", "stands_in": "REHEARSAL without virtax",
         "people": [{"person": one, "name": one, "says": "a wish"} for one in ("pupil-3", "teacher-1", "parent-2", "teacher-2")]}


class Take:
    """update-take.sh, and `run` in a thread of its own as the run that it films."""

    def __init__(self, run, **env):
        self.folder = pathlib.Path(tempfile.mkdtemp(prefix="take-"))
        try:
            for name in ("bin", "stage", "facts", "model"):
                (self.folder / name).mkdir()
            shutil.copy(HERE / "update-take.sh", self.folder)
            (self.folder / "lib.sh").write_text(LIB)
            (self.folder / "strip-live.sh").write_text('echo "strip $TESTS $1 $2" >>"$LOG"\n')
            (self.folder / "bin/node").write_text(NODE)
            (self.folder / "bin/node").chmod(0o755)
            self.facts, self.log = self.folder / "facts", self.folder / "log"
            self.log.touch()
            environment = os.environ | {
                "PATH": f"{self.folder / 'bin'}:{os.environ['PATH']}", "STAGE": str(self.folder / "stage"), "TAKE_FACTS": str(self.facts),
                "PLAYWRIGHT": "/nowhere", "MODEL": str(self.folder / "model"), "LOG": str(self.log)} | env
            script = subprocess.Popen(["bash", self.folder / "update-take.sh"], env=environment, text=True, stdin=subprocess.DEVNULL,
                                      stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            threading.Thread(target=run, args=(self,), daemon=True).start()
            try:
                self.said, _ = script.communicate(timeout=PATIENCE)
            except subprocess.TimeoutExpired:
                script.kill()
                raise AssertionError(f"it did not end: {script.communicate()[0][-2000:]}") from None
            self.code, self.does = script.returncode, self.log.read_text().splitlines()
            self.filmed = (self.facts / "filmed").read_text().strip()
            takes = self.folder / "stage/run.x/takes"
            self.takes = sorted(one.name for one in takes.iterdir()) if takes.exists() else []
        finally:
            shutil.rmtree(self.folder, ignore_errors=True)

    def tells(self, name, text=""):
        (self.facts / f"{name}.tmp").write_text(text)
        (self.facts / f"{name}.tmp").rename(self.facts / name)

    def waits_for(self, *path):
        end = time.monotonic() + PATIENCE
        while not self.folder.joinpath(*path).exists() and time.monotonic() < end:
            time.sleep(0.01)

    def pressed(self):
        return [line.removeprefix("press ") for line in self.does if line.startswith("press ")]


def whole(take, asks="missed-deadlines put-away", facts=FACTS):
    take.tells("run.json", json.dumps(facts))
    take.waits_for("facts", "ready")
    take.tells("begin")
    take.waits_for("model", "begun")
    take.tells("asks", asks)
    # The run says it when each question has its answer.
    end = time.monotonic() + PATIENCE
    owner = take.folder / "model/owner"
    while time.monotonic() < end:
        try:
            if json.loads(owner.read_text()).get("answered") == asks.split():
                break
        except (ValueError, FileNotFoundError):
            pass
        time.sleep(0.01)
    take.tells("switched", "Done over Switched")


def button(line):
    """`one0 ...value="pupil-3"` as `one0 pupil-3`, and so on: who presses what."""
    name, selector = line.split(" ", 1)
    for sign, short in (("button.more", "More"), ("Open again", "Open again"), ("#release", "release"), ("/updates/begin", "Begin"), ("/updates/fine", "yes"),
                        ('a[href="/updates"]', "back to the update")):
        if sign in selector:
            return f"{name} {short}"
    return f"{name} {re.findall(r'(?:value="|version=)([^"]+)', selector)[-1]}"


class TheTake(unittest.TestCase):
    AGAIN = [f"one{i} {what}" for i in range(4) for what in ("More", "Open again")]

    def test_a_whole_take_presses_everything_in_its_order_and_says_that_it_is_complete(self):
        take = Take(whole)
        self.assertEqual((take.code, take.filmed), (0, "complete"), take.said)
        self.assertEqual([button(line) for line in take.pressed()], [
            "owner teacher-2", "one0 pupil-3", "one1 teacher-1", "one2 parent-2", "one3 teacher-2", "owner release", "owner Begin",
            # The pages that people have open are loaded again before the first yes, not after it.
            *self.AGAIN, "owner missed-deadlines", "owner yes", "owner put-away", "owner yes", *self.AGAIN])
        self.assertEqual(take.takes, ["update.mp4", "update.notes.txt", "update.run.json"])
        self.assertIn("type release-2", take.does)
        # Everybody is signed in before the film, and the windows are closed before the run hears of the end.
        film = take.does.index("take update")
        self.assertEqual(sum(line.startswith("press ") for line in take.does[:film]), 5)
        self.assertIn("stage_down", take.does[film:])

    def test_the_screen_says_who_moves_the_pointer_and_what_stands_in_for_virtax(self):
        for facts, note, strips in ((FACTS, "note=REHEARSAL without virtax. A script moves the pointer", 0),
                                    ({key: value for key, value in FACTS.items() if key != "stands_in"}, "note=A script moves the pointer", 1)):
            with self.subTest(note):
                take = Take(lambda take, facts=facts: whole(take, facts=facts))
                self.assertEqual(take.code, 0, take.said)
                self.assertTrue(any(line.startswith("back ") and line.endswith(note) for line in take.does), take.does)
                self.assertEqual(sum(line.startswith("strip ") and line.endswith("/work golden2-x") for line in take.does), strips)

    def test_an_answer_that_our_page_did_not_take_is_given_again(self):
        take = Take(lambda take: whole(take, asks="put-away"), BUSY="1")
        self.assertEqual((take.code, take.filmed), (0, "complete"), take.said)
        self.assertEqual([button(line) for line in take.pressed()].count("owner yes"), 2)

    def test_a_run_that_ends_early_ends_the_take_and_it_says_so(self):
        def cut_off(take):
            take.tells("run.json", json.dumps(FACTS))
            take.waits_for("facts", "ready")
            take.tells("over", "1")
        take = Take(cut_off)
        self.assertEqual(take.code, 1, take.said)
        self.assertEqual(take.filmed, "it failed at: waiting for the word to begin: the run has ended with 1")
        self.assertIn("stage_down", take.does)
        self.assertEqual([one for one in take.takes if one.endswith("mp4")], ["update.part.mp4"], "it has the name of a film that is not complete")

    def test_a_film_that_dies_ends_the_take_before_anybody_presses_begin(self):
        take = Take(whole, FILM_DIES="1")
        self.assertEqual(take.code, 1, take.said)
        self.assertIn("the film has ended", take.filmed)
        self.assertNotIn("owner Begin", [button(line) for line in take.pressed()])

    def test_an_update_without_a_question_is_filmed_to_its_end(self):
        def other(take):
            take.tells("run.json", json.dumps(FACTS))
            take.waits_for("facts", "ready")
            take.tells("begin")
            take.waits_for("model", "begun")
            take.tells("asks", "")
            take.tells("switched")
        self.assertEqual(Take(other).filmed, "complete")

    def test_without_its_run_it_gives_up_after_its_limit(self):
        take = Take(lambda take: None, RUN_SECONDS="1")
        self.assertEqual((take.code, take.does), (1, ["stage_down"]))
        self.assertIn("not in time: told run.json", take.filmed)


if __name__ == "__main__":
    unittest.main()
