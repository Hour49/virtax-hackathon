#!/usr/bin/env python3
"""The rules of then-shared.sh, for a change that others use, each in a machine of their own (spec 13):
`python3 evidence/golden-1/test_then_shared.py`.

A world is what the script finds at each of the seven moments that the people name, and at the end: the ledger, the live database, virtax, the files
in the machines, and what the people saw. In the right one nothing may be red. In every other world here one thing is wrong, and exactly the rule that it
breaks has to be red. The worlds are invented: this says nothing about virtax or `control`.

    rule 0  all moments were asked                          rule 4  the machine is never shared
    rule 1  only the author's role                          rule 5  it is the same version, and nothing is built again
    rule 2  three people say yes, each to something else    rule 6  the owner's no
    rule 3  the owner reads what runs                       rule 7  to each their own: nobody else changes, and no data of the other
"""
import copy
import hashlib
import json
import os
import re
import sqlite3
import subprocess
import tempfile
import unittest
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORDS = "Show me one page with everything for this week."
AUTHOR, JOINS, OWNER, TEACHER, PUPIL = "parent-1", "parent-2", "teacher-2", "teacher-1", "pupil-3"
MOMENTS = ("before", "offered", "read", "opened", "tries", "joined", "taken-back", "goes-back")
# How many checks of each rule there are in a run in which every moment came.
CHECKS = {0: 1, 1: 6, 2: 9, 3: 3, 4: 6, 5: 5, 6: 5, 7: 6}
WITHOUT_VIRTAX = {**CHECKS, 4: 3}  # its own list, and one machine at the other's door, twice
VERSION, OTHER = "a" * 32, "b" * 32
HASH, OTHER_HASH = "c" * 64, "d" * 64
POINT, OTHER_POINT = "pnt_clean", "pnt_other"
CODE = "<?php\n$handler = static fn () => 'This week';\n"
MENU = ("    'home' => 'home.php',\n", "    'home' => 'home.php',\n    'this-week' => 'this-week.php',\n")
CHANGE = [{"kind": "new", "file": "pages/this-week.php", "content": CODE},
          {"kind": "edit", "file": "public/index.php", "find": MENU[0], "replace": MENU[1]}]


def of(text):
    return hashlib.sha256(text.encode()).hexdigest()


FILES = {"pages/this-week.php": of(CODE), "public/index.php": of("with the new line")}
IN_THE_MACHINE = {**FILES, "lib/api.php": of("not changed")}

# What stands between the script and the outside. `now` is the moment, and each has its own files in $work/world.
STUBS = r"""
now=before
ask=1
at() { cat "$work/world/$1.$now" 2>/dev/null || cat "$work/world/$1"; }
look() { at ledger >"$work/ledger.json"; }
sql() {
    case $2 in
    *"WHERE person = '"*) local who=${2##*person = \'}; at access | awk -v who="${who%%\'*}" '$1 == who { print $2, $3, $4, $5 }' ;;
    *'FROM access ORDER BY person'*) at access | awk '{ print $1, $2, $4 }' ;;
    *) echo "nobody knows this question: $2" >&2; return 1 ;;
    esac
}
files_in() { cat "$work/world/files.$1"; }
of_virtax() { cat "$work/world/virtax.$1"; }
reaches() { grep -qxF "$1 $2" "$work/world/reaches" && echo answers || echo nothing; }
before=$(rows)
while IFS=' ' read -r moment said; do
    now=$moment
    [ "$moment" != offered ] || cp "$work/world/asked-before" "$SPENT"
    at_shared "$moment" "$said"
done <"$work/world/moments"
cp "$work/world/asked" "$SPENT"
shared_at_the_end "$work/live.ledger"
ends
"""


def page(text, status=200, html=None):
    return {"status": status, "text": text, "html": html or f"<main>{text}</main>"}


NOTHING_OFFERED = "Changes of others Right now there is no change of somebody else that you can use."
NO_SUCH_PAGE = "This page is not here"


def offers(field="f" * 64):
    text = f'Changes of others Use it too? An AI wrote this from their sentence. It sees what you see here. Iona Mără made this: "{WORDS}" Try it'
    return page(text, html=f'<main>{text}<input name="_form_id" value="{field}"><input name="version" value="{VERSION}"></main>')


def private(name, person, epoch, network, disk, version=VERSION, kind="private"):
    app = {"kind": kind, "person": person, "version": version, "epoch": epoch}
    if kind == "shared":
        app = {"kind": kind, "version": version}
    return {"id": name, "state": "running", "world": "live", "network": network, "disk": disk, "purpose": {"app": app}}


def asked(*prompts):
    lines = [{"spent_before_micro_dollars": 0}]
    for call, prompt in enumerate(prompts, 1):
        lines += [{"call": call, "prompt": prompt, "reserved": 1}, {"call": call, "cost": 1}]
    return "".join(json.dumps(line) + "\n" for line in lines)


class World:
    def __init__(self):
        nobody, closed = page(NOTHING_OFFERED), page(NO_SUCH_PAGE, 404)
        others = {who: copy.deepcopy(nobody) for who in (JOINS, TEACHER, PUPIL)}
        refused = {"this": {"status": 404, "text": NO_SUCH_PAGE}, "nobodys": {"status": 404, "text": NO_SUCH_PAGE}}
        self.said = {
            "before": {"others": others},
            "offered": {
                "question": page(f"Let others use it too? They will see your name and this sentence: Iona Mără {WORDS} Only people with the same role as you can use it"),
                "others": {JOINS: copy.deepcopy(nobody)},
                "owners_page": {who: copy.deepcopy(closed) for who in (AUTHOR, JOINS, TEACHER, PUPIL)}},
            "read": {
                "page": page(f'Changes for others Iona Mără "{WORDS}" It waits for somebody to read it. Open it Take it back'),
                "build": HASH, "boxes": 3, "boxes_above": 3, "scrolls": 0,
                "files": [{"file": "pages/this-week.php", "goes": None, "comes": CODE}, {"file": "public/index.php", "goes": MENU[0], "comes": MENU[1]}]},
            "opened": {
                "page": page(f'Changes for others Iona Mără "{WORDS}" It is open to others. Take it back'),
                "others": {JOINS: offers(), TEACHER: copy.deepcopy(nobody), PUPIL: copy.deepcopy(nobody)},
                "field": {"computed": "f" * 64, "on_the_page": "f" * 64},
                "made_up": {TEACHER: copy.deepcopy(refused), PUPIL: copy.deepcopy(refused)}},
            "tries": {},
            "joined": {
                "question": page(f"Keep this change? Iona Mără wished for: {WORDS} An AI wrote this from their sentence. It sees what you see here. "
                                 "From then on it can save and send in your name. You can go back at any time. Keep it"),
                "label": f"Iona Mără's change: {WORDS}",
                "pages": {AUTHOR: "This week Look at the sky Ana Mără: Not handed in", JOINS: "This week Look at the sky Élia Vânt: Not handed in"}},
            "taken-back": {
                "page": page(f'Changes for others Iona Mără "{WORDS}" It was taken back.'),
                "app": {"label": "The normal app", "text": "This change was taken back, so this is the normal app."},
                "list": page("Make a wish"),
                "made_up": {"try": {"status": 409, "text": "You said yes to this change before."}}},
            # They are on the normal app now, by the button in their list, so the made-up way back really asks for it.
            "goes-back": {
                "made_up": {"this": {"status": 404, "text": NO_SUCH_PAGE}, "nobodys": {"status": 404, "text": NO_SUCH_PAGE}},
                "app": {"label": "The normal app", "text": "Make a wish"}},
        }
        # person version epoch trial trial-epoch
        kept = {AUTHOR: (VERSION, 3, "-", 0)} | {who: ("main", 1, "-", 0) for who in (JOINS, PUPIL, TEACHER, OWNER)}
        tries, joined = kept | {JOINS: ("main", 1, VERSION, 2)}, kept | {JOINS: (VERSION, 3, "-", 0)}
        self.access = {moment: dict(kept) for moment in MOMENTS[:4]} | {"tries": tries, "joined": joined, "taken-back": dict(joined), "goes-back": joined | {JOINS: ("main", 4, "-", 0)}}
        iona, tried, cai = private("m-iona", AUTHOR, 3, "n-1", "d-1"), private("m-tried", JOINS, 2, "n-2", "d-2"), private("m-cai", JOINS, 3, "n-3", "d-3")
        main = {"id": "m-main", "state": "running", "world": "live", "network": "n-0", "disk": "d-0", "purpose": {"app": {"kind": "everyone", "release": "release-1"}}}
        self.machines = {moment: copy.deepcopy([main, iona]) for moment in MOMENTS[:4]}
        self.machines |= {"tries": copy.deepcopy([main, iona, tried]), "joined": copy.deepcopy([main, iona, tried, cai]), "taken-back": copy.deepcopy([main, iona, cai]), "goes-back": copy.deepcopy([main, iona])}
        self.build = {"hash": HASH, "clean_point": POINT, "change": copy.deepcopy(CHANGE), "files": dict(FILES)}
        self.builds = {}  # another one from this moment on
        self.files = {name: dict(IN_THE_MACHINE) for name in ("m-iona", "m-tried", "m-cai")}
        self.virtax = {"m-iona": "running n-1 d-1 10.0.1.2", "m-cai": "running n-3 d-3 10.0.3.2", "m-tried": "running n-2 d-2 10.0.2.2"}
        # Its own address too: only then is "nothing" at the other one a wall, and not a wrong port.
        self.reaches = {"m-iona doorman", "m-cai doorman", "m-tried doorman", "m-iona 10.0.1.2", "m-cai 10.0.3.2", "m-tried 10.0.2.2"}
        self.sharing, self.approvals = "private", 0
        self.open = {"family": VERSION, "wishes": [{"version": VERSION, "family": VERSION, "build": HASH, "author": AUTHOR}], "joined": [JOINS], "factory": None, "open": {
            "offered": 1, "approved": {"build": HASH, "by": OWNER, "at": 2}, "taken_back": {"by": OWNER, "at": 3}}}
        self.points = {"m-iona": POINT, "m-tried": POINT, "m-cai": POINT}
        self.wishes_built = 1
        self.asked_before = ["wish-code", "wish-cards"]
        self.asked = list(self.asked_before)
        self.unread = ()  # when nobody can read what the AI was asked: "asked-before", "asked"
        self.no_database = ()  # the moments at which the database gives no answer about who uses what

    def ledger(self, moment):
        build = self.builds.get(moment, self.build)
        version = {"id": VERSION, "author": AUTHOR, "family": VERSION, "parent": "main", "state": "accepted", "sharing": self.sharing, "words": WORDS, "build": build}
        return {"versions": [version], "machines": self.machines[moment], "operations": [], "updates": [], "standing": "Idle"}

    def writes_the_ledger(self, path):
        base = sqlite3.connect(path)
        for table in ("versions (place INTEGER PRIMARY KEY, id TEXT, state TEXT, sharing TEXT, rest TEXT)", "shared_wishes (place INTEGER PRIMARY KEY, family TEXT, rest TEXT)",
                      'approvals (place INTEGER PRIMARY KEY, build TEXT, "by" TEXT, at INTEGER, taken_back INTEGER, rest TEXT)',
                      "machines (place INTEGER PRIMARY KEY, id TEXT, state TEXT, operation TEXT, rest TEXT)",
                      "operations (place INTEGER PRIMARY KEY, id TEXT, kind TEXT, state TEXT, rest TEXT)"):
            base.execute(f"CREATE TABLE {table}")
        [version] = self.ledger("taken-back")["versions"]
        base.execute("INSERT INTO versions (id, state, sharing, rest) VALUES (?, 'accepted', ?, ?)", (VERSION, self.sharing, json.dumps(version)))
        if self.open:
            base.execute("INSERT INTO shared_wishes (family, rest) VALUES (?, ?)", (VERSION, json.dumps(self.open)))
        for number in range(self.approvals):
            base.execute('INSERT INTO approvals (build, "by", at, rest) VALUES (?, ?, 1, ?)', (f"{HASH}{number}", OWNER, "{}"))
        for number in range(self.wishes_built):
            base.execute("INSERT INTO operations (id, kind, state, rest) VALUES (?, 'build-wish', 'done', ?)",
                         (f"wish-{number}", json.dumps({"input": {"wish": {"author": AUTHOR, "version": VERSION}}, "steps": []})))
        for machine in {one["id"]: one for moment in MOMENTS for one in self.machines[moment] if one["id"] in self.points}.values():
            name, purpose = machine["id"], machine["purpose"]
            source = {"Point": self.points[name]}
            plan = [["network", "Network"], ["machine-disk", {"Disk": self.points[name]}],
                    ["machine", {"Machine": {"disk": "machine-disk", "memory_bytes": 1, "network": "network", "source": source}}],
                    ["machine-row", {"Register": {"machine": "machine", "network": "network", "purpose": purpose, "world": "live"}}]]
            steps = [{"name": "machine", "state": {"done": {"disk": machine["disk"], "machine": name}}}, {"name": "machine-row", "state": {"done": machine}}]
            base.execute("INSERT INTO operations (id, kind, state, rest) VALUES (?, 'fleet/fork', 'done', ?)", (f"fork-{name}", json.dumps({"input": {"plan": plan}, "steps": steps})))
        base.commit()
        base.close()

    def says(self, no_virtax=False):
        """(the rules that are red, how many checks each rule had, everything that it said)."""
        with tempfile.TemporaryDirectory(prefix="then-shared-") as folder:
            work = Path(folder)
            (work / "world").mkdir()
            files = {f"files.{name}": "".join(f"{its}  ./{path}\n" for path, its in sorted(has.items())) for name, has in self.files.items()}
            files |= {f"virtax.{name}": f"{line}\n" for name, line in self.virtax.items()}
            files |= {f"ledger.{moment}": json.dumps(self.ledger(moment)) for moment in MOMENTS}
            files |= {f"access.{moment}": "".join(f"{who} {' '.join(map(str, its))}\n" for who, its in sorted(self.access[moment].items())) for moment in MOMENTS if moment not in self.no_database}
            files["moments"] = "".join(f"{moment} {json.dumps(said, ensure_ascii=False)}\n" for moment, said in self.said.items())
            files |= {"reaches": "".join(f"{line}\n" for line in sorted(self.reaches)), "asked-before": asked(*self.asked_before), "asked": asked(*self.asked)}
            files |= {name: "no JSON\n" for name in self.unread}
            for name, text in files.items():
                (work / "world" / name).write_text(text, encoding="utf-8")
            (work / "spent.jsonl").write_text(asked(*self.asked_before), encoding="utf-8")
            # Both are there since the author's yes (behind.sh, `said_yes`).
            (work / f"build-{AUTHOR}").write_text(f"{VERSION} {HASH} {POINT}\n", encoding="utf-8")
            (work / f"used-{AUTHOR}").write_text(files["files.m-iona"], encoding="utf-8")
            self.writes_the_ledger(work / "live.ledger")
            sources = "".join(f'. "{file}"\n' for file in (ROOT / "infra/lib.sh", ROOT / "apps/control/tests/live-helpers.sh", HERE / "helpers.sh", HERE / "behind.sh", HERE / "then-shared.sh"))
            script = (f"set -euo pipefail\nwork={work} SPENT={work}/spent.jsonl RUN=run database=db-1 AUTHOR={AUTHOR} JOINS={JOINS} OWNER={OWNER} OTHER_ROLES='{TEACHER} {PUPIL}'\n"
                      f"NO_VIRTAX={'yes' if no_virtax else ''} PROMPTS='wish-okay wish-check wish-code wish-cards'\nWORDS=$1\n{sources}{STUBS}")
            done = subprocess.run(["bash", "-c", script, "bash", WORDS], capture_output=True, text=True, timeout=60)
        said = done.stdout + done.stderr
        counted = re.search(r"^(\d+) checks, (\d+) failed", said, re.M)
        assert counted, f"it did not get to its end:\n{said}"
        assert done.returncode == (0 if counted[2] == "0" else 1), said
        rules = Counter(int(rule) for rule in re.findall(r"^(?:    ok|FAILED)  rule (\d): ", said, re.M))
        assert sum(rules.values()) == int(counted[1]), f"a check without a rule:\n{said}"
        return {int(rule) for rule in re.findall(r"^FAILED  rule (\d): ", said, re.M)}, dict(rules), said


class Rules(unittest.TestCase):
    """A test says what each of its worlds has to give, and the end of the test compares, so the worlds run side by side."""

    @classmethod
    def setUpClass(cls):
        cls.pool = ThreadPoolExecutor(min(8, os.cpu_count() or 1))
        cls.addClassCleanup(cls.pool.shutdown)

    def setUp(self):
        self.asked = []

    def gives(self, world, red, checks=CHECKS, no_virtax=False, **name):
        self.asked.append((self.pool.submit(copy.deepcopy(world).says, no_virtax), red, checks, name))

    def breaks(self, rule, changes):
        """Each change makes one world wrong, and only this rule may be red there."""
        for name, change in changes.items():
            world = World()
            change(world)
            self.gives(world, {rule}, name=name)

    def tearDown(self):
        self.assertTrue(self.asked, "this test has asked nothing")
        for number, (answer, red, checks, name) in enumerate(self.asked, 1):
            with self.subTest(world=number, **name):
                got, rules, said = answer.result()
                self.assertEqual(got, red, said)
                if checks:
                    self.assertEqual(rules, checks, said)

    def test_in_the_right_world_nothing_is_red(self):
        self.gives(World(), set())

    def test_without_virtax_three_checks_are_not_asked_and_it_says_so(self):
        world = World()
        world.virtax, world.reaches = {name: "" for name in world.virtax}, set()
        self.gives(world, set(), WITHOUT_VIRTAX, no_virtax=True)
        self.assertIn("            not asked without virtax: 3 checks\n", world.says(no_virtax=True)[2])

    def test_rule_0_a_moment_never_came(self):
        for moment in MOMENTS:
            world = World()
            del world.said[moment]
            got, _, said = world.says()
            with self.subTest(moment=moment):
                self.assertIn(0, got, said)
        self.gives(World(), set())

    def test_rule_1_only_the_authors_role(self):
        def gets_in(who, answer):
            return lambda world: world.said["opened"]["made_up"][who].update(this=answer)

        def has_a_machine(world):
            for moment in MOMENTS[3:]:
                world.machines[moment].append(private("m-mira", TEACHER, 2, "n-9", "d-9"))

        def tries(world):
            world.access["opened"][TEACHER] = ("main", 1, VERSION, 2)

        self.breaks(1, {
            "the teacher is offered it": lambda world: world.said["opened"]["others"].update({TEACHER: offers()}),
            "the pupil is offered it": lambda world: world.said["opened"]["others"].update({PUPIL: offers()}),
            "only the ID is on the teacher's page": lambda world: world.said["opened"]["others"].update({TEACHER: page(NOTHING_OFFERED, html=f"<main><i hidden>{VERSION}</i></main>")}),
            "the teacher's page is an error, so it shows nothing": lambda world: world.said["opened"]["others"].update({TEACHER: page("This page could not be shown", 502)}),
            "the teacher's request works": gets_in(TEACHER, {"status": 303, "text": ""}),
            "the pupil's request works": gets_in(PUPIL, {"status": 303, "text": ""}),
            "the teacher learns that it is there": gets_in(TEACHER, {"status": 404, "text": "This change is for parents only"}),
            "the teacher gets our form check, so nobody has asked the rule": lambda world: world.said["opened"]["made_up"].update(
                {TEACHER: {which: {"status": 403, "text": "This is not allowed"} for which in ("this", "nobodys")}}),
            "the field that we compute is not the one on the page": lambda world: world.said["opened"]["field"].update(computed="0" * 64),
            "there is no field on the page, and we computed none": lambda world: world.said["opened"].update(field={"computed": "", "on_the_page": ""}),
            "a request began a trial": tries,
        })
        world = World()
        has_a_machine(world)
        got, _, said = world.says()
        self.assertIn(1, got, said)

    def test_rule_2_three_people_say_yes(self):
        def in_the_ledger(**change):
            return lambda world: world.open["open"].update(change)

        def nobody_asks(world):
            world.said["offered"]["question"] = page(f"Let others use it too? {WORDS}")

        def a_row_moves(world):
            world.access["offered"][JOINS] = ("main", 1, VERSION, 2)

        self.breaks(2, {
            "it is offered before the author's yes": lambda world: world.said["before"]["others"].update({JOINS: offers()}),
            "to a teacher too, before the author's yes": lambda world: world.said["before"]["others"].update({TEACHER: offers()}),
            "the author does not read that others see their name": nobody_asks,
            "the author does not read their sentence": lambda world: world.said["offered"].update(question=page("They will see your name and this sentence: Iona Mără")),
            "the author's yes changes somebody's row": a_row_moves,
            "it is offered before the owner's yes": lambda world: world.said["offered"]["others"].update({JOINS: offers()}),
            "the page before the owner's yes is an error, so it shows nothing": lambda world: world.said["offered"]["others"].update({JOINS: page("One moment", 503)}),
            "the author sees the owner's page": lambda world: world.said["offered"]["owners_page"].update({AUTHOR: page("Changes for others")}),
            "a teacher who is no owner sees it": lambda world: world.said["offered"]["owners_page"].update({TEACHER: page("Changes for others")}),
            "it is not open after the owner's yes": lambda world: world.said["opened"].update(page=page("It waits for somebody to read it.")),
            "it is not offered after both": lambda world: world.said["opened"]["others"].update({JOINS: page(NOTHING_OFFERED)}),
            "the offer does not say whose it is": lambda world: world.said["opened"]["others"].update({JOINS: page(f'Use it too? "{WORDS}" Try it')}),
            "whoever joins does not read what it can do then": lambda world: world.said["joined"].update(question=page(f"Keep this change? {WORDS} Keep it")),
            "our bar calls it their own": lambda world: world.said["joined"].update(label=f"Your version: {WORDS}"),
            "the ledger has no yes of the author": in_the_ledger(offered=None),
            "the ledger has no yes of the owner": in_the_ledger(approved=None),
            "the owner's yes is for another build": in_the_ledger(approved={"build": OTHER_HASH, "by": OWNER, "at": 2}),
            "the author said yes in the owner's place": in_the_ledger(approved={"build": HASH, "by": AUTHOR, "at": 2}),
            "whoever joined said yes in the owner's place": in_the_ledger(approved={"build": HASH, "by": JOINS, "at": 2}),
            "nobody has joined": lambda world: world.open.update(joined=[]),
            "a teacher has joined too": lambda world: world.open.update(joined=[JOINS, TEACHER]),
            "the ledger has nothing about sharing": lambda world: setattr(world, "open", None),
            "the owner's no is not in the ledger": in_the_ledger(taken_back=None),
        })

    def test_rule_3_the_owner_reads_what_runs(self):
        def read(**change):
            return lambda world: world.said["read"].update(change)

        def a_file(number, **change):
            return lambda world: world.said["read"]["files"][number].update(change)

        self.breaks(3, {
            "the second file is missing": lambda world: world.said["read"]["files"].pop(),
            "all files are missing": read(files=[]),
            "a file that nobody runs": lambda world: world.said["read"]["files"].append({"file": "lib/more.php", "goes": None, "comes": "<?php\n"}),
            "the end of a file is cut off": a_file(0, comes=CODE[:-5]),
            "the last line end is missing": a_file(0, comes=CODE[:-1]),
            "a no-break space reads as a blank": a_file(0, comes=CODE.replace(" = ", "\u00a0= ")),
            "what goes is not shown": a_file(1, goes=None),
            "what comes is another text": a_file(1, comes=MENU[0]),
            "the page names another build": read(build=OTHER_HASH),
            "the page names no build": read(build=""),
            "the button stands above the last box": read(boxes_above=2),
            "there is no box at all": read(boxes=0, boxes_above=0),
            "a box scrolls, so somebody can miss the rest": read(scrolls=1),
        })

    def test_rule_4_the_machine_is_never_shared(self):
        def one_for_both(world):
            for moment in ("joined", "taken-back"):
                world.machines[moment] = [one for one in world.machines[moment] if one["id"] != "m-cai"]

        def same(field, value):
            def change(world):
                for moment in ("joined", "taken-back"):
                    next(one for one in world.machines[moment] if one["id"] == "m-cai")[field] = value
                phase, network, disk, address = world.virtax["m-cai"].split()
                world.virtax["m-cai"] = " ".join((phase, value if field == "network" else network, value if field == "disk" else disk, address))
            return change

        def a_shared_one(world):
            world.machines["joined"].append(private("m-all", None, None, "n-8", "d-8", kind="shared"))

        self.breaks(4, {
            "both are on one network": same("network", "n-1"),
            "both have one disk": same("disk", "d-1"),
            "a shared machine is there": a_shared_one,
            "virtax has the second one on the network of the first": lambda world: world.virtax.update({"m-cai": "running n-1 d-3 10.0.1.3"}),
            "virtax has the second one on the disk of the first": lambda world: world.virtax.update({"m-cai": "running n-3 d-1 10.0.3.2"}),
            "virtax says that the second one does not run": lambda world: world.virtax.update({"m-cai": "stopped n-3 d-3 10.0.3.2"}),
            "virtax says nothing of the first one": lambda world: world.virtax.update({"m-iona": ""}),
            "the second one reaches the first": lambda world: world.reaches.add("m-cai 10.0.1.2"),
            "the first one reaches the second": lambda world: world.reaches.add("m-iona 10.0.3.2"),
            "the second one reaches nothing at all, so this shows nothing": lambda world: world.reaches.discard("m-cai doorman"),
            "the first one reaches nothing at all": lambda world: world.reaches.discard("m-iona doorman"),
            "the first one does not reach itself, so the port can be wrong": lambda world: world.reaches.discard("m-iona 10.0.1.2"),
            "the second one does not reach itself": lambda world: world.reaches.discard("m-cai 10.0.3.2"),
            "there is an approval for a shared machine": lambda world: setattr(world, "approvals", 1),
            "the version is shared": lambda world: setattr(world, "sharing", "shared"),
        })
        # Without a machine of their own nobody can say either which files they have.
        world = World()
        one_for_both(world)
        got, _, said = world.says()
        self.assertIn(4, got, said)

    def test_rule_5_it_is_the_same_version(self):
        def in_a_machine(name, change):
            return lambda world: world.files[name].update(change)

        def built_again(field, value):
            def change(world):
                world.builds = {moment: {**world.build, field: value} for moment in ("joined", "taken-back")}
            return change

        self.breaks(5, {
            "the trial has another file": in_a_machine("m-tried", {"pages/this-week.php": of("other")}),
            "their app has another file": in_a_machine("m-cai", {"pages/this-week.php": of("other")}),
            "a file that the change does not name is another one": in_a_machine("m-cai", {"lib/api.php": of("other")}),
            "their app has one file more": in_a_machine("m-cai", {"lib/more.php": of("more")}),
            "their app has no files": lambda world: world.files["m-cai"].clear(),
            "both have the same files, and they are not the tested ones": lambda world: [world.files[name].update({"pages/this-week.php": of("other")}) for name in ("m-iona", "m-cai")],
            "another clean point since the yes": built_again("clean_point", OTHER_POINT),
            "the second one comes from another point": lambda world: world.points.update({"m-cai": OTHER_POINT}),
            "the first one comes from another point": lambda world: world.points.update({"m-iona": OTHER_POINT}),
            "nobody knows where the second one comes from": lambda world: world.points.pop("m-cai"),
            "a second wish was built": lambda world: setattr(world, "wishes_built", 2),
            "the AI was asked after the author's yes": lambda world: world.asked.append("wish-code"),
            "nobody knows at either moment what the AI was asked, and two unknown numbers are not equal": lambda world: setattr(world, "unread", ("asked-before", "asked")),
            "nobody knows it at the author's yes": lambda world: setattr(world, "unread", ("asked-before",)),
            "nobody knows it at the end": lambda world: setattr(world, "unread", ("asked",)),
        })

    def test_rule_6_the_owners_no(self):
        def of_cai(**change):
            return lambda world: world.said["taken-back"]["app"].update(change)

        def comes_back(world):
            world.access["taken-back"][JOINS] = (VERSION, 3, VERSION, 4)

        def the_author_loses_it(world):
            world.access["taken-back"][AUTHOR] = ("main", 4, "-", 0)

        def way_back(status=None, row=None, label=None, **answers):
            def change(world):
                said = world.said["goes-back"]
                if status:
                    answers["this"] = {"status": status, "text": ""}
                said["made_up"].update(answers)
                if row:
                    world.access["goes-back"].update(row)
                if label:
                    said["app"].update(label=label)
            return change

        again, theirs = {JOINS: (VERSION, 5, "-", 0)}, f"Iona Mără's change: {WORDS}"
        form_check = {"status": 403, "text": "This is not allowed"}
        self.breaks(6, {
            "the way back is open": way_back(303, again, theirs),
            "the way back says yes, and the row has it again": way_back(303, again),
            "the way back says yes, and nothing else shows it": way_back(303),
            "our form check answers, so nobody has asked about the no": way_back(this=form_check, nobodys=form_check),
            "the answer says that the change is there": way_back(this={"status": 404, "text": "This change was taken back"}),
            "only the row has it again": way_back(row=again),
            "only our bar has it again": way_back(label=theirs),
            "the way back moved somebody else": way_back(row={PUPIL: (VERSION, 2, "-", 0)}),
            "they still have the change": of_cai(label=f"Iona Mără's change: {WORDS}", text=""),
            "they have the normal app, and nobody says why": of_cai(text=""),
            "they read why, and still have the change": of_cai(label=f"Iona Mără's change: {WORDS}"),
            "it is still in their list": lambda world: world.said["taken-back"].update({"list": page(f'Which app do you use? The normal app "{WORDS}" Use this')}),
            "only its ID is in their list": lambda world: world.said["taken-back"].update({"list": page("Which app do you use?", html=f'<main><input value="{VERSION}"></main>')}),
            "their list is an error, so it shows nothing": lambda world: world.said["taken-back"].update({"list": page("We can't show this page right now", 502)}),
            "they can try it again": lambda world: world.said["taken-back"]["made_up"].update({"try": {"status": 303, "text": ""}}),
            "a made-up request began another trial": comes_back,
            "the author loses it": the_author_loses_it,
        })
        # Two answers that are missing are not equal. Both checks that look back at the moment of the yes are red: the one after the no, and the one after the way back.
        world = World()
        world.no_database = ("joined", "taken-back")
        got, _, said = world.says()
        self.assertIn(6, got, said)
        self.assertEqual(len(re.findall(r"^FAILED  rule 6: ", said, re.M)), 2, said)

    def test_rule_7_to_each_their_own(self):
        def row(moment, who, *its):
            """From the yes on it stays so, or the owner's no would have changed it. Whoever joined goes to the normal app in the end."""
            after = {"joined": ("joined", "taken-back") if who == JOINS else ("joined", "taken-back", "goes-back")}.get(moment, (moment,))
            return lambda world: [world.access[one].update({who: its}) for one in after]

        self.breaks(7, {
            "the trial moved their own app": row("tries", JOINS, VERSION, 1, VERSION, 2),
            "the trial moved a pupil": row("tries", PUPIL, VERSION, 1, "-", 0),
            "the trial moved the author": row("tries", AUTHOR, "main", 3, "-", 0),
            "the yes moved a teacher": row("joined", TEACHER, VERSION, 1, "-", 0),
            "the yes ended nothing: a trial is still there": row("joined", JOINS, VERSION, 3, VERSION, 2),
            "the second parent sees a child of the first": lambda world: world.said["joined"]["pages"].update({JOINS: "This week Élia Vânt: Not handed in Ana Mără: Not handed in"}),
            "or the other child of the first": lambda world: world.said["joined"]["pages"].update({JOINS: "This week Élia Vânt: Not handed in Lina Mără: Not handed in"}),
            "the first parent sees the child of the second": lambda world: world.said["joined"]["pages"].update({AUTHOR: "This week Ana Mără: Not handed in Élia Vânt: Not handed in"}),
            "the second parent sees nobody, so it shows nothing": lambda world: world.said["joined"]["pages"].update({JOINS: "This week"}),
            "the first parent sees nobody, so it shows nothing": lambda world: world.said["joined"]["pages"].update({AUTHOR: "This week"}),
        })


class Answers(unittest.TestCase):
    """The output says which of the AI's answers were kept ones, whatever they were. It is no check."""

    def says(self, *prompts):
        world = World()
        world.asked_before = world.asked = list(prompts)
        return world.says()[2]

    def test_two_were_kept(self):
        self.assertIn("            the AI's answers: kept for wish-okay wish-check, asked anew for wish-code wish-cards\n", self.says("wish-code", "wish-cards"))

    def test_none_was_kept(self):
        prompts = "wish-okay", "wish-check", "wish-code", "wish-cards"
        self.assertIn("            the AI's answers: kept for none, asked anew for wish-okay wish-check wish-code wish-cards\n", self.says(*prompts))

    def test_all_were_kept(self):
        self.assertIn("            the AI's answers: kept for wish-okay wish-check wish-code wish-cards, asked anew for none\n", self.says())


if __name__ == "__main__":
    unittest.main()
