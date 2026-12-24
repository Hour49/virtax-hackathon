#!/usr/bin/env python3
"""The six rules of then-update.sh, for a wish that goes through an update: `python3 evidence/golden-1/test_then_update.py`.

A world is what the script finds after an update: the ledger, the live database, virtax, the saves and what the people saw. There is a
right one for each way in which the update can end, and no rule may be red there. In every other world here one thing is
wrong, and exactly the rule that it breaks has to be red. The worlds are invented: this says nothing about virtax or `control`.
"""
import json
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
TESTS = ROOT / "apps/control/tests"
WORDS = "Show me one page with what my child still has to hand in."
MARKS = ["Still to hand in"]
OLD, NEW = "0" * 32, "1" * 32
OLD_WORDS = "The app was updated. You keep your old version for now, because {}."
MAIN_WORDS = ("The app was updated, and your version could not come along, because {}. This is the normal app. "
              "Your wish and everything you saved are kept.")
STUBS = r"""
LONGEST=45 CLEANS=0 RUN=run WORDS=$1 database=db-1 updater=updater ask=1 before_update=$(<"$work/rows-before") wished=$2 from_before=$2 machines_before='["m-trial"]'
sleep() { :; }
look() { :; }
others() { grep -v "^$1 " "$work/rows"; }
sql() {
    case "$2" in
    *'FROM release') cat "$work/release" ;;
    *"version <> 'main'"*) cat "$work/used" ;;
    *"FROM access"*) local who=${2##*= \'}; awk -v who="${who%\'}" '$1 == who { print $2 }' "$work/rows" ;;
    *'GROUP BY text') cat "$work/there-now" ;;
    *) cat "$work/most" ;;
    esac
}
things() { cat "$work/things"; }
live_database() { cat "$work/databases"; }
updater() { echo "50 65536"; }
"$3"
ends
"""
# What a world does: only the end, the whole second half with the owner and those who save, or people who are gone before the update.
WAYS = r"""
the_end() { after_the_update "$(<"$work/saw")"; }
whole_half() {
    LONGEST=2 PUBLIC=x OWNER=teacher-2
    ms() { local now=$(($(cat "$work/clock" 2>/dev/null || echo 0) + 5000)); echo "$now" >"$work/clock"; echo "$now"; }
    save_with() { :; }
    save_for() { :; }
    some_saves() { :; }
    stop_savers() { :; }
    updater() { case $1 in owner-begins) echo "begun: 200 Updates · Wishtree" ;; *) echo "50 65536" ;; esac; }
    the_update
    wished=$from_before
    the_end
}
gone_before() {
    UPDATE=yes
    exec {from}</dev/null
    true &
    people=$!
    hear_the_people
}
"""


def machine(name, purpose, world="live"):
    return {"id": name, "world": world, "purpose": purpose}


def private(name, person, version, epoch):
    return machine(name, {"app": {"kind": "private", "person": person, "version": version, "epoch": epoch}})


class World:
    def __init__(self, state="done", now=NEW, last=None, bar="The app was updated, and your version came along.", old_build=False, **update):
        found = {"own_check": "passed", "owner_checks": "passed", "comparison": "passed"}
        built = {"version": NEW, "how": "carried_over", "found": found, "records_of": {"parent-1": "passed"}, "owner": None}
        release = "release-2" if state == "done" else "release-1"
        self.update = {"state": state, "cleared_up": True, "why_stopped": None, "versions": {
            OLD: {"tries": {"number": 1, "last": last or {"built": built}}, "old_version": None, "last_failure": None}}, **update}
        self.versions = [{"id": OLD, "build": {} if old_build else None}, {"id": "refused", "build": None}]
        if now == NEW:
            self.versions.append({"id": NEW, "build": {}})
        self.machines = [machine("m-db", "database"), machine("m-app", {"app": {"kind": "everyone", "release": release}})]
        if now != "main":
            self.machines.append(private("m-own", "parent-1", now, 3))
        self.operations = []
        self.release = release
        self.rows_before = [f"{who} main -" for who in ("parent-2", "pupil-3", "teacher-1", "teacher-2")]
        self.rows = [f"parent-1 {now} -", *self.rows_before]
        self.saves = [f"1700000000001 1700000000002 save-pupil-2-{number} saved" for number in (1, 2)] + [
            "1700000000003 1700000000004 save-pupil-4-1 nothing"]
        self.there = ["save-pupil-2-1|1", "save-pupil-2-2|1"]
        self.most = "9|185"
        self.things = None
        self.databases = "db-1"
        self.standing = 'Over { update: UpdateId("u"), at: 1 }'
        its = {"label": f"Your version: {WORDS}", "seen": MARKS, "tried": MARKS, "open": True, "handed_in": False, "upcoming": state == "done" and now != OLD}
        plain = {"label": "The normal app", "seen": [], "tried": MARKS, "open": False, "handed_in": False, "upcoming": state == "done"}
        self.saw = {who: {"who": who, **plain, "bar": "The app was updated." if state == "done" else ""} for who in ("parent-2", "pupil-3", "teacher-1")}
        self.saw["parent-1"] = {"who": "parent-1", **(plain if now == "main" else its), "bar": bar}

    @property
    def built(self):
        return self.update["versions"][OLD]["tries"]["last"]["built"]

    def says(self, way="the_end"):
        """(the case, the numbers of the rules that are red, everything that it said)."""
        ledger = {"updates": [self.update] if self.update else [], "standing": self.standing, "versions": self.versions,
                  "machines": self.machines, "operations": self.operations}
        machines = len(self.machines)
        points = 2 + sum(one["build"] is not None for one in self.versions)
        with tempfile.TemporaryDirectory(prefix="then-update-") as work:
            for name, text in {
                "ledger.json": json.dumps(ledger), "saw": json.dumps(list(self.saw.values())), "release": self.release,
                "rows": "\n".join(self.rows), "rows-before": "\n".join(self.rows_before),
                "used": "\n".join(f"{who} {version} 3 - 0" for who, version, _ in map(str.split, self.rows) if version != "main"), "saves": "\n".join(self.saves),
                "there-now": "\n".join(self.there), "most": self.most, "databases": self.databases,
                "things": self.things or f"{machines} {machines} {machines} {points}",
            }.items():
                Path(work, name).write_text(text + "\n", encoding="utf-8")
            sources = "".join(f'. "{file}"\n' for file in (
                ROOT / "infra/lib.sh", TESTS / "live-helpers.sh", TESTS / "saves-helpers.sh", HERE / "helpers.sh", HERE / "behind.sh", HERE / "then-update.sh"))
            script = f'set -euo pipefail\nwork={work}\n{sources}{WAYS}{STUBS}'
            done = subprocess.run(["bash", "-c", script, "bash", WORDS, OLD, way], capture_output=True, text=True, timeout=60)
        said = done.stdout + done.stderr
        case = re.search(r"^== what became of the wish: (.*)$", said, re.M)
        red = {int(number) for number in re.findall(r"^FAILED  rule (\d)", said, re.M)}
        if "FAILED  no save was refused because" in said:
            red.add(2)
        counted = re.search(r"^(\d+) checks, (\d+) failed", said, re.M)
        assert counted, said
        assert done.returncode == (0 if counted[2] == "0" else 1), said
        return case and case[1], red, said


def candidate(comparison="passed", own="passed", how="carried_over", owner=None):
    found = {"own_check": own, "owner_checks": "passed", "comparison": comparison}
    return {"built": {"version": NEW, "how": how, "found": found, "records_of": {}, "owner": owner}}


NOT_WORKING, DIFFERENT, NOT_SURE = "it did not work in our tests", "a page of it looks different now", "we could not test it completely"
RIGHT = {
    "by itself": lambda: World(),
    "rebuilt by the AI": lambda: World(last=candidate("looks_different", how="rebuilt", owner={"by": "teacher-2", "is_fine": True})),
    "the old version is kept": lambda: World(now=OLD, old_build=True, last="not_usable", bar=OLD_WORDS.format("the new one did not work in our tests")),
    "the main app": lambda: World(now="main", old_build=True, last=candidate(own="failed"), bar=MAIN_WORDS.format(NOT_WORKING)),
    "the update stopped": lambda: World("stopped", now=OLD, old_build=True, bar="", why_stopped="the new release does not start"),
}


class Rules(unittest.TestCase):
    def only(self, rule, world):
        case, red, said = world.says()
        self.assertEqual(red, {rule}, said)
        return case

    def test_each_way_to_end_is_named_and_breaks_no_rule(self):
        for wanted, world in RIGHT.items():
            with self.subTest(wanted):
                case, red, said = world().says()
                self.assertEqual((case, red), (wanted, set()), said)

    def test_the_reason_in_our_bar_has_to_be_the_one_of_the_tests(self):
        for last, why in ((candidate(own="failed"), NOT_WORKING), ("not_usable", NOT_WORKING), ("running", NOT_SURE), (candidate("looks_different"), DIFFERENT),
                          (candidate("looks_different", owner={"by": "teacher-2", "is_fine": False}), DIFFERENT), (candidate("unsure"), NOT_SURE)):
            for said in (NOT_WORKING, DIFFERENT, NOT_SURE):
                with self.subTest(last=last, said=said):
                    world = World(now="main", old_build=True, last=last, bar=MAIN_WORDS.format(said))
                    case, red, text = world.says()
                    self.assertEqual((case, red), ("the main app", set() if said == why else {5}), text)

    def test_rule_1_somebody_else_is_on_another_version(self):
        for right in RIGHT.values():
            world = right()
            world.rows[2] = f"pupil-3 {NEW} -"
            self.only(1, world)
        for change in ({"label": f"Your version: {WORDS}"}, {"seen": MARKS}, {"label": None, "error": "no app"}):
            world = World()
            world.saw["parent-2"].update(change)
            self.only(1, world)
        world = RIGHT["the old version is kept"]()
        world.saw["teacher-1"]["upcoming"] = False  # so it is still release 1
        self.only(1, world)
        world = World()
        del world.saw["pupil-3"]
        self.only(1, world)
        world = World()
        world.rows, world.rows_before = world.rows[:1], []
        self.only(1, world)

    def test_rule_2_a_save_is_lost(self):
        for right in RIGHT.values():
            world = right()
            world.there.pop()
            self.only(2, world)
        for there in ([], ["save-pupil-2-1|1", "save-pupil-2-2|2"], ["save-pupil-2-1|1", "save-pupil-2-2|1", "save-pupil-4-1|1"]):
            world = World()
            world.there = there
            self.only(2, world)
        world = World()
        world.saves = []
        self.only(2, world)

    def test_rule_3_their_app_does_not_work(self):
        for case, change in (("by itself", {"seen": []}), ("by itself", {"seen": [], "tried": []}), ("the old version is kept", {"open": False}),
                             ("rebuilt by the AI", {"handed_in": True}), ("the update stopped", {"label": "The normal app"}),
                             ("the main app", {"seen": MARKS}), ("by itself", {"upcoming": False}), ("the old version is kept", {"upcoming": True}), ("the main app", {"upcoming": False}), ("by itself", {"label": None, "error": "waits too long for the app"})):
            with self.subTest(case, change=change):
                world = RIGHT[case]()
                world.saw["parent-1"].update(change)
                self.assertEqual(self.only(3, world), case)

    def test_rule_3_without_a_switch_they_are_on_the_version_from_before(self):
        for version in (NEW, "2" * 32):
            with self.subTest(version):
                world = RIGHT["the update stopped"]()
                world.rows[0] = f"parent-1 {version} -"
                world.machines[-1] = private("m-own", "parent-1", version, 3)
                self.assertEqual(self.only(3, world), "the update stopped")

    def test_rule_3_nobody_knows_the_version_that_they_have(self):
        world = World()
        world.rows[0] = f"parent-1 {'2' * 32} -"
        case, red, said = world.says()
        self.assertEqual(case, "nobody knows", said)
        self.assertTrue({3, 5} <= red, said)

    def test_rule_4_something_is_left(self):
        for name, change in {
            "a machine of a test": lambda world: world.machines.append(machine("m-test", {"app": {"kind": "everyone"}}, {"test": "w-1"})),
            "two databases": lambda world: world.machines.append(machine("m-old", "database")),
            "a machine for an older epoch": lambda world: world.machines.append(private("m-trial", "parent-1", OLD, 2)),
            "an operation": lambda world: world.operations.append({"id": "op", "kind": "copy"}),
            "a machine that the ledger does not know": lambda world: setattr(world, "things", "4 3 3 3"),
            "a disk": lambda world: setattr(world, "things", "3 4 3 3"),
            "a point": lambda world: setattr(world, "things", "3 3 3 4"),
            "no list": lambda world: setattr(world, "things", "3 3 3 no-answer"),
            "the main app of the old release": lambda world: world.machines.append(machine("m-old-app", {"app": {"kind": "everyone", "release": "release-1"}})),
            "two main apps": lambda world: world.machines.append(machine("m-app-2", {"app": {"kind": "everyone", "release": "release-2"}})),
            "a machine in which something is built": lambda world: world.machines.append(machine("m-build", {"workspace": {"from": "p"}})),
            "a machine of somebody who has no version": lambda world: world.machines.append(private("m-no", "parent-2", "refused", 3)),
            "a machine of a version that is shared": lambda world: world.machines.append(machine("m-all", {"app": {"kind": "shared", "version": NEW}})),
            "a second machine of their version": lambda world: world.machines.append(private("m-own-2", "parent-1", NEW, 3)),
            "the build and the point of the old version": lambda world: world.versions[0].update(build={}),
            "no main app": lambda world: world.machines.pop(1),
            "another database on virtax": lambda world: setattr(world, "databases", "db-1\ndb-2"),
        }.items():
            with self.subTest(name):
                world = World()
                change(world)
                self.only(4, world)

    def test_rule_4_what_an_update_leaves_that_gives_nobody_a_new_version(self):
        old_app = machine("m-old-app", {"app": {"kind": "everyone", "release": "release-1"}})
        new_app = machine("m-new-app", {"app": {"kind": "everyone", "release": "release-2"}})
        for case, app in (("the old version is kept", old_app), ("the main app", old_app), ("the update stopped", new_app)):
            with self.subTest(case, left="a main app"):
                world = RIGHT[case]()
                world.machines.append(app)
                self.assertEqual(self.only(4, world), case)
            with self.subTest(case, left="the build of the new version"):
                world = RIGHT[case]()
                world.versions.append({"id": NEW, "build": {}})
                self.assertEqual(self.only(4, world), case)
        world = RIGHT["the main app"]()
        world.machines.append(private("m-own", "parent-1", OLD, 2))
        self.only(4, world)
        # Its person can go back to it, so it has to be there.
        world = RIGHT["the main app"]()
        world.versions[0]["build"] = None
        self.only(4, world)

    def test_rule_4_without_a_switch_the_machine_of_the_trial_may_still_be_there(self):
        world = RIGHT["the update stopped"]()
        world.machines.append(private("m-trial", "parent-1", OLD, 2))
        self.assertEqual(world.says()[1], set())
        world.machines.append(private("m-of-the-update", "parent-1", OLD, 1))
        self.only(4, world)

    def test_rule_5_the_page_does_not_say_the_truth(self):
        said = [RIGHT[case]().saw["parent-1"]["bar"] for case in RIGHT if case != "rebuilt by the AI"]
        for case, right in RIGHT.items():
            for bar in {*said, "The app was updated."} - {right().saw["parent-1"]["bar"]}:
                with self.subTest(case, bar=bar):
                    world = right()
                    world.saw["parent-1"]["bar"] = bar
                    self.assertEqual(self.only(5, world), case)

    def test_rule_5_another_release_is_live(self):
        for case, release in (("by itself", "release-1"), ("the update stopped", "release-2")):
            world = RIGHT[case]()
            world.release = release
            self.assertEqual(self.only(5, world), case)

    def test_rule_5_our_bar_tells_somebody_else_of_a_version(self):
        for case, said in (("by itself", "The app was updated, and your version came along."), ("the update stopped", "The app was updated.")):
            world = RIGHT[case]()
            world.saw["parent-2"]["bar"] = said
            self.assertEqual(self.only(5, world), case)
        world = World()
        world.saw["teacher-1"]["bar"] = ""  # it says this once, and they opened the app before
        self.assertEqual(world.says()[1], set())

    def test_rule_6_an_update_that_did_not_begin_or_did_not_end_is_no_result(self):
        never_ends = World("migrated", now=OLD, old_build=True, last="running", bar="", cleared_up=False)
        never_ends.standing = "Working { since: 1 }"
        never_begins = World("migrated", now=OLD, old_build=True, bar="")
        never_begins.update, never_begins.standing = None, "Idle"
        for wanted, world in (("the update did not get to its end", never_ends), ("the update did not begin", never_begins)):
            for way in ("the_end", "whole_half"):
                with self.subTest(wanted, way=way):
                    case, red, said = world.says(way)
                    self.assertEqual((case, red), (wanted, {6}), said)

    def test_rule_6_the_whole_second_half_is_green_when_the_update_ends(self):
        for wanted, world in RIGHT.items():
            with self.subTest(wanted):
                case, red, said = world().says("whole_half")
                self.assertEqual((case, red), (wanted, set()), said)

    def test_rule_6_it_is_not_cleared_up_or_does_not_say_why_it_stopped(self):
        for case in RIGHT:
            world = RIGHT[case]()
            world.update["cleared_up"] = False
            self.assertEqual(self.only(6, world), case)
        for why in (None, ""):
            world = RIGHT["the update stopped"]()
            world.update["why_stopped"] = why
            self.only(6, world)

    def test_rule_6_the_people_are_gone_before_the_rules_were_checked(self):
        case, red, said = World().says("gone_before")
        self.assertEqual((case, red), (None, {6}), said)


class Kept(unittest.TestCase):
    def test_the_answered_saves_can_be_counted_again_from_what_is_kept(self):
        with tempfile.TemporaryDirectory(prefix="then-update-") as folder:
            work, kept = Path(folder, "work"), Path(folder, "kept")
            work.mkdir()
            kept.mkdir()
            script = f'set -euo pipefail\nwork={work}\n. "{HERE}/then-update.sh"\nkeep_the_raw "{kept}/wish-update-1"'
            files = {"saves": "saves.txt", "there": "saves-in-the-database.txt", "saw.json": "saw.json", "ledger.json": "ledger.json"}
            for count, name in enumerate(["", *files]):  # a run that is cut off has only some of them
                if name:
                    (work / name).write_text(f"{name} as it was\n", encoding="utf-8")
                subprocess.run(["bash", "-c", script], check=True, timeout=60)
                self.assertEqual({one.name: one.read_text(encoding="utf-8") for one in kept.iterdir()},
                                 {f"wish-update-1-{files[one]}": f"{one} as it was\n" for one in list(files)[:count]})
            script = script.replace(str(kept), f"{folder}/nowhere")
            self.assertNotEqual(subprocess.run(["bash", "-c", script], capture_output=True, timeout=60).returncode, 0)

    def test_the_live_run_keeps_them_at_each_end(self):
        clean = re.search(r"^clean\(\) \{\n(.*?)^\}", (HERE / "live.sh").read_text(encoding="utf-8"), re.M | re.S)[1]
        self.assertLess(clean.index("keep_the_raw"), clean.index('rm -r "${work:?}"'))


class People(unittest.TestCase):
    def test_those_who_save_last_long_enough_and_send_not_too_much(self):
        text = (HERE / "then-update.sh").read_text()
        longest = int(re.search(r"^LONGEST=\$\{LONGEST:-(\d+)\}", text, re.M)[1]) * 60
        groups = {(words[0], words[1]): words[2:] for words in
                  (line.replace('"$LONGEST"', str(longest // 60)).split() for line in re.findall(r"with_updater (save_(?:with|for) .+)$", text, re.M))}
        [(_, copy_pause), (_, minutes), (_, switch_pause)] = groups
        lasts = {}
        numbers = {}
        for (kind, first_word), rest in groups.items():
            first, last, *people = rest
            at_once = 1 if kind == "save_for" else int(people.pop(0))
            for person in people:
                numbers.setdefault(person, []).extend(range(int(first), int(last) + 1))
            pause = int(first_word) / 1000 if kind == "save_with" else longest / (int(last) - int(first) + 1)
            lasts[first_word] = (int(last) - int(first) + 1) * pause * (len(people) // at_once)
        # Making release 2 and the copy took under 20 s so far, the switch 13 s and the clearing up 10 s.
        self.assertGreaterEqual(lasts[copy_pause], 120)
        self.assertGreaterEqual(lasts[minutes], longest)
        self.assertGreaterEqual(lasts[switch_pause], 60)
        for person, used in numbers.items():
            self.assertEqual(len(used), len(set(used)), person)
            self.assertLessEqual(len(used), 48, person)  # 50 a day, and the invented school has at most 2 of anybody


if __name__ == "__main__":
    unittest.main()
