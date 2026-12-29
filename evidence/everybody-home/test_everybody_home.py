"""Tests when "everybody goes home" is red, without a VM: `python3 evidence/everybody-home/test_everybody_home.py`.

live.sh, the helpers that it uses and infra/lib.sh are the real ones. vx, the VM, docker, cargo and our programs are
fakes. `date` and `sleep` are fakes too: only `sleep` moves the clock, so no limit here depends on how busy this computer is. A machine sleeps when nobody has used it for SLEEPS seconds of that clock.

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
import socketserver
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE.parent))
from test_live_run import ASK, Call  # noqa: E402

SCRIPT = "evidence/everybody-home/live.sh"
REAL = (SCRIPT, "evidence/everybody-home/film.sh", "infra/lib.sh", "apps/control/profiles/live.json",
        *(f"apps/control/tests/{one}.sh" for one in ("in-the-vm", "live-helpers", "saves-helpers", "take-hooks")))
PEOPLE = ("parent-1", "parent-2", "pupil-3", "teacher-1")
# From the click to the end of the film, on the clock of SLEEPS: longer than the checks after Cai's visit, which take 10.
CAI, FILM_LASTS = "parent-2", 15
MOST_SECONDS = 120  # only for one that hangs. A run takes some seconds
KINDS = ("machine", "point", "disk", "network")
MIB = 1 << 20
SLEEPS, EVERY = 60, 10
# How far the three numbers move in the night, in MiB: held and used fall, stored rises. The margins are 8, 22 and 64.
NIGHTS = {"just enough": (8, 22, 64), "one MiB too little": (7, 21, 63)}
# Without a Python of their own: each only asks the fake in this process (`ASK` in ../test_live_run.py), by its own name.
PROGRAMS = {
    **dict.fromkeys(("bin/vx", "bin/sleep", "bin/look", "bin/people", "target/debug/first-database", "target/debug/examples/everybody-home-live"), ASK),
    # It is given a secret, and has to take it.
    "bin/vx": """#!/usr/bin/env bash
[ "$1 $2 $3" != "secret store create" ] || cat >/dev/null
exec "${0%/*}/asks/vx" "$@"
""",
    "bin/asks/vx": ASK,
    "bin/date": """#!/usr/bin/env bash
[ "$*" = +%s%3N ] || exec /usr/bin/date "$@"
exec "${0%/*}/asks/clock"
""",
    "bin/asks/clock": ASK,
    "bin/docker": "#!/bin/sh\ncat >/dev/null\n",
    "bin/curl": '#!/bin/sh\necho "docker-content-digest: sha256:0000"\n',
    "bin/cargo": """#!/bin/sh
[ "$1" != metadata ] || printf '{"target_directory": "%s"}' "$FOLDER/target"
[ "$1" != build ] || echo "$*" >>"$FOLDER/builds"
""",
    "target/debug/control": """#!/usr/bin/env bash
trap 'exit 0' TERM
echo ready
while :; do read -r -t 1 <> <(:) || true; done
""",
    "target/debug/examples/golden-2-live": """#!/usr/bin/env bash
case "$1 $2" in
"saves "*)
    number=$5
    # The real one stops after its last number. This one goes on until somebody ends it, so that nobody can forget to.
    until [ -e "$3.stop" ]; do
        people saves "$number" "${@:8}" >>"$3"
        number=$((number + 1))
        /bin/sleep 0.02
    done ;;
"puts-away "*) people puts-away "$4" ;;
*" wishes") ;;
*" serves")
    people serves
    while read -r line; do people "$line"; done
    # The real one lets the open pages end first.
    /bin/sleep 1
    people has-ended ;;
*) exit 64 ;;
esac
""",
    "target/x86_64-unknown-linux-gnu/release/doorman": "#!/bin/sh\n",
    "repo/releases/make": "#!/bin/sh\n",
    "repo/infra/vm.sh": """#!/usr/bin/env bash
case "$*" in
env) echo "export VIRTAX_API_KEY=a-key VIRTAX_REGISTRY=r:1 VIRTAX_REGISTRY_PUSH=p:1" ;;
"ssh uname -r") echo a-fake-kernel ;;
*virtax-module-look*) exec look ;;
"ssh bash -s -- "*) cat >/dev/null; echo ready ;;
"ssh bash -s") cat >/dev/null; echo removed ;;
*"cat >/dev/null") cat >/dev/null ;;
esac
""",
}


class Fake(socketserver.ThreadingTCPServer):
    """vx, the memory of the server, our programs and the clock, with the state that they share. One call at a time."""

    daemon_threads = True
    block_on_close = False
    request_queue_size = 100

    def __init__(self, fault, cut, facts=None):
        super().__init__(("127.0.0.1", 0), Asked)
        self.facts, self.film_ends, self.woke_in_the_film, self.came, self.owners = facts, None, [], [], None
        self.looks_after_it_was_lost = 0
        self.fault, self.cut, self.lock, self.script = fault, cut, threading.Lock(), None
        self.clock, self.things, self.saved, self.mark, self.away = 1000.0, {}, [], "nobody", ""
        self.forks_made = self.visits = self.looks = self.cuts = 0
        self.night, self.desk, self.too_early = False, "", False
        threading.Thread(target=self.serve_forever, args=(0.01,), daemon=True).start()

    def forks(self):
        return {one["person"]: one for one in self.things.values() if one.get("person")}

    def add(self, name, kind, **more):
        self.things[name] = {"id": name, "kind": kind, **more}

    def uses(self, person):
        """Somebody opens a page: their machine starts or wakes."""
        if person not in PEOPLE:
            return
        if person not in self.forks():
            self.forks_made += 1
            self.add(f"fork-{self.forks_made}", "machine", person=person)
        if self.film_ends and person != CAI:
            self.woke_in_the_film.append(person)
        self.forks()[person].update(phase="running", used=self.clock)

    def take(self):
        """What the program that films does (film.sh). It looks each time that the script sleeps, and at no other time."""
        there = {one.name for one in self.facts.iterdir()} if self.facts else set()
        if "run.json" in there and not there & {"ready", "filmed", "lost"} and self.fault != "the take is never ready":
            # The browsers sign in.
            self.uses(CAI)
            (self.facts / "ready").touch()
        if self.fault == "the click comes late" and "lost" in there and "clicked" not in there:
            # Not at the first look after it: a click in that second counts, and is checked.
            self.looks_after_it_was_lost += 1
            if self.looks_after_it_was_lost == 2:
                self.uses(CAI)
                (self.facts / "clicked").touch()
                (self.facts / "filmed").write_text("complete")
        if "asleep" in there and not there & {"clicked", "filmed", "lost"}:
            if self.fault == "the take gives up":
                (self.facts / "filmed").write_text("no window of Cai")
            elif self.fault not in ("the pointer never clicks", "the click comes late"):
                for person in {"the click wakes nobody": (), "the click wakes two": (CAI, "pupil-3")}.get(self.fault, (CAI,)):
                    self.uses(person)
                self.film_ends = self.clock + FILM_LASTS
                (self.facts / "clicked").touch()
        if self.film_ends and self.clock >= self.film_ends:
            self.film_ends = None
            (self.facts / "filmed").write_text("complete")

    def time_goes_on(self):
        """What our rule and the faults do while nobody comes."""
        if self.fault == "sleeps too early" and self.visits == 4 and "pupil-3" in self.forks():
            self.forks()["pupil-3"].update(phase="hibernated")
        if self.fault == "wakes a moment later" and self.visits == 5 and self.clock - self.forks()[CAI]["used"] >= 3:
            self.uses("parent-1")
        after = SLEEPS - 15 if self.fault == "a shorter rule" else SLEEPS
        for person, one in self.forks().items():
            if one["phase"] != "running" or self.clock - one["used"] < after or self.fault == "never sleeps" and person == "parent-2":
                continue
            self.night = True
            one["phase"] = "hibernated"
            if self.fault == "removed" and person == "pupil-3":
                del self.things[one["id"]]

    def cut_off(self):
        """As ctrl+c in a terminal: everybody in the group gets it."""
        self.cuts += 1
        os.killpg(self.script, signal.SIGINT)


class Asked(Call):
    """One call of a program. Each method below has the name of its program, and gives the exit code or None for 0."""

    def handle(self):
        try:
            name = self.word().replace("-", "_")
            words = [self.word() for _ in range(int(self.word()))]
            with self.server.lock:
                code = getattr(self, name)(self.server, words)
            self.say(code or 0, "x")
        except OSError:
            pass  # whoever asked was ended

    def vx(self, fake, words):
        if words == ["version"]:
            self.say("vx 0.0.0, a fake")
        elif words[0] in KINDS and words[1] == "list":
            fake.time_goes_on()
            if fake.cut and fake.visits >= 4 and not fake.cuts:
                fake.cut_off()
            if fake.night and fake.fault in ("no list", "an empty list"):
                return fake.fault == "no list"
            yours = fake.mark + ".ledger"
            asked = self.flag_of(words, "--label", f"yours={yours}")
            there = [one for one in fake.things.values() if one["kind"] == words[0] and asked == f"yours={yours}"]
            self.say(json.dumps({words[0] + "s": [{"id": one["id"], "labels": {"yours": yours}} | self.phase(fake, one) for one in there]}))
        elif words[:2] == ["machine", "get"]:
            self.say(json.dumps({"id": words[2], "shape": {"memory": (512 if words[2] == "database" else 256) * MIB}}))
        elif words[:2] == ["machine", "exec"] and "FROM messages WHERE text LIKE" in words[-1]:
            self.say("\n".join(f"{text}|1" for text in fake.saved[1 if fake.fault == "lost in the database" else 0:]))
        elif words[:2] == ["machine", "stop"]:
            if fake.cut == "twice" and fake.cuts == 1:
                fake.cut_off()
        elif words[0] in KINDS and words[1] == "remove":
            fake.too_early |= fake.desk == "runs"
            fake.things.pop(words[2], None)
        elif words[:3] == ["secret", "store", "create"]:
            fake.add("a-store", "store")
            self.say('{"id": "a-store"}')
        elif words[:3] == ["secret", "store", "remove"]:
            del fake.things[words[3]]
        elif words == ["cluster", "pool", "--json"]:
            more = NIGHTS[fake.fault][2] if fake.fault in NIGHTS else 256
            volumes = [{"used": (3000 + more * fake.night) * MIB}]
            if fake.night and fake.fault == "no storage":
                volumes = []
            if fake.night and fake.fault == "storage without a number":
                volumes.append({"used": None})
            self.say(json.dumps({"volumes": volumes}))
        elif words[:2] != ["secret", "remove"]:
            self.say(f"the fake vx does not know: {words}", "e")
            return 64
        return 0

    @staticmethod
    def flag_of(words, flag, otherwise):
        return words[words.index(flag) + 1] if flag in words else otherwise

    @staticmethod
    def phase(fake, one):
        if one["kind"] != "machine":
            return {}
        woken = fake.fault == "wakes in the night" and one.get("person") == "pupil-3"
        return {"phase": one["phase"], "wanted": "running" if woken else one["phase"]}

    def look(self, fake, _):
        """The memory of the server, as the script asks for it over ssh."""
        awake = sum(one["phase"] == "running" for one in fake.forks().values())
        asleep = fake.night and awake == 0
        fake.looks += 1
        held = {"abi": 2, "in_memory": (500 + 64 * (4 if fake.fault == "it doesn't fall" else awake)) * MIB}
        if asleep and fake.fault == "one look is high" and fake.looks % 5 == 0:
            held["in_memory"] = 749 * MIB
        available = 5000000 - 65536 * awake
        if asleep and fake.fault in NIGHTS:
            less_held, less_used, _ = NIGHTS[fake.fault]
            held["in_memory"] = (756 - less_held) * MIB
            available = 5000000 - 65536 * 4 + 1024 * less_used
        if fake.fault == "no tool" or asleep and fake.fault == "the tool fails":
            return 1
        if asleep and fake.fault == "no number":
            del held["in_memory"]
        if asleep and fake.fault == "a word for a number":
            held["in_memory"] = "much"
        if asleep and fake.fault == "nothing available":
            available = ""
        self.say(f"8000000 {available} {json.dumps(held)}")
        if asleep and fake.fault == "wakes by itself":
            fake.uses("parent-1")
        return 0

    def first_database(self, fake, words):
        profile = json.loads(pathlib.Path(words[0]).read_text())
        fake.mark, fake.owners = profile["virtax_mark"], profile.get("owners")
        pathlib.Path(profile["ledger_file"]).write_text("a ledger")
        for name, kind in (("app", "machine"), ("database", "machine"), ("a-disk", "disk"), ("a-network", "network"), ("a-point", "point")):
            fake.add(name, kind, **({"phase": "running"} if kind == "machine" else {}))

    def people(self, fake, words):
        """What golden-2-live asks and tells: what people do, and what our records say."""
        match words:
            case ["saves", number, *people] if fake.fault != "nobody can save":
                for person in people:
                    fake.uses(person)
                    fake.saved.append(f"save-{person}-{number}")
                    self.say(f"1700000000000 1700000000001 save-{person}-{number} saved")
            case ["puts-away", text]:
                fake.uses("parent-1")
                fake.away = text
                self.say("put away")
            case ["serves"]:
                fake.desk = "runs"
                self.say("ready")
            case ["has-ended"]:
                fake.desk = "ended by itself"
            case ["machines"]:
                self.say(json.dumps(self.records(fake)))

    @staticmethod
    def records(fake):
        rows = [{"id": "app", "purpose": {"app": {"kind": "everyone"}}, "state": "running"},
                {"id": "database", "purpose": "database", "state": "running"}]
        for person, one in fake.forks().items():
            asleep = one["phase"] == "hibernated" and fake.fault != "virtax did it by itself"
            rows.append({"id": one["id"], "purpose": {"app": {"kind": "private", "person": person, "epoch": 1}},
                         "state": "sleeping" if asleep else "running"})
            if fake.fault == "two machines" and person == "parent-1":
                rows.append(rows[-1] | {"id": "fork-9"})
        return rows

    def everybody_home_live(self, fake, words):
        if words == ["times"]:
            self.say(f"{SLEEPS} {EVERY}")
            return
        _, _, person, how, text, _ = words
        fake.visits += 1
        fake.came.append(person)
        back = fake.night
        if back and fake.fault == "another machine" and person == "parent-1":
            del fake.things[fake.forks()[person]["id"]]
        for one in PEOPLE if back and fake.fault == "all wake" else (person,):
            fake.uses(one)
        whose = {"parent-1": "pupil-1", "parent-2": "pupil-3"}.get(person, person)
        last = [save for save in fake.saved if save.startswith(f"save-{whose}-")][-1]
        if person == "pupil-3" and fake.fault == ("no save after" if back else "no save before"):
            self.say("the save is not there")
        elif text != last or how != ("away" if text == fake.away else "there"):
            self.say("the save is not there")
        else:
            self.say("wish and save")

    def clock(self, fake, _):
        self.say(int(fake.clock * 1000))

    def sleep(self, fake, words):
        # With this fault the script waits for two minutes.
        fake.clock += float(words[0]) * (100 if fake.fault == "nobody can save" and fake.desk == "runs" else 1)
        fake.take()


def git(root, *command):
    who = ("-c", "user.name=a test", "-c", "user.email=test@example.invalid")
    subprocess.run(["git", "-C", root, *who, *command], check=True, capture_output=True, env=os.environ | {"GIT_CONFIG_GLOBAL": "/dev/null"})


class Run:
    """One run in a copy of the repo that has only what the script needs."""

    def __init__(self, change=None, sign=None, film=None, keep=False, **settings):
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
                (folder / program).write_text(text)
                (folder / program).chmod(0o755)
            (folder / "tmp").mkdir()
            (folder / "kept").mkdir()
            if keep:
                settings["KEEP"] = str(folder / "kept")
            for command in (("init", "-q"), ("add", "."), ("commit", "-qm", "all")):
                git(root, *command)
            # With CI set, the script doesn't put its builds into a scope of systemd.
            env = {key: value for key, value in os.environ.items() if key not in ("RESULTS", "OUTPUT_IS_KEPT", "LIVE_RUN_HOLDER", "KEEP") and not key.startswith("TAKE_")}
            facts = folder / "facts" if film else None
            if facts:
                facts.mkdir()
                if film == "after another run":
                    (facts / "asleep").touch()
                env |= {"TAKE_FACTS": str(facts)}
            fake = Fake(settings.pop("FAULT", ""), settings.pop("CUT", ""), facts)
            env |= {"FAKE_PORT": str(fake.server_address[1]), "PATH": f"{folder / 'bin'}:{os.environ['PATH']}", "FOLDER": name, "TMPDIR": str(folder / "tmp"), "CI": "yes",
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
            fake.script = run.pid
            try:
                self.said = run.communicate(timeout=MOST_SECONDS)[0]
                # Whoever was just killed can be there for a moment. Whoever is there for longer was forgotten.
                end = time.monotonic() + 10
                while (there := self.who_runs(run.pid)) and time.monotonic() < end:
                    time.sleep(0.01)
                self.left_running = there
            finally:
                try:
                    os.killpg(run.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
            self.code = run.returncode
            if lock:
                lock.close()
            fake.shutdown()
            fake.server_close()
            self.things, self.night, self.visits = sorted(fake.things), fake.night, fake.visits
            self.desk, self.too_early = fake.desk, fake.too_early
            self.came, self.owners, self.woke_in_the_film = fake.came, fake.owners, fake.woke_in_the_film
            self.facts = {one.name: one.read_text().strip() for one in facts.iterdir()} if facts else {}
            builds = folder / "builds"
            self.builds = [line.split() for line in builds.read_text().splitlines()] if builds.exists() else []
            self.kept = {one.name for one in (folder / "kept").iterdir()}
            self.files = [str(one) for one in (folder / "tmp").iterdir()]
            self.stored = [one.read_text() for one in (root / "evidence/everybody-home").glob("results/*")]

    @staticmethod
    def who_runs(group):
        try:
            os.killpg(group, 0)
        except ProcessLookupError:
            return []
        named = subprocess.run(["pgrep", "-a", "-g", str(group)], capture_output=True, text=True).stdout.splitlines()
        return named or ["somebody without a name"]


GAP = ("apps/control/tests/in-the-vm.sh", "nothing_stops_the_cleanup() { trap",
       'nothing_stops_the_cleanup() { [ -n "${in_the_gap:-}" ] || { in_the_gap=yes; kill -INT "$BASHPID"; }; trap')
RUNS = {
    "good": {},
    **{fault: {"FAULT": fault} for fault in (
        "it doesn't fall", *NIGHTS, "one look is high", "a shorter rule", "wakes a moment later", "never sleeps", "wakes in the night", "sleeps too early", "wakes by itself", "two machines",
        "removed", "another machine", "all wake", "virtax did it by itself", "nobody can save", "no save before",
        "no save after", "lost in the database", "no tool", "the tool fails", "no number", "a word for a number",
        "nothing available", "no storage", "storage without a number", "no list", "an empty list")},
    "removed, with a folder to keep": {"FAULT": "removed", "keep": True},
    "with an AI": {"change": ("apps/control/profiles/live.json", '"ai": "off"', '"ai": "claude"')},
    "somebody has the computer": {"sign": ("a live run\nholder 12\n", True)},
    "another holder": {"sign": ("a live run\nholder 12\n", True), "LIVE_RUN_HOLDER": "1"},
    "our holder": {"sign": ("a live run\nholder 12\n", True), "LIVE_RUN_HOLDER": "12"},
    "an old sign": {"sign": ("a live run\nholder 12\n", False)},
    "an empty sign": {"sign": ("", True)},
    "ctrl+c": {"CUT": "once"},
    "ctrl+c twice": {"CUT": "twice"},
    "ctrl+c when the cleanup has begun": {"FAULT": "removed", "change": GAP},
    "filmed": {"film": "yes"},
    "filmed, after another run": {"film": "after another run"},
    "filmed, removed": {"film": "yes", "FAULT": "removed"},
    # Shorter limits only where the script waits for a whole one.
    **{fault: {"film": "yes", "FAULT": fault, "TAKE_READY_SECONDS": "10", "TAKE_CLICK_SECONDS": "10", "TAKE_END_SECONDS": "10"} for fault in (
        "the take is never ready", "the pointer never clicks", "the click comes late", "the take gives up", "the click wakes nobody", "the click wakes two")},
}


class EverybodyHome(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with ThreadPoolExecutor(min(8, os.cpu_count() or 1)) as pool:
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
        self.assertNotIn("live.sh: line", run.said, "bash complains")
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
        self.assertRegex(text, r"held by machines and points: 756 MiB awake \(756 to 756\), 500 MiB asleep \(500 to 500\), 756 MiB back \(756 to 756\)\. It fell\b")
        self.assertRegex(text, r"used on the whole server: .*\. It fell while they slept\n")
        self.assertRegex(text, r"virtax's storage: 3000 MiB awake .*, 3256 MiB asleep .*\. It rose while they slept\n")

    def test_memory_that_does_not_fall_is_written_down_and_not_judged(self):
        for name, asleep in (("it doesn't fall", r"756 MiB asleep \(756 to 756\)"), ("one look is high", r"500 MiB asleep \(500 to 749\)")):
            with self.subTest(name):
                self.assertRegex(self.green(name).said, rf"held by machines and points: 756 MiB awake .*, {asleep}, .*\. No clear change while")

    def test_a_change_is_told_from_the_margin_on_that_was_fixed_before_the_run(self):
        measures = ("held by machines and points", "used on the whole server", "virtax's storage")
        for name, told in (("just enough", ("It fell", "It fell", "It rose")), ("one MiB too little", ("No clear change",) * 3)):
            for measure, said in zip(measures, told):
                with self.subTest(name, measure=measure):
                    self.assertRegex(self.green(name).said, rf"{measure}: .*\. {said} while they slept\n")

    def test_everybody_has_to_sleep_by_our_rule(self):
        run = self.red("never sleeps", "not everybody sleeps in time", "parent-2=running")
        self.assertEqual(run.visits, 4)
        self.red("a shorter rule", "a machine sleeps before the time of our rule", "=hibernated")
        self.red("wakes in the night", "not everybody sleeps in time", "pupil-3=hibernated->running")
        self.red("removed", "a machine is gone", "pupil-3=gone")
        self.red("virtax did it by itself", "FAILED  our own records say so too")

    def test_the_memory_belongs_to_four_who_are_awake_or_asleep(self):
        self.red("sleeps too early", "FAILED  virtax's list, after that", "got 'parent-1=running parent-2=running pupil-3=hibernated")
        self.red("wakes by itself", "FAILED  virtax's list, after that", "got 'parent-1=running parent-2=hibernated pupil-3=hibernated")
        self.assertFalse(self.red("two machines", "FAILED  each of the four has one machine").night)

    def test_only_the_visitor_wakes_and_in_the_same_machine(self):
        self.red("another machine", "FAILED  after the visit of parent-1", "FAILED  everybody has the machine from before")
        self.red("all wake", "FAILED  after the visit of parent-2")
        self.red("wakes a moment later", "FAILED  after the visit of parent-2", "got 'parent-1=running parent-2=running pupil-3=hibernated")

    def test_cai_comes_back_first_and_an_owner_can_see_the_tree(self):
        for name in ("good", "filmed"):
            with self.subTest(name):
                run = self.green(name)
                self.assertEqual(run.came, [*PEOPLE, CAI, "parent-1", "pupil-3", "teacher-1"])
                self.assertEqual(run.owners, ["teacher-2"])
                self.assertEqual(len(re.findall(r"^ +\S+ had their pages after \d+ ms$", run.said, re.M)), 4)

    def test_a_filmed_run_makes_every_check_of_one_without_a_film(self):
        # How many saves there were depends on how busy this computer is.
        said = {name: re.sub(r"each of \d+ answered", "each of the answered", self.green(name).said) for name in ("good", "filmed")}
        checks = {name: re.findall(r"^ +ok  (.+?): wanted", text, re.M) for name, text in said.items()}
        more = ["the click in the film has woken Cai's machine and no other, virtax's list", "the film of this run"]
        self.assertGreater(len(checks["good"]), 20)
        self.assertEqual([one for one in checks["filmed"] if one not in more], checks["good"])
        self.assertEqual([one for one in checks["filmed"] if one in more], more)

    def test_the_run_and_the_take_hear_of_each_other(self):
        run = self.green("filmed")
        self.assertEqual(set(run.facts), {"run.json", "ready", "asleep", "clicked", "filmed", "over"})
        told = json.loads(run.facts["run.json"])
        self.assertEqual({key: told[key] for key in ("public", "owner", "cai")}, {"public": "127.0.0.1:18180", "owner": "teacher-2", "cai": CAI})
        self.assertTrue(told["mark"].startswith("home-") and told["work"].startswith("/"), told)
        self.assertRegex(told["output"], r"evidence/everybody-home/results/.+\.txt$")
        self.assertEqual(run.facts["over"], "0")
        self.assertLess(run.said.index("all four sleep, look 5"), run.said.index("the click in the film"))
        self.assertEqual(run.woke_in_the_film, [], "somebody else came back while the film ran")
        # Also when nothing gets as far as the click.
        early = self.red("filmed, removed", "a machine is gone").facts
        self.assertEqual((early["over"], "asleep" in early), ("1", False))

    def test_a_take_that_fails_costs_the_film_and_no_check(self):
        for name, why in (("the take is never ready", "not within 10 seconds: it was ready"), ("the pointer never clicks", "not within 10 seconds: Cai's page was there"),
                          ("the click comes late", "not within 10 seconds: Cai's page was there"),
                          ("the take gives up", "before Cai's page was there: no window of Cai")):
            with self.subTest(name):
                run = self.red(name, why)
                self.assertIn(why, run.facts["lost"])
                self.assertEqual(re.findall("FAILED  (.+?): wanted", run.said), ["the film of this run"])
                self.assertEqual(run.came, [*PEOPLE, CAI, "parent-1", "pupil-3", "teacher-1"])
                self.assertEqual("asleep" in run.facts, name != "the take is never ready")

    def test_a_click_that_wakes_nobody_or_somebody_else_is_red(self):
        click = "FAILED  the click in the film has woken Cai's machine and no other"
        self.red("the click wakes nobody", click, "got 'parent-1=hibernated parent-2=hibernated pupil-3=hibernated")
        self.red("the click wakes two", click, "got 'parent-1=hibernated parent-2=running pupil-3=running")

    def test_a_folder_with_signs_of_another_run_is_refused(self):
        run = self.red("filmed, after another run", "TAKE_FACTS is not empty")
        self.assertEqual((run.visits, run.stored), (0, []))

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

    def test_control_is_built_last_and_without_an_example_that_puts_the_fakes_into_it(self):
        builds = [one for one in self.green("good").builds if one[one.index("-p") + 1] == "control"]
        examples = [name for one in builds for flag, name in zip(one, one[1:]) if flag == "--example"]
        self.assertEqual(sorted(examples), ["everybody-home-live", "golden-2-live"])
        self.assertEqual([one for one in builds if "--bins" in one and "--example" in one], [], "in one command, the example turns `offline` on")
        self.assertIn("--bins", builds[-1])

    def test_a_red_run_keeps_its_ledger_if_there_is_a_folder_for_it(self):
        kept = self.red("removed, with a folder to keep", "a machine is gone").kept
        self.assertLessEqual({"live.ledger", "saves", "memory.awake", "desk.said", "savers.said"}, kept)
        self.assertEqual(self.runs["removed"].kept, set())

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
                self.assertEqual((run.things, run.files, run.left_running), ([], [], []), run.said)


if __name__ == "__main__":
    unittest.main()
