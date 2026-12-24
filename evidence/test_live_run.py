"""Tests power-cuts/live.sh and what-is-left/live.sh without a VM: `python3 evidence/test_live_run.py`.

vx, docker, curl and sleep are fakes, so this says nothing about virtax. It shows that
- each script comes to its end, and notices the fault that it is there for,
- it leaves nothing behind, at whichever call to vx or docker it is cut off: by ctrl+c, by `kill`, or by ctrl+c twice.
"""
import json
import os
import pathlib
import shutil
import signal
import subprocess
import sys
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
# A script calls these two hundreds of times, so they don't start a Python each time.
QUICK = {"curl": "#!/bin/sh\nprintf 200\n", "sleep": f"#!/bin/sh\nexec {shutil.which('sleep')} 0.01\n"}
FAKE = r'''#!/usr/bin/env python3
import fcntl, json, os, pathlib, re, signal, sys, time

home, name, args = pathlib.Path(os.environ["FAKE"]), pathlib.Path(sys.argv[0]).name, sys.argv[1:]
flag = lambda key: args[args.index(key) + 1] if key in args else None
lock = open(home / "lock", "w")


def change(work):
    """The state, one program at a time."""
    fcntl.flock(lock, fcntl.LOCK_EX)
    state = json.loads((home / "state").read_text())
    done = work(state)
    (home / "new").write_text(json.dumps(state))
    (home / "new").replace(home / "state")
    fcntl.flock(lock, fcntl.LOCK_UN)
    return done


def cut_off(state):
    """At the call with this number, and once more at the first removal if SECOND is set."""
    state["calls"] += 1
    first = state["calls"] == int(os.environ.get("CUT", 0))
    second = "SECOND" in os.environ and state["cut"] == 1 and "remove" in args
    state["cut"] += first or second
    return first or second


def interrupt():
    script = int((home / "script").read_text())
    if os.environ["HOW"] == "ctrl+c":
        os.killpg(script, signal.SIGINT)
    else:
        os.kill(script, signal.SIGTERM)


def make(kind, **more):
    """A call that is cut off has reached virtax all the same: its thing is there a little later."""
    def begin(state):
        state["count"] += 1
        thing = {"id": f"{kind}-{state['count']}", "kind": kind, "name": flag("--name"), "label": flag("--label"), **more}
        if any((t["kind"], t["name"]) == (kind, thing["name"]) for t in state["things"].values()):
            sys.exit(f"there is a {kind} with the name {thing['name']}")
        state["later"][thing["id"]] = thing
        return thing, cut_off(state)
    thing, now = change(begin)
    if now:
        interrupt()
        time.sleep(0.1)
    change(lambda state: state["things"].update({thing["id"]: state["later"].pop(thing["id"], thing)}))
    print(json.dumps(thing))
    sys.exit()


see = lambda: change(lambda state: json.loads(json.dumps(state)))
if name == "docker":
    if args[0] == "run":
        def begin(state):
            state["count"] += 1
            state["containers"][str(state["count"])] = flag("--label")
            return str(state["count"]), cut_off(state)
        its, now = change(begin)
        if now:
            interrupt()
        client = re.search(r"VALUES \((\d)", sys.stdin.read())[1]
        def save(state):
            if its not in state["containers"]:
                sys.exit(137)
            state["saved"][client] = state["saved"].get(client, 0) + 1
            return state["saved"][client]
        while True:
            print(change(save), flush=True)
            time.sleep(0.005)
    if change(cut_off):
        interrupt()
    if args[0] == "ps":
        if os.environ.get("FAULT") == "no docker at the end" and "-aq" in args:
            sys.exit("no docker")
        print("\n".join(i for i, label in see()["containers"].items() if f"label={label}" == flag("--filter")))
    if args[0] == "kill":
        change(lambda state: [state["containers"].pop(i, None) for i in args[1:]])
    sys.exit()

kind, verb = (args + [""])[:2]
if kind == "version":
    print("a fake of vx")
    sys.exit()
if verb == "create" and kind == "machine":
    make("machine", disk=args[2], point=flag("--point"))
if verb == "capture":
    make("point", saved=[last for _, last in sorted(see()["saved"].items())])
if verb in ("create", "from-image"):
    make(kind)
if verb == "copy":
    make("disk", source=args[2])
if change(cut_off):
    interrupt()
if verb == "list":
    if os.environ.get("FAULT") == "no first list" and see()["calls"] == 1:
        sys.exit("no connection")
    def look(state):
        found = [t for t in state["things"].values() if t["kind"] == kind and flag("--label") in (None, t["label"])]
        state["things"].update(state["later"])
        state["later"] = {}
        return found
    print(json.dumps({kind + "s": change(look)}))
    sys.exit()
if verb == "tunnel":
    print("127.0.0.1:4242", flush=True)
    time.sleep(1000)
if verb in ("wait", "stop"):
    sys.exit()
if verb == "remove":
    change(lambda state: state["things"].pop(args[2]))
    sys.exit()
things = see()["things"]
thing = things[args[2]]
if verb == "get":
    print(json.dumps({"disks": [{"name": "boot", "disk": "frozen in " + thing["id"]}]}))
elif verb == "logs":
    print("ready" if os.environ.get("FAULT") == "clean" else "database system was not properly shut down; automatic recovery in progress")
elif verb == "exec":
    text = " ".join(args)
    point = things.get(things.get(thing["disk"], {}).get("source", "").replace("frozen in ", ""))
    if "SELECT 1\"" in text:
        print(1)
    elif "pg_postmaster_start_time" in text:
        print("always the same" if os.environ.get("FAULT") == "old memory" else thing["id"])
    elif "LEFT JOIN" in text:
        # The script waits for 50 answers of each client before its first cut. So with 10 there, one is missing at any speed.
        lost = os.environ.get("FAULT") == "a lost save"
        for saved in point["saved"]:
            there = 10 if lost else saved
            print(f"{there}|{there}")
    elif "php" in args:
        first, tail = args[-2:]
        blind, dirty = os.environ.get("FAULT") == "blind", os.environ.get("FAULT") == "somebody else"
        found = not blind if tail.startswith("anary") else dirty or see()["looks"] >= 2
        change(lambda state: state.update(looks=state["looks"] + 1))
        print(json.dumps({"mib_read": 250, "found": int(found), "parts_not_read": 0}))
'''


class Run:
    """One run of a script, in a copy of the repo that has only what it needs."""

    def __init__(self, script, **settings):
        self.folder = pathlib.Path(tempfile.mkdtemp(prefix="live-run-"))
        root, fake, programs = self.folder / "repo", self.folder / "fake", self.folder / "bin"
        for folder in (root / "infra", fake, programs, self.folder / "tmp"):
            folder.mkdir(parents=True)
        # Without the stored results: what lies there afterwards is from this run.
        shutil.copytree(HERE, root / "evidence", ignore=lambda folder, names: [
            n for n in names if n == "results" or folder == str(HERE) and n not in ("live-run.sh", "power-cuts", "what-is-left")])
        shutil.copy(HERE.parent / "infra/lib.sh", root / "infra")
        (root / "infra/vm.sh").write_text("#!/bin/sh\n[ \"$1\" != env ] || echo VIRTAX_REGISTRY=r VIRTAX_REGISTRY_PUSH=p\n")
        (root / "infra/vm.sh").chmod(0o755)
        for name, text in ({"vx": FAKE, "docker": FAKE} | QUICK).items():
            (programs / name).write_text(text)
            (programs / name).chmod(0o755)
        self.state = fake / "state"
        self.state.write_text(json.dumps({"things": {}, "later": {}, "containers": {}, "saved": {}, "count": 0, "calls": 0, "cut": 0, "looks": 0}))
        git = ["git", "-C", str(root), "-c", "user.name=a test", "-c", "user.email=test@example.invalid"]
        for command in (["init", "-q"], ["add", "."], ["commit", "-qm", "all"]):
            subprocess.run(git + command, check=True, env=os.environ | {"GIT_CONFIG_GLOBAL": "/dev/null"})
        settings = {key: str(value) for key, value in settings.items()}
        begin = 'echo $$ >"$FAKE/script"; exec "$0"'
        with (self.folder / "terminal").open("wb") as terminal:
            self.code = subprocess.run(
                ["bash", "-c", begin, root / "evidence" / script / "live.sh"], stdin=subprocess.DEVNULL, stdout=terminal,
                stderr=subprocess.STDOUT, start_new_session=True, timeout=100,
                env=os.environ | {"PATH": f"{programs}:{os.environ['PATH']}", "FAKE": str(fake), "TMPDIR": str(self.folder / "tmp")} | settings).returncode
        (file,) = (root / "evidence" / script / "results").iterdir()
        self.said, self.state = file.read_text(), json.loads(self.state.read_text())
        self.left = [*self.state["things"], *self.state["later"], *self.state["containers"]]
        shutil.rmtree(self.folder, ignore_errors=True)  # a fake that was cut off can still be ending


def side_by_side(runs):
    """Each run has its own folder and state, and waits more than it works."""
    with ThreadPoolExecutor(min(8, os.cpu_count() or 1)) as pool:
        return list(pool.map(lambda run: Run(run[0], **run[1]), runs))


class Scripts(unittest.TestCase):
    def test_each_comes_to_its_end(self):
        ends = (("power-cuts", "8 cuts, 0 failed"), ("what-is-left", "3 looks, 0 not as expected"))
        for (script, last), run in zip(ends, side_by_side([(script, {}) for script, _ in ends]), strict=True):
            with self.subTest(script):
                self.assertEqual(run.code, 0, run.said)
                self.assertIn(last, run.said)
                self.assertTrue(run.said.endswith("as expected, everything removed\n\nended with: 0\n"), run.said)
                self.assertEqual(run.left, [])

    def test_each_notices_its_faults(self):
        faults = (("power-cuts", "a lost save", "A-SAVE-IS-MISSING"), ("power-cuts", "old memory", "IT-HAS-THE-OLD-MEMORY"),
                  ("power-cuts", "clean", "NO-RECOVERY-IN-ITS-LOG"),
                  ("what-is-left", "blind", "got blind"), ("what-is-left", "somebody else", "wanted none, got some"))
        runs = side_by_side([(script, {"FAULT": fault}) for script, fault, _ in faults])
        for (_, fault, word), run in zip(faults, runs, strict=True):
            with self.subTest(fault):
                self.assertEqual(run.code, 1, run.said)
                self.assertIn(word, run.said)
                self.assertEqual(run.left, [])

    def test_one_missing_save_is_enough_for_the_judge(self):
        """The run above loses many. This is the rule itself, with four clients that have 50 answers each."""
        right = ["50|50"] * 4
        machines = {"all are there": (right, 0), "more than was answered": (["51|51", *right[1:]], 0),
                    "the last one is missing": (["49|49", *right[1:]], 1), "a hole before the last one": (["50|49", *right[1:]], 1),
                    "a client is gone": (right[1:], 1)}
        with tempfile.TemporaryDirectory() as folder:
            before, after = pathlib.Path(folder, "before"), pathlib.Path(folder, "after")
            before.write_text("50\n" * 4)
            for name, (lines, code) in machines.items():
                with self.subTest(name):
                    after.write_text("".join(f"{line}\n" for line in lines))
                    judged = subprocess.run([HERE / "power-cuts/live.sh", "judge", before, after], capture_output=True, text=True)
                    self.assertEqual((judged.returncode, judged.stdout + judged.stderr), (code, ""))

    def test_a_vx_that_gives_no_list_does_not_say_that_nobody_uses_the_vm(self):
        run = Run("what-is-left", FAULT="no first list")
        self.assertEqual((run.code, run.state["count"], run.left), (1, 0, []), run.said)

    def test_a_docker_that_gives_no_list_does_not_say_that_no_container_is_left(self):
        run = Run("what-is-left", FAULT="no docker at the end")
        self.assertEqual((run.code, run.left), (1, []), run.said)
        self.assertIn("NOBODY KNOWS if there are still containers", run.said)

    def test_nothing_is_left_wherever_it_is_cut_off(self):
        cuts = []
        scripts = ("power-cuts", "what-is-left")
        for script, whole in zip(scripts, side_by_side([(script, {}) for script in scripts]), strict=True):
            calls = whole.state["calls"]
            step = max(1, calls // 24)
            for number, at in enumerate(range(2, calls, step)):
                how = ("ctrl+c", "kill", "twice")[number % 3]
                more = {"SECOND": 1} if how == "twice" else {}
                cuts.append((script, at, how, {"HOW": "kill" if how == "kill" else "ctrl+c", "CUT": at} | more))
        runs = side_by_side([(script, settings) for script, _, _, settings in cuts])
        for (script, at, how, _), run in zip(cuts, runs, strict=True):
            with self.subTest(script=script, at=at, how=how):
                self.assertGreater(run.state["cut"], 0)
                self.assertEqual(run.left, [], run.said)
                self.assertIn("ended with: ", run.said)
                # One that had its result before it was cut off keeps it.
                had_a_result = run.said.split("== cleanup")[0].endswith((" 0 failed\n", " 0 not as expected\n"))
                self.assertIn(run.code, (0,) if had_a_result else (130, 143), run.said)
        print(f"cut off at {len(cuts)} places", file=sys.stderr)


if __name__ == "__main__":
    unittest.main()
