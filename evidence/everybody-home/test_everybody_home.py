"""Tests when "everybody goes home" is red, without a VM: `python3 evidence/everybody-home/test_everybody_home.py`.

live.sh, the helpers that it uses and infra/lib.sh are the real ones. vx, the VM, docker, cargo and our programs are
fakes that keep their state in a file. `date` and `sleep` are fakes too: only `sleep` moves the clock, so no limit here
depends on how busy this computer is. A machine sleeps when nobody has used it for SLEEPS seconds of that clock.

So this says nothing about virtax or about our rule: only that the script can't end green when somebody's machine did
not sleep, was replaced or woke for another person, when a save or a number is missing, or when it was cut off.
"""
import fcntl
import json
import os
import pathlib
import re
import shutil
import signal
import subprocess
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SCRIPT = "evidence/everybody-home/live.sh"
REAL = (SCRIPT, "infra/lib.sh", "apps/control/profiles/live.json",
        *(f"apps/control/tests/{one}.sh" for one in ("in-the-vm", "live-helpers", "saves-helpers")))
MOST_SECONDS = 120  # only for one that hangs. A run takes some seconds
FAKE = r'''
import fcntl, json, os, pathlib, signal, sys, time

FOLDER = pathlib.Path(os.environ["FOLDER"])
FAULT = os.environ.get("FAULT", "")
CUT = os.environ.get("CUT", "")
SLEEPS, EVERY = 40, 10
MIB = 1 << 20
KINDS = ("machine", "point", "disk", "network")


class State:
    """The state of all fakes. Only one of them has it at a time."""

    def __enter__(self):
        self.file = open(FOLDER / "state.json", "r+")
        fcntl.flock(self.file, fcntl.LOCK_EX)
        self.all = json.load(self.file)
        return self.all

    def __exit__(self, *_):
        self.file.seek(0)
        self.file.truncate()
        json.dump(self.all, self.file)
        self.file.close()


def forks(state):
    return {one["person"]: one for one in state["things"].values() if one.get("person")}


def add(state, name, kind, **more):
    state["things"][name] = {"id": name, "kind": kind, **more}


def uses(state, person):
    """Somebody opens a page: their machine starts or wakes."""
    if person not in PEOPLE:
        return
    one = forks(state).get(person)
    if one is None:
        state["forks"] += 1
        name = f"fork-{state['forks']}"
        add(state, name, "machine", person=person, phase="running", used=0)
        one = state["things"][name]
    one.update(phase="running", used=state["clock"])


PEOPLE = ("parent-1", "parent-2", "pupil-3", "teacher-1")


def time_goes_on(state):
    """What our rule and the faults do while nobody comes."""
    if FAULT == "sleeps too early" and state["visits"] == 4 and not state["night"]:
        forks(state)["pupil-3"].update(phase="hibernated")
    for person, one in forks(state).items():
        if one["phase"] != "running" or state["clock"] - one["used"] < SLEEPS or FAULT == "never sleeps" and person == "parent-2":
            continue
        state["night"] = True
        one["phase"] = "hibernated"
        if FAULT == "removed" and person == "pupil-3":
            del state["things"][one["id"]]


def wanted(one):
    return "running" if FAULT == "wakes in the night" and one.get("person") == "pupil-3" else one["phase"]


def cut_off():
    """As ctrl+c in a terminal: everybody in the group gets it."""
    signal.signal(signal.SIGINT, signal.SIG_IGN)
    os.killpg(os.getpgrp(), signal.SIGINT)


def vx(words):
    with State() as state:
        if words == ["version"]:
            print("vx 0.0.0, a fake")
        elif words[0] in KINDS and words[1] == "list":
            time_goes_on(state)
            if CUT and state["visits"] >= 4 and not state["cut"]:
                state["cut"] = 1
                cut_off()
            if state["night"] and FAULT == "no list":
                return 1
            if state["night"] and FAULT == "an empty list":
                return 0
            label = f"yours={state['mark']}.ledger"
            asked = words[words.index("--label") + 1] if "--label" in words else label
            there = [one for one in state["things"].values() if one["kind"] == words[0]] if asked == label else []
            print(json.dumps({words[0] + "s": [
                {"id": one["id"], "labels": {"yours": label.removeprefix("yours=")}}
                | ({"phase": one["phase"], "wanted": wanted(one)} if words[0] == "machine" else {}) for one in there]}))
        elif words[:2] == ["machine", "get"]:
            print(json.dumps({"id": words[2], "shape": {"memory": 512 * MIB if words[2] == "database" else 256 * MIB}}))
        elif words[:2] == ["machine", "exec"] and "FROM messages WHERE text LIKE" in words[-1]:
            saved = [line.split()[2] for line in (FOLDER / "saves").read_text().splitlines()]
            for text in saved[1:] if FAULT == "lost in the database" else saved:
                print(f"{text}|1")
        elif words[:2] == ["machine", "stop"]:
            if CUT == "twice" and state["cut"] == 1:
                state["cut"] = 2
                cut_off()
        elif words[0] in KINDS and words[1] == "remove":
            state["too_early"] |= state["desk"] == "runs"
            state["things"].pop(words[2], None)
        elif words[:3] == ["secret", "store", "create"]:
            sys.stdin.read()
            add(state, "a-store", "store")
            print('{"id": "a-store"}')
        elif words[:3] == ["secret", "store", "remove"]:
            del state["things"][words[3]]
        elif words[:2] == ["secret", "remove"]:
            pass
        elif words == ["cluster", "pool", "--json"]:
            volumes = [{"used": (3000 + 256 * state["night"]) * MIB}]
            if state["night"] and FAULT == "no storage":
                volumes = []
            if state["night"] and FAULT == "storage without a number":
                volumes.append({"used": None})
            print(json.dumps({"volumes": volumes}))
        else:
            print(f"the fake vx does not know: {words}", file=sys.stderr)
            return 64
    return 0


def look(_):
    """The memory of the server, as the script asks for it over ssh."""
    with State() as state:
        awake = sum(one["phase"] == "running" for one in forks(state).values())
        asleep = state["night"] and awake == 0
        held = {"abi": 2, "in_memory": (500 + 64 * (4 if FAULT == "it doesn't fall" else awake)) * MIB}
        available = str(5000000 - 65536 * awake)
        if FAULT == "no tool" or asleep and FAULT == "the tool fails":
            return 1
        if asleep and FAULT == "no number":
            del held["in_memory"]
        if asleep and FAULT == "a word for a number":
            held["in_memory"] = "much"
        if asleep and FAULT == "nothing available":
            available = ""
        print(f"8000000 {available} {json.dumps(held)}")
        if asleep and FAULT == "wakes by itself":
            uses(state, "parent-1")
    return 0


def first_database(words):
    with State() as state:
        state["mark"] = json.loads(pathlib.Path(words[0]).read_text())["virtax_mark"]
        for name, kind in (("app", "machine"), ("database", "machine"), ("a-disk", "disk"), ("a-network", "network"), ("a-point", "point")):
            add(state, name, kind, **({"phase": "running"} if kind == "machine" else {}))
    return 0


def control(_):
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
    print("ready", flush=True)
    while True:
        signal.pause()


def machines():
    with State() as state:
        rows = [{"id": "app", "purpose": {"app": {"kind": "everyone"}}, "state": "running"},
                {"id": "database", "purpose": "database", "state": "running"}]
        for person, one in forks(state).items():
            asleep = one["phase"] == "hibernated" and FAULT != "virtax did it by itself"
            rows.append({"id": one["id"], "purpose": {"app": {"kind": "private", "person": person, "epoch": 1}},
                         "state": "sleeping" if asleep else "running"})
            if FAULT == "two machines" and person == "parent-1":
                rows.append(rows[-1] | {"id": "fork-9"})
        return json.dumps(rows)


def golden(words):
    if words[0] == "saves":
        _, _, file, _, first, last, _, *people = words
        number = int(first)
        while FAULT == "nobody can save" and not os.path.exists(file + ".stop"):
            time.sleep(0.01)
        while not os.path.exists(file + ".stop") and number <= int(last):
            for person in people:
                with State() as state:
                    uses(state, person)
                line = f"1700000000000 1700000000001 save-{person}-{number} saved\n"
                for each in (pathlib.Path(file), FOLDER / "saves"):
                    with open(each, "a") as log:
                        log.write(line)
            number += 1
            time.sleep(0.02)
    elif words[0] == "puts-away":
        with State() as state:
            uses(state, "parent-1")
            state["away"] = words[3]
        print("put away")
    elif words[1] == "wishes":
        pass
    elif words[1] == "serves":
        with State() as state:
            state["desk"] = "runs"
        print("ready", flush=True)
        for line in sys.stdin:
            if line != "machines\n":
                return 64
            print(machines(), flush=True)
        # The real one lets the open pages end first.
        time.sleep(1)
        with State() as state:
            state["desk"] = "ended by itself"
    else:
        return 64
    return 0


def last_save(person):
    return [text for line in (FOLDER / "saves").read_text().splitlines() if (text := line.split()[2]).startswith(f"save-{person}-")][-1]


def home(words):
    if words == ["times"]:
        print(SLEEPS, EVERY)
        return 0
    _, _, person, how, text, _ = words
    with State() as state:
        state["visits"] += 1
        back = state["night"]
        if back and FAULT == "another machine" and person == "parent-1":
            del state["things"][forks(state)[person]["id"]]
        for one in PEOPLE if back and FAULT == "all wake" else (person,):
            uses(state, one)
        if person == "pupil-3" and FAULT == ("no save after" if back else "no save before"):
            print("the save is not there")
        elif how == "away":
            print("wish and save" if text == state["away"] == last_save("pupil-1") else "the message is there again")
        else:
            print("wish and save" if text == last_save({"parent-2": "pupil-3"}.get(person, person)) else "the save is not there")
    return 0


def clock(words):
    with State() as state:
        print(int(state["clock"] * 1000))
    return 0


def sleep(words):
    with State() as state:
        # With this fault the script waits for two minutes.
        state["clock"] += float(words[0]) * (100 if FAULT == "nobody can save" and state["desk"] == "runs" else 1)
    time.sleep(0.002)
    return 0


sys.exit({"vx": vx, "look": look, "first-database": first_database, "control": control, "golden": golden, "home": home,
          "clock": clock, "sleep": sleep}[sys.argv[1]](sys.argv[2:]))
'''
AS_FAKE = 'exec python3 -S "$FOLDER/fake.py" {} "$@"'
PROGRAMS = {
    "bin/vx": AS_FAKE.format("vx"),
    "bin/sleep": AS_FAKE.format("sleep"),
    "bin/date": '[ "$*" = +%s%3N ] || exec /usr/bin/date "$@"\n' + AS_FAKE.format("clock"),
    "bin/docker": "cat >/dev/null",
    "bin/curl": 'echo "docker-content-digest: sha256:0000"',
    "bin/cargo": '''[ "$1" != metadata ] || printf '{"target_directory": "%s"}' "$FOLDER/target"''',
    "target/debug/first-database": AS_FAKE.format("first-database"),
    "target/debug/control": AS_FAKE.format("control"),
    "target/debug/examples/golden-2-live": AS_FAKE.format("golden"),
    "target/debug/examples/everybody-home-live": AS_FAKE.format("home"),
    "target/x86_64-unknown-linux-gnu/release/doorman": "",
    "repo/releases/make": "",
    "repo/infra/vm.sh": '''case "$*" in
env) echo "export VIRTAX_API_KEY=a-key VIRTAX_REGISTRY=r:1 VIRTAX_REGISTRY_PUSH=p:1" ;;
"ssh uname -r") echo a-fake-kernel ;;
*virtax-module-look*) exec python3 -S "$FOLDER/fake.py" look ;;
"ssh bash -s -- "*) cat >/dev/null; echo ready ;;
"ssh bash -s") cat >/dev/null; echo removed ;;
*"cat >/dev/null") cat >/dev/null ;;
esac''',
}
START = {"clock": 1000.0, "things": {}, "forks": 0, "visits": 0, "night": False, "cut": 0, "mark": "nobody", "away": "", "desk": "", "too_early": False}


def git(root, *command):
    who = ("-c", "user.name=a test", "-c", "user.email=test@example.invalid")
    subprocess.run(["git", "-C", root, *who, *command], check=True, capture_output=True, env=os.environ | {"GIT_CONFIG_GLOBAL": "/dev/null"})


class Run:
    """One run in a copy of the repo that has only what the script needs."""

    def __init__(self, change=None, sign=None, **settings):
        with tempfile.TemporaryDirectory(prefix="everybody-home-") as name:
            folder = pathlib.Path(name)
            root = folder / "repo"
            for real in REAL:
                (root / real).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(ROOT / real, root / real)
            if change:
                file, before, after = change
                text = (root / file).read_text()
                if text.count(before) != 1:
                    raise AssertionError(f"not there exactly once in {file}: {before}")
                (root / file).write_text(text.replace(before, after))
            for program, text in PROGRAMS.items():
                (folder / program).parent.mkdir(parents=True, exist_ok=True)
                (folder / program).write_text(f"#!/usr/bin/env bash\n{text}\n")
                (folder / program).chmod(0o755)
            (folder / "fake.py").write_text(FAKE)
            (folder / "state.json").write_text(json.dumps(START))
            (folder / "tmp").mkdir()
            for command in (("init", "-q"), ("add", "."), ("commit", "-qm", "all")):
                git(root, *command)
            # With CI set, the script doesn't put its builds into a scope of systemd.
            env = {key: value for key, value in os.environ.items() if key not in ("RESULTS", "OUTPUT_IS_KEPT", "LIVE_RUN_HOLDER")}
            env |= {"PATH": f"{folder / 'bin'}:{os.environ['PATH']}", "FOLDER": name, "TMPDIR": str(folder / "tmp"), "CI": "yes",
                    "LIVE_RUN_SIGN": str(folder / "sign"), **settings}
            lock = None
            if sign is not None:
                text, held = sign
                (folder / "sign").write_text(text)
                if held:
                    lock = open(folder / "sign")
                    fcntl.flock(lock, fcntl.LOCK_EX)
            run = subprocess.Popen([root / SCRIPT], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                   text=True, env=env, start_new_session=True,
                                   # Whoever starts the tests in the background makes them deaf to ctrl+c.
                                   preexec_fn=lambda: signal.signal(signal.SIGINT, signal.SIG_DFL))
            try:
                self.said = run.communicate(timeout=MOST_SECONDS)[0]
            finally:
                try:
                    os.killpg(run.pid, signal.SIGKILL)
                    self.left_running = True
                except ProcessLookupError:
                    self.left_running = False
            self.code = run.returncode
            if lock:
                lock.close()
            state = json.loads((folder / "state.json").read_text())
            self.things, self.night, self.visits = sorted(state["things"]), state["night"], state["visits"]
            self.desk, self.too_early = state["desk"], state["too_early"]
            self.files = [str(one) for one in (folder / "tmp").iterdir()]
            self.stored = [one.read_text() for one in (root / "evidence/everybody-home").glob("results/*")]


GAP = ("apps/control/tests/in-the-vm.sh", "nothing_stops_the_cleanup() { trap",
       'nothing_stops_the_cleanup() { [ -n "${in_the_gap:-}" ] || { in_the_gap=yes; kill -INT "$BASHPID"; }; trap')
RUNS = {
    "good": {},
    **{fault: {"FAULT": fault} for fault in (
        "it doesn't fall", "never sleeps", "wakes in the night", "sleeps too early", "wakes by itself", "two machines",
        "removed", "another machine", "all wake", "virtax did it by itself", "nobody can save", "no save before",
        "no save after", "lost in the database", "no tool", "the tool fails", "no number", "a word for a number",
        "nothing available", "no storage", "storage without a number", "no list", "an empty list")},
    "with an AI": {"change": ("apps/control/profiles/live.json", '"ai": "off"', '"ai": "claude"')},
    "somebody has the computer": {"sign": ("a live run\nholder 12\n", True)},
    "another holder": {"sign": ("a live run\nholder 12\n", True), "LIVE_RUN_HOLDER": "1"},
    "our holder": {"sign": ("a live run\nholder 12\n", True), "LIVE_RUN_HOLDER": "12"},
    "an old sign": {"sign": ("a live run\nholder 12\n", False)},
    "an empty sign": {"sign": ("", True)},
    "ctrl+c": {"CUT": "once"},
    "ctrl+c twice": {"CUT": "twice"},
    "ctrl+c when the cleanup has begun": {"FAULT": "removed", "change": GAP},
}


class EverybodyHome(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with ThreadPoolExecutor(4) as pool:
            runs = {name: pool.submit(Run, **settings) for name, settings in RUNS.items()}
        cls.runs = {name: run.result() for name, run in runs.items()}

    def red(self, name, *words, code=1):
        run = self.runs[name]
        self.assertEqual(run.code, code, run.said)
        for one in words:
            self.assertIn(one, run.said)
        return run

    def green(self, name):
        run = self.runs[name]
        self.assertEqual(run.code, 0, run.said)
        self.assertNotIn("FAILED", run.said)
        self.assertIn("all checks passed, everything removed", run.said)
        return run

    def test_a_good_run_is_green_and_kept_with_every_value(self):
        run = self.green("good")
        self.assertEqual(run.visits, 8)
        self.assertEqual(len(run.stored), 1)
        text = run.stored[0]
        self.assertIn(f"command:  {SCRIPT}", text)
        self.assertTrue(text.endswith("ended with: 0\n"), text)
        for when, held, stored in (("all four are awake", 756, 3000), ("all four sleep", 500, 3256), ("all four are back", 756, 3256)):
            looks = re.findall(rf"^ +memory, {when}, look [1-5]: held (\d+), used (\d+), stored (\d+) bytes$", text, re.M)
            self.assertEqual(len(looks), 5, text)
            self.assertEqual({(int(one[0]) >> 20, int(one[2]) >> 20) for one in looks}, {(held, stored)})
        self.assertRegex(text, r"held by machines and points: 756 MiB awake, 500 asleep, 756 back\. It fell\b")
        self.assertIn("virtax's storage: 3000 MiB awake, 3256 asleep, 3256 back. It did not fall", text)

    def test_memory_that_does_not_fall_is_written_down_and_not_judged(self):
        run = self.green("it doesn't fall")
        self.assertRegex(run.said, r"held by machines and points: 756 MiB awake, 756 asleep, 756 back\. It did not fall")

    def test_everybody_has_to_sleep_by_our_rule(self):
        run = self.red("never sleeps", "not everybody sleeps in time", "parent-2=running")
        self.assertEqual(run.visits, 4)
        self.red("wakes in the night", "not everybody sleeps in time", "pupil-3=hibernated->running")
        self.red("removed", "a machine is gone", "pupil-3=gone")
        self.red("virtax did it by itself", "FAILED  our own records say so too")

    def test_the_memory_belongs_to_four_who_are_awake_or_asleep(self):
        self.red("sleeps too early", "FAILED  virtax's list, after that", "got 'parent-1=running parent-2=running pupil-3=hibernated")
        self.red("wakes by itself", "FAILED  virtax's list, after that", "got 'parent-1=running parent-2=hibernated pupil-3=hibernated")
        self.assertFalse(self.red("two machines", "FAILED  each of the four has one machine").night)

    def test_only_the_visitor_wakes_and_in_the_same_machine(self):
        self.red("another machine", "FAILED  after the visit of parent-1", "FAILED  everybody has the machine from before")
        self.red("all wake", "FAILED  after the visit of parent-1")

    def test_every_save_has_to_be_there(self):
        self.red("nobody can save", "not in time: saved_twice")
        self.assertFalse(self.red("no save before", "FAILED  pupil-3 finds their wish and their save").night, "it waited for nothing")
        self.assertTrue(self.red("no save after", "FAILED  pupil-3 finds their wish and their save, back again").night)
        self.red("lost in the database", "FAILED  at the end: each of")

    def test_a_missing_number_is_never_a_zero(self):
        self.assertEqual(self.red("no tool", "the memory can't be read").visits, 0)
        for name in ("the tool fails", "no number", "a word for a number", "nothing available", "no storage", "storage without a number"):
            with self.subTest(name):
                self.assertEqual(self.red(name, "FAILED  the memory was read five times, all four sleep").visits, 8)

    def test_a_missing_list_is_not_an_empty_one(self):
        for name in ("no list", "an empty list"):
            with self.subTest(name):
                self.red(name, "virtax gave no list")

    def test_no_ai_is_asked(self):
        self.assertEqual(self.red("with an AI", "the AI has to be off").visits, 0)

    def test_whoever_has_the_computer_is_not_disturbed(self):
        for name in ("somebody has the computer", "another holder"):
            with self.subTest(name):
                self.assertEqual(self.red(name, "another live run has this computer").stored, [])
        for name in ("our holder", "an old sign", "an empty sign"):
            with self.subTest(name):
                self.green(name)

    def test_ctrl_c_ends_it_with_its_cleanup(self):
        for name in ("ctrl+c", "ctrl+c twice"):
            with self.subTest(name):
                self.assertIn("ended with: 130", self.red(name, "FAILED, see above", code=130).stored[0])
        self.red("ctrl+c when the cleanup has begun", "a machine is gone", code=130)

    def test_control_has_ended_before_its_machines_are_removed(self):
        for name in ("good", "removed"):
            with self.subTest(name):
                self.assertEqual((self.runs[name].desk, self.runs[name].too_early), ("ended by itself", False))

    def test_nothing_is_ever_left(self):
        for name, run in self.runs.items():
            # Without any list nobody can know what is left, and it says so.
            if name in ("no list", "an empty list"):
                self.assertIn("cannot list what is left", run.said)
                continue
            with self.subTest(name):
                self.assertEqual((run.things, run.files, run.left_running), ([], [], False), run.said)


if __name__ == "__main__":
    unittest.main()
