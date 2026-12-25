"""Tests power-cuts/live.sh and what-is-left/live.sh without a VM: `python3 evidence/test_live_run.py`.

vx, docker, curl and sleep are fakes, so this says nothing about virtax. It shows that
- each script comes to its end, and notices the fault that it is there for,
- it leaves nothing behind, at whichever call to vx or docker it is cut off: by ctrl+c, by `kill`, or by ctrl+c twice.
"""
import json
import os
import pathlib
import re
import select
import shutil
import signal
import socket
import socketserver
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
# A script calls these hundreds of times, so none of them starts a Python: `vx` and `docker` only ask the fake in this
# process, and a bash needs a twentieth of the time to begin.
ASK = r"""#!/bin/bash
exec 3<>"/dev/tcp/127.0.0.1/$FAKE_PORT" || exit 1
printf '%s\0' "${0##*/}" "$#" "$@" >&3
# The only call that reads: what the client of the database is to do.
if [ "$1" = run ]; then { IFS= read -r line; printf '%s\0' "$line" >&3; }; fi
while IFS= read -r line <&3; do
    case $line in
        o*) printf '%s\n' "${line:1}" ;;
        e*) printf '%s\n' "${line:1}" >&2 ;;
        x*) exit "${line:1}" ;;
    esac
done
exit 1
"""
PROGRAMS = {"vx": ASK, "docker": ASK, "curl": "#!/bin/sh\nprintf 200\n", "sleep": f"#!/bin/sh\nexec {shutil.which('sleep')} 0.01\n"}


class End(Exception):
    """A call to a fake is over, with this code and these last words."""

    def __init__(self, code=0, words=""):
        super().__init__(code, words)
        self.code, self.words = code, words


class Fake(socketserver.ThreadingTCPServer):
    """vx and docker, with all that they have made. Each call has a connection and a thread of its own."""

    daemon_threads = True
    block_on_close = False
    request_queue_size = 100

    def __init__(self, folder, settings):
        super().__init__(("127.0.0.1", 0), Call)
        self.folder, self.settings, self.fault = folder, settings, settings.get("FAULT")
        self.lock = threading.RLock()
        self.things, self.later, self.containers, self.saved = {}, {}, {}, {}
        self.count = self.calls = self.cut = self.looks = self.refused = 0
        self.first_made = None  # the number of the first call that made something
        threading.Thread(target=self.serve_forever, args=(0.01,), daemon=True).start()

    def is_cut_off(self, args):
        """At the call with this number, and once more at the first removal if SECOND is set."""
        with self.lock:
            self.calls += 1
            first = self.calls == int(self.settings.get("CUT", 0))
            second = "SECOND" in self.settings and self.cut == 1 and "remove" in args
            self.cut += first or second
            return first or second

    def interrupt(self):
        script = int((self.folder / "script").read_text())
        if self.settings["HOW"] == "ctrl+c":
            os.killpg(script, signal.SIGINT)
        else:
            os.kill(script, signal.SIGTERM)


class Call(socketserver.StreamRequestHandler):
    def handle(self):
        try:
            name = self.word()
            self.args = [self.word() for _ in range(int(self.word()))]
            try:
                (self.docker if name == "docker" else self.vx)()
                raise End
            except End as end:
                if end.words:
                    self.say(end.words, "e")
                self.say(end.code, "x")
        except OSError:
            pass  # whoever asked was ended

    def word(self):
        word = b""
        while not word.endswith(b"\0"):
            one = self.rfile.read(1)
            if not one:
                raise ConnectionError("it asked only half")
            word += one
        return word[:-1].decode()

    def say(self, words, kind="o"):
        self.wfile.write("".join(f"{kind}{line}\n" for line in str(words).split("\n")).encode())

    def flag(self, key):
        return self.args[self.args.index(key) + 1] if key in self.args else None

    def is_ended(self):
        """The program that asked is gone. While it waits for us, it says nothing."""
        return bool(select.select([self.connection], [], [], 0)[0]) and not self.connection.recv(1, socket.MSG_PEEK)

    def make(self, kind, **more):
        """A call that is cut off has reached virtax all the same: its thing is there a little later."""
        fake = self.server
        with fake.lock:
            fake.count += 1
            thing = {"id": f"{kind}-{fake.count}", "kind": kind, "name": self.flag("--name"), "label": self.flag("--label"), **more}
            if any((t["kind"], t["name"]) == (kind, thing["name"]) for t in fake.things.values()):
                raise End(1, f"there is a {kind} with the name {thing['name']}")
            fake.later[thing["id"]] = thing
            now = fake.is_cut_off(self.args)
            fake.first_made = fake.first_made or fake.calls
        if now:
            fake.interrupt()
            time.sleep(0.1)
            if self.is_ended():
                raise End  # then the list shows it, the second time that somebody asks
        with fake.lock:
            if thing["id"] in fake.later:  # or it was seen meanwhile, and may be removed already
                fake.things[thing["id"]] = fake.later.pop(thing["id"])
        self.say(json.dumps(thing))
        raise End

    def cut_off(self):
        if self.server.is_cut_off(self.args):
            self.server.interrupt()

    def docker(self):
        fake, args = self.server, self.args
        if args[0] == "run":
            client = re.search(r"VALUES \((\d)", self.word())[1]
            with fake.lock:
                fake.count += 1
                its = str(fake.count)
                fake.containers[its] = self.flag("--label")
                now = fake.is_cut_off(args)
            if now:
                fake.interrupt()
            while True:
                with fake.lock:
                    if its not in fake.containers:
                        raise End(137)
                    fake.saved[client] = saved = fake.saved.get(client, 0) + 1
                self.say(saved)
                # The script waits for 50. After them, there is no hurry.
                time.sleep(0.005 if saved < 50 else 0.02)
        self.cut_off()
        with fake.lock:
            if args[0] == "ps":
                if fake.fault == "no docker at the end" and "-aq" in args:
                    raise End(1, "no docker")
                found = [i for i, label in fake.containers.items() if f"label={label}" == self.flag("--filter")]
                if found:
                    self.say("\n".join(found))
            if args[0] == "kill":
                for one in args[1:]:
                    fake.containers.pop(one, None)

    def vx(self):
        fake, args = self.server, self.args
        kind, verb = (args + [""])[:2]
        if kind == "version":
            self.say("a fake of vx")
            return
        if verb == "create" and kind == "machine":
            self.make("machine", disk=args[2], point=self.flag("--point"))
        if verb == "capture":
            with fake.lock:
                saved = [last for _, last in sorted(fake.saved.items())]
            self.make("point", saved=saved)
        if verb in ("create", "from-image"):
            self.make(kind)
        if verb == "copy":
            self.make("disk", source=args[2])
        self.cut_off()
        if verb == "tunnel":
            self.say("127.0.0.1:4242")
            self.connection.recv(1)  # until somebody ends it
            return
        if verb in ("wait", "stop"):
            return
        with fake.lock:
            if verb == "list":
                if fake.fault == "no first list" and fake.calls == 1:
                    raise End(1, "no connection")
                # Only the cleanup asks for a label.
                if fake.fault == "no list in the cleanup" and "--label" in args and fake.refused < 2:
                    fake.refused += 1
                    raise End(1, "no connection")
                found = [t for t in fake.things.values() if t["kind"] == kind and self.flag("--label") in (None, t["label"])]
                # Only from the next list of this kind on.
                for late in [t for t in fake.later.values() if t["kind"] == kind]:
                    fake.things[late["id"]] = fake.later.pop(late["id"])
                self.say(json.dumps({kind + "s": found}))
            elif args[2] not in fake.things:
                raise End(1, f"there is no {args[2]}")
            elif verb == "remove":
                del fake.things[args[2]]
            else:
                self.about(fake.things[args[2]], verb)

    def about(self, thing, verb):
        fake, args = self.server, self.args
        if verb == "get":
            self.say(json.dumps({"disks": [{"name": "boot", "disk": "frozen in " + thing["id"]}]}))
        elif verb == "logs":
            self.say("ready" if fake.fault == "clean" else "database system was not properly shut down; automatic recovery in progress")
        elif verb == "exec":
            text = " ".join(args)
            point = fake.things.get(fake.things.get(thing["disk"], {}).get("source", "").replace("frozen in ", ""))
            if "SELECT 1\"" in text:
                self.say(1)
            elif "pg_postmaster_start_time" in text:
                self.say("always the same" if fake.fault == "old memory" else thing["id"])
            elif "LEFT JOIN" in text:
                # The script waits for 50 answers of each client before its first cut. So with 10 there, one is missing at any speed.
                for saved in point["saved"]:
                    there = 10 if fake.fault == "a lost save" else saved
                    self.say(f"{there}|{there}")
            elif "php" in args:
                tail = args[-1]
                blind, dirty = fake.fault == "blind", fake.fault == "somebody else"
                found = not blind if tail.startswith("anary") else dirty or fake.looks >= 2
                fake.looks += 1
                self.say(json.dumps({"mib_read": 250, "found": int(found), "parts_not_read": 0}))


class Run:
    """One run of a script, in a copy of the repo that has only what it needs."""

    def __init__(self, script, text=None, **settings):
        """`text`: a script that is not in the repo, only in this copy."""
        self.folder = pathlib.Path(tempfile.mkdtemp(prefix="live-run-"))
        root, fake, programs = self.folder / "repo", self.folder / "fake", self.folder / "bin"
        for folder in (root / "infra", fake, programs, self.folder / "tmp"):
            folder.mkdir(parents=True)
        # Without the stored results: what lies there afterwards is from this run.
        shutil.copytree(HERE, root / "evidence", ignore=lambda folder, names: [
            n for n in names if n == "results" or folder == str(HERE) and n not in ("live-run.sh", "power-cuts", "what-is-left")])
        if text:
            (root / "evidence" / script).mkdir()
            (root / "evidence" / script / "live.sh").write_text(text)
            (root / "evidence" / script / "live.sh").chmod(0o755)
        shutil.copy(HERE.parent / "infra/lib.sh", root / "infra")
        (root / "infra/vm.sh").write_text("#!/bin/sh\n[ \"$1\" != env ] || echo VIRTAX_REGISTRY=r VIRTAX_REGISTRY_PUSH=p\n")
        (root / "infra/vm.sh").chmod(0o755)
        for name, words in PROGRAMS.items():
            (programs / name).write_text(words)
            (programs / name).chmod(0o755)
        git = ["git", "-C", str(root), "-c", "user.name=a test", "-c", "user.email=test@example.invalid"]
        for command in (["init", "-q"], ["add", "."], ["commit", "-qm", "all"]):
            subprocess.run(git + command, check=True, env=os.environ | {"GIT_CONFIG_GLOBAL": "/dev/null"})
        settings = {key: str(value) for key, value in settings.items()}
        self.fake = Fake(fake, settings)
        begin = 'echo $$ >"$FAKE/script"; exec "$0"'
        with (self.folder / "terminal").open("wb") as terminal:
            self.code = subprocess.run(
                ["bash", "-c", begin, root / "evidence" / script / "live.sh"], stdin=subprocess.DEVNULL, stdout=terminal,
                stderr=subprocess.STDOUT, start_new_session=True, timeout=100,
                env=os.environ | {"PATH": f"{programs}:{os.environ['PATH']}", "FAKE": str(fake), "FAKE_PORT": str(self.fake.server_address[1]),
                                  "TMPDIR": str(self.folder / "tmp")} | settings).returncode
        (file,) = (root / "evidence" / script / "results").iterdir()
        self.said = file.read_text()
        # The script's own programs too: all of them are in its session, also those in a process group of their own.
        session = subprocess.run(["ps", "-o", "stat=,args=", "-s", (fake / "script").read_text().strip()], capture_output=True, text=True)
        if session.stderr:  # no answer is not "nothing"
            raise RuntimeError(session.stderr)
        programs_left = [line for line in session.stdout.splitlines() if not line.startswith("Z")]
        self.left = [*self.fake.things, *self.fake.later, *self.fake.containers, *programs_left]
        self.fake.shutdown()
        self.fake.server_close()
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
        self.assertEqual((run.code, run.fake.count, run.left), (1, 0, []), run.said)

    def test_a_vx_that_gives_no_list_in_the_cleanup_does_not_say_that_nothing_is_left(self):
        """Twice, because the cleanup believes "nothing" only the second time. Then it has to look again."""
        run = Run("what-is-left", FAULT="no list in the cleanup")
        self.assertEqual((run.code, run.fake.refused, run.left), (0, 2, []), run.said)

    def test_a_docker_that_gives_no_list_does_not_say_that_no_container_is_left(self):
        run = Run("what-is-left", FAULT="no docker at the end")
        self.assertEqual((run.code, run.left), (1, []), run.said)
        self.assertIn("NOBODY KNOWS if there are still containers", run.said)

    def test_what_the_cleanup_says_is_seen_also_if_the_cut_comes_while_a_job_begins(self):
        """`in_background ... >FILE` sends the output of the whole script to FILE for this moment, and job control is on.

        Before 5.2.30, a bash with job control says "[1]+  Terminated" about a job that the cleanup ends. Later ones don't,
        so the script here says itself if job control is still on.
        """
        run = Run("cut-inside", text="""#!/usr/bin/env bash
set -euo pipefail
. "$(dirname "$0")/../live-run.sh"
begin cut-inside
set() { [ "$*" != +m ] || kill -INT $$; builtin set "$@"; } # inside of in_background
jobs() { [[ $- != *m* ]] || echo "job control is on in the cleanup" >&2; builtin jobs "$@"; }
in_background tail -f /dev/null >"$WORK/job" 2>&1
echo "it was not cut off"
""")
        self.assertNotIn("it was not cut off", run.said)
        self.assertTrue(run.said.endswith("== cleanup\nNOT as expected, see above\n\nended with: 130\n"), run.said)
        self.assertEqual(run.left, [])

    def test_a_ctrl_c_before_the_cleanup_ignores_it_does_not_stop_the_cleanup(self):
        """The signal comes when `the_end` has begun, just before it ignores signals, however it was begun."""
        for begun_by in ("true", "false", "kill -TERM $$", "kill -INT $$"):
            with self.subTest(begun_by):
                run = Run("cut-in-the-gap", text=f"""#!/usr/bin/env bash
set -euo pipefail
. "$(dirname "$0")/../live-run.sh"
begin cut-in-the-gap
network_of one >/dev/null
trap() {{
    if [ "$*" = " HUP INT TERM PIPE" ] && [ -z "${{gap:-}}" ]; then gap=seen; echo "in the gap"; kill -INT $$; fi
    builtin trap "$@"
}}
{begun_by}
""")
                self.assertEqual((run.fake.count, run.left, run.code), (1, [], 130), run.said)
                self.assertIn("\nin the gap\n== cleanup\n", run.said)

    def test_nothing_is_left_wherever_it_is_cut_off(self):
        cuts = []
        scripts = ("power-cuts", "what-is-left")
        for script, whole in zip(scripts, side_by_side([(script, {}) for script in scripts]), strict=True):
            calls = whole.fake.calls
            # Here there is only one thing, and the first list doesn't show it yet. So one look at nothing is not enough.
            cuts.append((script, whole.fake.first_made, "ctrl+c", {"HOW": "ctrl+c", "CUT": whole.fake.first_made}))
            step = max(1, calls // 24)
            for number, at in enumerate(range(2, calls, step)):
                how = ("ctrl+c", "kill", "twice")[number % 3]
                more = {"SECOND": 1} if how == "twice" else {}
                cuts.append((script, at, how, {"HOW": "kill" if how == "kill" else "ctrl+c", "CUT": at} | more))
        runs = side_by_side([(script, settings) for script, _, _, settings in cuts])
        for (script, at, how, _), run in zip(cuts, runs, strict=True):
            with self.subTest(script=script, at=at, how=how):
                self.assertGreater(run.fake.cut, 0)
                self.assertEqual(run.left, [], run.said)
                self.assertIn("ended with: ", run.said)
                # One that had its result before it was cut off keeps it.
                had_a_result = run.said.split("== cleanup")[0].endswith((" 0 failed\n", " 0 not as expected\n"))
                self.assertIn(run.code, (0,) if had_a_result else (130, 143), run.said)
        print(f"cut off at {len(cuts)} places", file=sys.stderr)


if __name__ == "__main__":
    unittest.main()
