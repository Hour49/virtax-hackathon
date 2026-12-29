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
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
PATIENCE = 120  # seconds, on a busy computer too. Only a test that hangs waits that long, and scripts-test/run ends a file after 300.
LIB = r"""
stage_up() { STAGE_RUN=$STAGE/run.x; mkdir -p "$STAGE_RUN/takes" "$STAGE_RUN/frame"; export STAGE_RUN; echo stage_up >>"$LOG"; }
stage_down() {
    if [ -e "$TAKE_FACTS/filmed" ]; then echo "stage_down after the word" >>"$LOG"; else echo stage_down >>"$LOG"; fi
    [ -d "${STAGE_RUN:-/none}" ] || return 0
    touch "$STAGE_RUN/screen-is-gone"
    [ ! -s "$STAGE_RUN/pids" ] || kill $(cat "$STAGE_RUN/pids") 2>/dev/null || true
}
stage_die() { echo "record: $*" >&2; exit 1; }
remember() { echo "$1" >>"$STAGE_RUN/pids"; }
own() { exec "$@"; }
status() { :; }
back() { echo "back $1" >>"$LOG"; }
win() { echo "win $1 $6" >>"$LOG"; echo 7 >"$STAGE_RUN/win-$1.pid"; }
SCREEN=:0 XDO=xdo
point() { :; }
type_in() { echo "type $1" >>"$LOG"; printf %s "$1" >"$MODEL/typed"; }
click() { pages - pressed >/dev/null; }
take() {
    echo "take $1" >>"$LOG"; echo film >"$STAGE_RUN/takes/$1.part.mp4"
    [ -z "${FILM_DIES:-}" ] || stage_die "the take $1 failed"
    until [ -e "$3" ]; do [ ! -e "$STAGE_RUN/screen-is-gone" ] || exit 1; read -rt 0.02 -u "$nothing"; done
    mv "$STAGE_RUN/takes/$1.part.mp4" "$STAGE_RUN/takes/$1.mp4"
}
# No pause is waited for. Only a loop that asks again (0.2) lets the others work for a moment, and so does the strip's line
# (1). By bash itself: a program for each pause made nearly all the time of these tests.
exec {nothing}<><(:)
# Nobody else ends a take whose test is gone: it is in a session of its own, where ctrl+c does not reach it.
sleep() {
    kill -0 "$TEST" 2>/dev/null || exit 1
    case $1 in 0.*) ;; *) echo "sleep $1" >>"$LOG"; [ -e "$TAKE_FACTS/ready" ] || echo "before ready: sleep $1" >>"$LOG" ;; esac
    case $1 in 0.2) read -rt 0.01 -u "$nothing" ;; 1) read -rt 0.5 -u "$nothing" ;; esac
    return 0
}
"""
# The pages: what is shown in each window, and what a press does there.
NODE = r'''#!/usr/bin/env -S python3 -IS
import json, os, pathlib, sys
model = pathlib.Path(os.environ["MODEL"])
facts = pathlib.Path(os.environ["TAKE_FACTS"])
windows, last = {}, None
def log(text):
    with open(os.environ["LOG"], "a") as out: out.write(text + "\n")
def seen(page):
    at = page["at"]
    if at == "door": return ['button[value="']
    if at == "app": return page["release"] + [f'app:nav[aria-label="Main"] a:text-is("{one}")' for one in page["menu"]] + page["on"] + (['a:text-is("Open again")'] if page.get("more") else ["button.more"])
    if at == "begin": return ["#release", "/updates/begin"]
    if at == "look":
        # Only one yes is on the page. If something could not be shown, it is the other one, with an address of its own.
        yes = "/updates/fine-unseen" if page["about"] in os.environ.get("UNSEEN", "").split() else "/updates/fine"
        return [".pair", f'action="{yes}"', 'action^="/updates/fine"']
    if at == "busy": return ['h1:text-is("One moment")', "Look again", 'main a[href="/updates"]']
    asks = (facts / "asks").read_text().split() if (facts / "asks").exists() else []
    if (facts / "switched").exists() and not os.environ.get("STILL_GOES_ON"): return ["/updates/begin"]
    asks, to_read = [one for one in asks if one not in page["answered"]], os.environ.get("TO_READ", "").split()
    # A list and one button for all of them, on this page. These wishes have no page of their own.
    listed = [f'"/updates/have-read"]:has(input[name="list"]:is([value^="{one}:"' for one in asks if one in to_read]
    return ["Look again", 'main a[href="/updates"]'] + [f"look?version={one}\"" for one in asks if one not in to_read] + listed
def shown(page, selector):
    return any(one in selector for one in seen(page)) and not (page["at"] != "busy" and "One moment" in selector)
# What "Open again" and a sign-in bring: the app in the release that this person has now, or a page of ours.
def opens(page, name):
    after = (facts / "switched").exists()
    keeps = (facts / "switched").read_text().split() if after else []
    page["release"] = ["new" if after and page["person"] not in keeps else "old"]
    page.update(on=[], menu=[] if os.environ.get("NO_ENTRY") else ["Missed deadlines", "This week"])
    if after and name in os.environ.get("OURS", "").split():
        done = model / f"ours-{name}"
        times = len(done.read_text()) if done.exists() else 0
        if times < int(os.environ.get("OURS_TIMES", "1")):
            done.write_text("x" * (times + 1)); page["release"] = []
def press(name, selector):
    page = windows[name]
    log(f"press {name} {selector}")
    page["born"] += 1
    if page["at"] == "door":
        page.update(at="app", person=selector.split('value="')[1].split('"')[0]); opens(page, name)
    elif selector.startswith("app:"):
        entry, wrong = selector.split('"')[-2], os.environ.get("WRONG")
        page["on"] = [f'a[aria-current="page"]:text-is("{"Home" if wrong == "menu" else entry}")', f'app:h1:text-is("{"Home" if wrong == "heading" else entry}")']
    elif "button.more" in selector: page.update(more=True, born=page["born"] - 1)
    elif "Open again" in selector: 
        page["more"] = False; opens(page, name)
    elif selector == "#release": page["born"] -= 1
    elif "/updates/begin" in selector:
        page.update(at="updates", answered=[]); (model / "begun").touch()
    elif "look?version" in selector: page.update(at="look", about=selector.split('version=')[1].strip('"]'))
    elif "/updates/have-read" in selector:
        # The browser shows the old page for a moment after the press.
        page["old_page_for"] = 3
    elif "/updates/fine" in selector:
        if os.environ.get("BUSY") and not (model / "was-busy").exists():
            (model / "was-busy").touch(); page["at"] = "busy"
        else:
            page.update(at="updates", answered=page["answered"] + [page["about"]])
            (model / "answered").write_text(" ".join(page["answered"]))
    else: page["at"] = "updates"
def is_read(page):
    if os.environ.get("BUSY") and not (model / "was-busy").exists():
        (model / "was-busy").touch(); page["at"] = "busy"
    else:
        page["answered"] += [one for one in (facts / "asks").read_text().split() if one in os.environ["TO_READ"].split()]
        (model / "answered").write_text(" ".join(page["answered"]))
def does(name, what, words):
    global last
    if what == "pressed": return press(*last)
    page = windows.setdefault(name, {"at": "door", "born": 1})
    if what == "where":
        found = [one for one in words if shown(page, one)]
        if not found: raise ValueError(f"nobody can see {words}")
        last = name, found[0]
        return "10 20"
    if what == "scrolls": return log(f"scroll {name} {words[0]}") or ""
    if what == "shows":
        if page.get("old_page_for"):
            page["old_page_for"] -= 1
            if page["old_page_for"] == 0: is_read(page)
        return "yes" if any(shown(page, one) for one in words) else "no"
    if what == "value": return (model / "typed").read_text()
    if what == "born": return page["born"]
    if what == "tells": return json.dumps(page)
    if what != "goes": raise ValueError(f"not {what}")
    page.update(at="begin", born=page["born"] + 1)
    return words[0]
if os.environ.get("LATE"): print("1.1 ok yes", flush=True)  # an answer to somebody who has stopped waiting
for line in sys.stdin:
    number, name, what, *words = line.rstrip("\n").split("\t")
    try: print(number, "ok", does(name, what, words), flush=True)
    except ValueError as error: print(number, "no", error, flush=True)
'''
FACTS = {"public": "127.0.0.1:18180", "owner": "teacher-2", "release": "release-2", "mark": "golden2-x", "work": "/work", "stands_in": "REHEARSAL without virtax",
         "people": [{"person": one, "name": one, "says": "a wish"} | opens for one, opens in (
             ("pupil-3", {}), ("teacher-1", {"opens": "Missed deadlines"}), ("parent-2", {"opens": "This week"}), ("teacher-2", {"opens": None}))]}


class Over(Exception):
    """The take has ended, so its run waits for nothing any more."""


class Take:
    """update-take.sh, and `run` in a thread of its own as the run that it films."""

    def __init__(self, run, after_ready=None, **env):
        self.folder = pathlib.Path(tempfile.mkdtemp(prefix="take-"))
        self.over, self.run = threading.Event(), threading.Thread(target=self.runs, args=(run,), daemon=True)
        try:
            for name in ("bin", "stage", "facts", "model"):
                (self.folder / name).mkdir()
            for name in ("update-take.sh", "pointer.sh"):
                shutil.copy(HERE / name, self.folder)
            (self.folder / "lib.sh").write_text(LIB)
            (self.folder / "strip-live.sh").write_text('echo "strip $TESTS $1 $2" >>"$LOG"\n')
            (self.folder / "bin/node").write_text(NODE)
            (self.folder / "bin/node").chmod(0o755)
            # The size of the owner's window, and place and size of the four others after the switch.
            (self.folder / "bin/xdo").write_text('#!/bin/sh\n[ "$1" != search ] || { echo 7; exit; }\n[ "$1" != windowmove ] || { echo "up $3 $4 $7 $8" >>"$LOG"; exit; }\necho "size $3 $4" >>"$LOG"\n')
            (self.folder / "bin/xdo").chmod(0o755)
            self.facts, self.log = self.folder / "facts", self.folder / "log"
            self.log.touch()
            environment = os.environ | {
                "PATH": f"{self.folder / 'bin'}:{os.environ['PATH']}", "STAGE": str(self.folder / "stage"), "TAKE_FACTS": str(self.facts),
                "PLAYWRIGHT": "/nowhere", "TEST": str(os.getpid()), "MODEL": str(self.folder / "model"), "LOG": str(self.log)} | env
            script = subprocess.Popen(["bash", self.folder / "update-take.sh"], env=environment, text=True, stdin=subprocess.DEVNULL,
                                      stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
            self.run.start()
            if after_ready is not None:
                self.waits_for("facts", "ready")
            try:
                self.said, _ = script.communicate(timeout=PATIENCE if after_ready is None else after_ready)
            except subprocess.TimeoutExpired:
                # With everything that it has started: they have its output too, and would keep us waiting for its end.
                os.killpg(script.pid, signal.SIGKILL)
                raise AssertionError(f"it did not end: {script.communicate()[0][-2000:]}") from None
            self.code, self.does = script.returncode, self.log.read_text().splitlines()
            self.filmed = (self.facts / "filmed").read_text().strip()
            takes = self.folder / "stage/run.x/takes"
            self.takes = sorted(one.name for one in takes.iterdir()) if takes.exists() else []
        finally:
            # First the thread, then the folder that it writes into.
            self.over.set()
            if self.run.ident:
                self.run.join()
            shutil.rmtree(self.folder, ignore_errors=True)

    def runs(self, run):
        try:
            run(self)
        except Over:
            pass

    def tells(self, name, text=""):
        (self.facts / f"{name}.tmp").write_text(text)
        (self.facts / f"{name}.tmp").rename(self.facts / name)

    def waits(self, comes):
        end = time.monotonic() + PATIENCE
        while not comes() and time.monotonic() < end:
            if self.over.wait(0.01):
                raise Over

    def waits_for(self, *path):
        self.waits(self.folder.joinpath(*path).exists)

    def pressed(self):
        return [line.removeprefix("press ") for line in self.does if line.startswith("press ")]


def together(*takes):
    """Each has its own folder, so they can run side by side. The first that fails says so here."""
    with ThreadPoolExecutor(len(takes)) as pool:
        return [one.result() for one in [pool.submit(take) for take in takes]]


def whole(take, asks="missed-deadlines put-away", facts=FACTS, keeps="parent-2"):
    take.tells("run.json", json.dumps(facts))
    take.waits_for("facts", "ready")
    take.tells("begin")
    take.waits_for("model", "begun")
    take.tells("asks", asks)
    # The run says it when each question has its answer.
    answered = take.folder / "model/answered"
    take.waits(lambda: answered.exists() and answered.read_text() == asks)
    take.tells("switched", keeps)


def button(line):
    """`one0 ...value="pupil-3"` as `one0 pupil-3`, and so on: who presses what."""
    name, selector = line.split(" ", 1)
    for sign, short in (("button.more", "More"), ("Open again", "Open again"), ("#release", "release"), ("/updates/begin", "Begin"), ("/updates/fine", "yes"),
                        ("/updates/have-read", "has read"),
                        ('a[href="/updates"]', "back to the update")):
        if sign in selector:
            return f"{name} {short}"
    if selector.startswith("app:"):
        return f"{name} opens {selector.split(chr(34))[-2]}"
    return f"{name} {re.findall(r'(?:value="|version=)([^"]+)', selector)[-1]}"


class TheTake(unittest.TestCase):
    AGAIN = [f"one{i} {what}" for i in range(4) for what in ("More", "Open again")]

    def test_a_whole_take_presses_everything_in_its_order_and_says_that_it_is_complete(self):
        take = Take(whole)
        self.assertEqual((take.code, take.filmed), (0, "complete"), take.said)
        self.assertEqual([button(line) for line in take.pressed()], [
            "owner teacher-2", "one0 pupil-3", "one1 teacher-1", "one2 parent-2", "one3 teacher-2", "owner release", "owner Begin",
            # The pages that people have open are loaded again before the first yes, not after it.
            *self.AGAIN, "owner missed-deadlines", "owner yes", "owner put-away", "owner yes", *self.AGAIN[:4], "one1 opens Missed deadlines", *self.AGAIN[4:6], "one2 opens This week", *self.AGAIN[6:]])
        self.assertEqual(take.takes, ["update.mp4", "update.notes.txt", "update.run.json"])
        self.assertIn("type release-2", take.does)
        # Everybody is signed in before the film, and the windows are closed before the run hears of the end.
        film = take.does.index("take update")
        self.assertEqual(sum(line.startswith("press ") for line in take.does[:film]), 5)
        self.assertIn("stage_down", take.does[film:])

    def test_the_film_begins_with_twelve_seconds_in_which_nothing_moves(self):
        take = Take(whole)
        self.assertEqual((take.code, take.filmed), (0, "complete"), take.said)
        # Everybody is signed in, the film runs, and the run has not heard "ready" yet: it does nothing until then.
        self.assertEqual(take.does.count("before ready: sleep 12"), 1, take.does)
        film, quiet = take.does.index("take update"), take.does.index("before ready: sleep 12")
        moves = [i for i, line in enumerate(take.does) if line.startswith(("press ", "scroll ", "type ", "size ", "up ", "win "))]
        self.assertLess(film, quiet)
        self.assertEqual([take.does[i] for i in moves if film < i < quiet], [])
        self.assertEqual(take.does[min(i for i in moves if i > quiet)], "press owner #release")

    def test_the_screen_says_who_moves_the_pointer_and_what_stands_in_for_virtax(self):
        # At the top, because a note takes its place from the strip's line, and on virtax that is about 100 letters long.
        title = "back title=The update: the owner and four people. A script moves the pointer and presses the owner's buttons"
        on_virtax = {key: value for key, value in FACTS.items() if key != "stands_in"}
        takes = together(lambda: Take(whole), lambda: Take(lambda take: whole(take, facts=on_virtax)))
        for take, note, strips in zip(takes, ("&note=REHEARSAL without virtax", "&note="), (0, 1)):
            with self.subTest(note):
                self.assertEqual(take.code, 0, take.said)
                self.assertEqual([line for line in take.does if line.startswith("back ")], [title + note])
                self.assertEqual(sum(line.startswith("strip ") and line.endswith("/work golden2-x") for line in take.does), strips)

    def test_an_answer_that_our_page_did_not_take_is_given_again(self):
        take = Take(lambda take: whole(take, asks="put-away"), BUSY="1", LATE="1")
        self.assertEqual((take.code, take.filmed), (0, "complete"), take.said)
        self.assertEqual([button(line) for line in take.pressed()].count("owner yes"), 2)

    def test_the_yes_to_something_that_could_not_be_shown_is_pressed_too(self):
        # Of put-away's page only this button is there. The other wish has the usual one.
        take = Take(whole, UNSEEN="put-away")
        self.assertEqual((take.code, take.filmed), (0, "complete"), take.said)
        self.assertEqual([button(line) for line in take.pressed()].count("owner yes"), 2)

    def test_the_list_of_what_nobody_saw_is_read_once_for_all_its_wishes_and_the_take_names_them(self):
        asks = "handed-in put-away this-week"
        def answered(take):
            take.tells("run.json", json.dumps(FACTS))
            take.waits_for("facts", "ready")
            take.tells("begin")
            take.waits_for("model", "begun")
            take.tells("asks", asks)
            said = take.folder / "model/answered"
            take.waits(lambda: said.exists() and sorted(said.read_text().split()) == asks.split())
            take.tells("switched")
        once, busy = together(*(lambda env=env: Take(answered, TO_READ="handed-in this-week", **env) for env in ({}, {"BUSY": "1"})))
        for take, presses in ((once, 1), (busy, 2)):
            with self.subTest(presses):
                self.assertEqual((take.code, take.filmed), (0, "complete"), take.said)
                owner = [button(line) for line in take.pressed() if line.startswith("owner ")][3:]
                self.assertEqual(owner, [*["owner has read", "owner back to the update"][:presses], *["owner has read"][:presses - 1], "owner put-away", "owner yes"])
                self.assertEqual(take.said.count('THE OWNER IS ASKED TO READ what nobody saw with live data, and presses "I have read this": handed-in this-week'), presses, take.said)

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
        self.assertFalse(take.run.is_alive(), "its run still waits, and would write into a folder that is gone")
        self.assertNotIn("owner Begin", [button(line) for line in take.pressed()])

    def test_an_update_without_a_question_is_filmed_to_its_end(self):
        def other(take):
            take.tells("run.json", json.dumps(FACTS))
            take.waits_for("facts", "ready")
            take.tells("begin")
            take.waits_for("model", "begun")
            # The run says nothing about questions, because there was none.
            take.tells("switched")
        self.assertEqual(Take(other).filmed, "complete")

    def test_the_owner_sees_the_question_and_then_the_two_pages_in_a_high_window_before_each_yes(self):
        take = Take(whole, QUESTION_SECONDS="31", READ_SECONDS="51")
        self.assertEqual(take.code, 0, take.said)
        what = [line for line in take.does if line.startswith(("size ", "scroll ", "sleep 31", "sleep 51")) or "/updates/fine" in line]
        fine = 'form[action^="/updates/fine"]'
        # What is asked is above the pages, so it stays a moment before they are scrolled to.
        one = ["sleep 31", "scroll owner .pair", "sleep 51", f"scroll owner {fine}", f"press owner {fine} button"]
        # And low again before the switch, which belongs to the four windows below.
        self.assertEqual(what, ["size 1920 920", *one, *one, "size 1920 360"])

    def test_after_the_switch_the_four_windows_go_up_before_anybody_opens_the_app(self):
        take = Take(whole)
        self.assertEqual(take.code, 0, take.said)
        up = [line for line in take.does if line.startswith("up ")]
        self.assertEqual(up, [f"up {i * 480} 96 480 920" for i in range(4)])
        last_yes = max(i for i, line in enumerate(take.does) if "/updates/fine" in line and line.startswith("press "))
        first_again = next(i for i, line in enumerate(take.does) if i > last_yes and line.startswith("press one"))
        self.assertTrue(last_yes < take.does.index(up[0]) and take.does.index(up[3]) < first_again, take.does)

    def test_the_owners_window_stays_while_its_update_is_not_over(self):
        take = Take(whole, STILL_GOES_ON="1", PAGE_SECONDS="5")
        self.assertEqual(take.code, 1, take.said)
        self.assertIn("not in time: shows owner form", take.filmed)
        self.assertEqual([line for line in take.does if line.startswith("up ")], [])

    def test_a_menu_entry_that_does_not_open_its_page_is_a_failed_take_after_one_press(self):
        # The menu and the heading are looked at each on its own: with one of them right, the other still ends the take.
        some = (({"NO_ENTRY": "1"}, 0, "a:text-is"), ({"WRONG": "menu"}, 1, "aria-current"), ({"WRONG": "heading"}, 1, "app:h1"))
        takes = together(*(lambda why=why: Take(whole, PAGE_SECONDS="5", **why) for why, _, _ in some))
        for take, (why, presses, missing) in zip(takes, some):
            with self.subTest(why):
                self.assertEqual(take.code, 1, take.said)
                self.assertRegex(take.filmed, "window 1 opens .Missed deadlines. in the menu of the app: not in time")
                self.assertIn(missing, take.filmed)
                self.assertEqual(sum(button(line) == "one1 opens Missed deadlines" for line in take.pressed()), presses)

    def test_a_page_of_ours_in_the_place_of_the_app_is_opened_again(self):
        take = Take(whole, OURS="one1", AGAIN_SECONDS="0")
        self.assertEqual((take.code, take.filmed), (0, "complete"), take.said)
        self.assertEqual([button(line) for line in take.pressed()].count("one1 Open again"), 3)

    def test_a_window_that_never_shows_the_app_after_the_switch_is_no_complete_film(self):
        take = Take(whole, OURS="one1", OURS_TIMES="9", AGAIN_SECONDS="0")
        self.assertEqual(take.code, 1, take.said)
        self.assertIn("one1 does not show the new release", take.filmed)

    def test_whoever_keeps_the_old_version_has_to_show_the_old_release_and_the_others_the_new_one(self):
        some = ("", "pupil-3 parent-2", "unknown")
        takes = together(*(lambda keeps=keeps: Take(lambda take: whole(take, keeps=keeps)) for keeps in some))
        self.assertEqual([take.filmed for take in takes[:2]], ["complete", "complete"])
        self.assertIn("the database did not say who keeps the old version", takes[2].filmed)

    def test_nothing_is_pressed_any_more_when_the_run_goes_on_without_the_pointer(self):
        def lost(take):
            take.tells("run.json", json.dumps(FACTS))
            take.waits_for("facts", "ready")
            take.tells("lost", "the take is too slow")
            take.tells("begin")
        take = Take(lost)
        self.assertEqual(take.code, 1, take.said)
        self.assertIn("the run goes on without us: the take is too slow", take.filmed)
        self.assertNotIn("owner Begin", [button(line) for line in take.pressed()])

    def test_a_take_that_does_not_end_is_a_failed_test_and_not_one_that_hangs(self):
        with self.assertRaisesRegex(AssertionError, "it did not end"):
            # The film runs then, so there are children that have its output.
            Take(lambda take: take.tells("run.json", json.dumps(FACTS)), after_ready=0.1)

    def test_a_take_ends_when_its_test_is_killed(self):
        begins = "import json, test_update_take as t; t.Take(lambda take: take.tells('run.json', json.dumps(t.FACTS)))"
        with tempfile.TemporaryDirectory(prefix="killed-") as folder:
            test = subprocess.Popen([sys.executable, "-c", begins], cwd=HERE, env=os.environ | {"TMPDIR": folder, "PYTHONDONTWRITEBYTECODE": "1"})
            said = lambda name: self.until(lambda: list(pathlib.Path(folder).glob(f"take-*/facts/{name}")))
            self.assertTrue(said("ready"))
            test.kill()
            test.wait()
            self.assertTrue(said("filmed"), "the take lives on")

    def until(self, asks):
        end = time.monotonic() + PATIENCE
        while not (answer := asks()) and time.monotonic() < end:
            time.sleep(0.01)
        return answer

    def test_without_its_run_it_gives_up_after_its_limit(self):
        take = Take(lambda take: None, RUN_SECONDS="0")
        self.assertEqual((take.code, take.does), (1, ["stage_down"]))
        self.assertIn("not in time: told run.json", take.filmed)


if __name__ == "__main__":
    unittest.main()
