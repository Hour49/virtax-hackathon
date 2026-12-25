"""Tests demo/record/tree-take.sh on stand-ins: `python3 demo/record/test_tree_take.py`.

The script and pointer.sh are the real ones. The stage, the browsers and the run are stand-ins, so this says nothing about
what a real browser shows, and nothing about virtax or our rule.
"""
import json
import os
import pathlib
import shutil
import signal
import subprocess
import tempfile
import unittest

from test_update_take import HERE, LIB, together

MORE = r"""
win() { echo "win $1 $2 $3 $4 $5 ${8:-1.5}" >>"$LOG"; echo 7 >"$STAGE_RUN/win-$1.pid"; }
"""
# The tree has four leaves, and what it shows changes only with a load, as on the real page. BEFORE is what it shows first (awake
# asleep moving no-answer), and LOADS has the later ones: how many ms after the first, and what they show. A load comes
# after every tenth question about the owner's window since the click, and is not drawn yet for two questions. With LATE the first
# one of them comes while the pointer is on its way to the click.
NODE = r'''#!/usr/bin/env -S python3 -IS
import os, pathlib, sys, time
facts, last, clicked, asked, moves, since, drawn = pathlib.Path(os.environ["TAKE_FACTS"]), "", False, 0, 0, 0, 0
loads = [one.split(":") for one in os.environ.get("LOADS", "30000:1 3 0 0").split(";")]
tree, begun = os.environ.get("BEFORE", "0 4 0 0").split(), 0
born = {"owner": 1000.5, "cai": 1.0}
def log(text):
    with open(os.environ["LOG"], "a") as out: out.write(text + "\n")
def load():
    global tree, drawn
    if loads:
        later, shows = loads.pop(0)
        tree, drawn, born["owner"] = shows.split(), 2, begun + int(later)
def leaves(word):
    global drawn
    drawn -= 1
    if drawn >= 0: return 0
    names = ["awake", "asleep", "moving", "no-answer"]
    return sum(int(tree[i]) for i, name in enumerate(names) if f'="{name}"' in word or "=" not in word)
for line in sys.stdin:
    number, name, what, *words = line.rstrip("\n").split("\t")
    word, answer = " ".join(words), ""
    if clicked and name == "owner":
        since += 1
        if since % 10 == 0: load()
    if what == "where":
        last, answer = (name, word), "10 20"
        moves += "This week" in word
        if moves == 2 and os.environ.get("LATE"): load()
    elif what == "pressed":
        who, button = last
        ms = int(time.time() * 1000 - born["owner"])
        log(f"press {who} {button}" + (f" after {ms}" if "This week" in button else ""))
        clicked = clicked or "This week" in button
    elif what == "shows": answer = "yes"
    elif what == "count": answer = leaves(word)
    elif what == "goes": log(f"goes {name} {word}, asleep: {(facts / 'asleep').exists()}"); born[name] = begun = time.time() * 1000
    elif what == "born":
        asked += 1
        answer = born[name] + (30000 if asked > 1 and os.environ.get("TOO_LATE") else 0)
    print(number, "ok", answer, flush=True)
'''
RUN = {"public": "127.0.0.1:18180", "owner": "teacher-2", "cai": "parent-2", "work": "/work", "mark": "home-x", "output": "/results/home.txt"}


def take(sign="asleep", **env):
    """It films a run that writes `sign` as soon as it hears `ready`. The code, what it did, what the run heard, and what it said."""
    folder = pathlib.Path(tempfile.mkdtemp(prefix="tree-take-"))
    try:
        for name in ("bin", "stage", "facts"):
            (folder / name).mkdir()
        for name in ("tree-take.sh", "pointer.sh"):
            shutil.copy(HERE / name, folder)
        (folder / "lib.sh").write_text(LIB + MORE)
        (folder / "strip-live.sh").write_text("")
        (folder / "bin/node").write_text(NODE)
        (folder / "bin/node").chmod(0o755)
        (folder / "log").touch()
        facts = folder / "facts"
        (facts / "run.json").write_text(json.dumps(RUN))
        # The run has asked virtax, and says so in the log, so that the test can see what comes before and after.
        run = 'until [ -e "$0/ready" ]; do [ -d "$0" ] || exit; sleep 0.02; done; echo "the run says $1" >>"$2"; echo why >"$0/$1.tmp"; mv "$0/$1.tmp" "$0/$1"'
        helper = subprocess.Popen(["bash", "-c", run, facts, sign, folder / "log"])
        environment = os.environ | {
            "PATH": f"{folder / 'bin'}:{os.environ['PATH']}", "STAGE": str(folder / "stage"), "TAKE_FACTS": str(facts), "PLAYWRIGHT": "/nowhere",
            "PAGE_SECONDS": "3", "CLICK_AFTER": "0", "TEST": str(os.getpid()), "LOG": str(folder / "log"), "MODEL": str(folder)} | env
        script = subprocess.Popen(["bash", folder / "tree-take.sh"], env=environment, text=True, stdin=subprocess.DEVNULL,
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            said, _ = script.communicate(timeout=20)
        except subprocess.TimeoutExpired:
            os.killpg(script.pid, signal.SIGKILL)
            raise AssertionError(f"it did not end: {script.communicate()[0][-2000:]}") from None
        finally:
            helper.kill()
            helper.wait()
        does = (folder / "log").read_text().splitlines()
        return script.returncode, does, (facts / "filmed").read_text().strip(), sorted(one.name for one in facts.iterdir()), said
    finally:
        shutil.rmtree(folder, ignore_errors=True)


def clicks(does):
    return [line for line in does if line.startswith("press ") and "This week" in line]


class TheTake(unittest.TestCase):
    def test_nothing_is_asked_in_cais_name_from_ready_to_his_click_and_the_film_begins_with_everybody_asleep(self):
        code, does, filmed, facts, said = take()
        self.assertEqual((code, filmed), (0, "complete"), said)
        self.assertIn("clicked", facts)
        asleep, film = does.index("the run says asleep"), does.index("take tree")
        # Both have signed in before the run hears "ready", and Cai asks for his app once after it: with the click.
        self.assertEqual([line.split()[1] for line in does[:asleep] if line.startswith("press ")], ["owner", "cai"])
        after = [line for line in does[asleep:] if line.startswith(("press ", "goes "))]
        self.assertEqual(after[0], "goes owner http://manage.localhost:18180/map/tree?words, asleep: True")
        self.assertEqual(after[1:], clicks(does))
        self.assertEqual(len(clicks(does)), 1)
        self.assertLess(asleep, film)
        self.assertLess(film, does.index(clicks(does)[0]))

    def test_the_click_waits_for_its_time_after_the_tree_was_loaded(self):
        code, does, _, _, said = take(CLICK_AFTER="1")
        self.assertEqual(code, 0, said)
        self.assertGreaterEqual(int(clicks(does)[0].split()[-1]), 1000)

    def test_a_tree_that_does_not_show_everybody_asleep_is_not_filmed(self):
        some = ("1 3 0 0", "0 3 1 0", "0 3 0 1", "0 3 0 0", "0 0 0 0")
        for (code, does, filmed, facts, said), before in zip(together(*(lambda one=one: take(BEFORE=one) for one in some)), some):
            with self.subTest(before):
                self.assertEqual(code, 1, said)
                self.assertIn("the tree does not show that everybody sleeps", filmed)
                self.assertEqual((clicks(does), "take tree" in does, "clicked" in facts), ([], False, False))

    def test_the_film_is_complete_only_when_one_leaf_is_awake_and_the_others_sleep(self):
        some = ("0 4 0 0", "2 2 0 0", "1 2 0 1", "1 2 1 0")
        for (code, _, filmed, facts, said), after in zip(together(*(lambda one=one: take(LOADS=f"30000:{one}") for one in some)), some):
            with self.subTest(after):
                self.assertEqual(code, 1, said)
                self.assertIn("the first tree after the click does not show his leaf awake", filmed)
                self.assertIn("clicked", facts, "Cai has his page, so the run may go on")

    def test_a_leaf_that_sleeps_on_beside_cais_open_app_until_a_second_load_is_no_complete_film(self):
        awake = "1 3 0 0"
        some = {
            "the click came late": ({"LOADS": f"30000:0 4 0 0;60000:{awake}", "LATE": "1"}, "does not show his leaf awake"),
            "it woke slowly": ({"LOADS": f"30000:0 3 1 0;60000:{awake}"}, "does not show his leaf awake"),
            "his page took over a whole load": ({"LOADS": f"60000:{awake}"}, "loaded itself again more than once"),
        }
        takes = together(*(lambda env=env: take(**env) for env, _ in some.values()))
        for (code, _, filmed, _, said), (name, (_, why)) in zip(takes, some.items()):
            with self.subTest(name):
                self.assertEqual(code, 1, said)
                self.assertIn(why, filmed)

    def test_a_late_click_is_fine_if_the_tree_shows_the_leaf_awake_all_the_same(self):
        # The load came between the click and the first question after it.
        code, _, filmed, _, said = take(LOADS="30000:1 3 0 0", LATE="1")
        self.assertEqual((code, filmed), (0, "complete"), said)

    def test_a_tree_that_loads_itself_again_before_the_click_ends_the_take(self):
        code, does, filmed, _, said = take(TOO_LATE="1")
        self.assertEqual(code, 1, said)
        self.assertIn("the tree has loaded itself again before the click", filmed)
        self.assertEqual(clicks(does), [])

    def test_a_run_that_goes_on_without_the_take_ends_it_before_the_click(self):
        for (code, does, filmed, _, said), (sign, why) in zip(together(lambda: take("lost"), lambda: take("over")), (("lost", "the run goes on without us: why"), ("over", "the run has ended with why"))):
            with self.subTest(sign):
                self.assertEqual(code, 1, said)
                self.assertIn(why, filmed)
                self.assertEqual(clicks(does), [])

    def test_both_windows_end_where_the_subtitles_begin(self):
        _, does, _, _, said = take()
        windows = [line.split()[1:] for line in does if line.startswith("win ")]
        # Already at 125 % what the tree's signs mean is cut off (map-show in a real browser, 25 December 2026).
        self.assertEqual(windows, [["owner", "0", "96", "1440", "800", "1"], ["cai", "1440", "96", "480", "800", "1.5"]], said)

    def test_the_screen_says_in_one_line_that_a_script_moves_the_pointer(self):
        _, does, _, _, said = take()
        self.assertIn('It counts only if the run ends with "all checks passed"', said)
        title = [line for line in does if line.startswith("back ")]
        self.assertEqual(title, ["back title=The owner's tree and Cai's app. Nobody had clicked for some minutes, so every fork slept. A script moves the pointer"])
        self.assertLessEqual(len(title[0].removeprefix("back title=")), 118)


if __name__ == "__main__":
    unittest.main()
