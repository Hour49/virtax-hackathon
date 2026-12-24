"""Tests the recording stage without a screen: `python3 demo/record/test_stage.py` (no Xvfb, no browser, no virtax).

lib.sh and frame/frame.html are the real ones (rehearse.sh has its tests in test_rehearse.py). Xvfb, xdotool, the
browser, xterm, xwininfo, ffmpeg and ffprobe are fakes: they write down that they were started, and stay until somebody ends them. The page's
script runs in node, with a clock that the test sets. `setpriv`, `curl`, `jq`, git and Python's web server are real.

So this says nothing about a real take: only that the stage refuses a screen or a port that is not its own, that its
programs end with it, what a terminal and a browser get from the owner's shell, that no take is replaced or passed
off as a newer one, and when the strip's line turns red.
"""
import json
import os
import pathlib
import re
import shutil
import signal
import socket
import subprocess
import tempfile
import time
import unittest

RECORD = pathlib.Path(__file__).resolve().parent
PATIENCE = 60  # seconds for something that has to come. Only a failing test waits that long.
BASH = "#!/usr/bin/env bash\n"
# It has a window of its own unless the test says no, and it takes a moment to go, as a browser does.
BROWSER = '''#!/usr/bin/env python3
import os, pathlib, signal, sys, time
state = pathlib.Path(os.environ["FOLDER"]) / "state"
with (state / "chrome.pids").open("a") as file:
    file.write(f"{os.getpid()}\\n")
window = state / f"window-{os.getpid()}"
if not (state / "no-window").exists():
    window.touch()
def end(*_):
    time.sleep(0.3)
    window.unlink(missing_ok=True)
    sys.exit(0)
signal.signal(signal.SIGTERM, end)
while True:
    signal.pause()
'''
FAKES = {
    # As the real one with -displayfd 3: it says its number there when it is ready. One that can't start says nothing.
    "tools/usr/bin/Xvfb": BASH + 'echo $$ >>"$FOLDER/state/xvfb.pids"\n[ ! -e "$FOLDER/state/xvfb-dies" ] || exit 1\necho "${1#:}" >&3\nexec sleep infinity\n',
    # `search --onlyvisible --pid PID` finds the window of that program, if it has one. Every other word is done.
    "tools/usr/bin/xdotool": BASH + 'if [ "$1 $2 $3" = "search --onlyvisible --pid" ] && [ -e "$FOLDER/state/window-$4" ]; then echo 1; fi\n',
    "bin/chrome": BROWSER,
    # Windows of other programs are there all the time.
    "bin/xwininfo": BASH + '''printf ' 0x1 "a window of somebody"\\n 0x2 "another"\\n'\n''',
    "bin/xterm": BASH + 'env >"$FOLDER/state/xterm.tmp" && mv "$FOLDER/state/xterm.tmp" "$FOLDER/state/xterm.env"\nexec sleep infinity\n',
    # SCREEN_DIES: as the real one when its screen goes away in the middle (tried with a real Xvfb on 24 December 2026,
    # #237): it writes what it has, and ends with 0, or with 187 if it was started with -xerror.
    "bin/ffmpeg": BASH + 'echo "$*" >>"$FOLDER/state/ffmpeg.calls"\nfor last; do :; done\necho film >"$last"\n'
                         'if [ -n "${SCREEN_DIES:-}" ]; then case " $* " in *" -xerror "*) exit 187 ;; *) exit 0 ;; esac; fi\nexit "${FFMPEG_ENDS:-0}"\n',
    "bin/ffprobe": BASH + "echo 5.000000,4883\n",
}
# The page's own script, with a document, a file and a clock that the test gives it.
IN_NODE = r'''
const fs = require("fs"), vm = require("vm");
const [page, cases] = process.argv.slice(-2);
const script = fs.readFileSync(page, "utf8").match(/<script>([\s\S]*?)<\/script>/)[1];
(async () => {
  const said = [];
  for (const one of JSON.parse(cases)) {
    const words = {textContent: "", className: ""};
    const other = {textContent: "", className: "", dataset: {}, replaceChildren() {}, append() {}};
    const world = {
      document: {getElementById: id => (id === "words" ? words : other), createElement: () => other},
      fetch: async name => {
        if (name !== "status.json" || one.file === null) throw new Error("no such file");
        return {json: async () => JSON.parse(one.file), text: async () => one.file};
      },
      setInterval() {}, URLSearchParams,
      Date: class extends Date { static now() { return one.now; } },
    };
    vm.runInNewContext(script, world);
    await world.status();
    said.push([words.className, words.textContent]);
  }
  console.log(JSON.stringify(said));
})();
'''


def alive(pid):
    try:
        os.kill(pid, 0)
        return pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0] != "Z"
    except (ProcessLookupError, FileNotFoundError):
        return False


def free_port():
    with socket.socket() as one:
        one.bind(("127.0.0.1", 0))
        return one.getsockname()[1]


def free_screen():
    return next(f":{n}" for n in range(4971, 5999) if not pathlib.Path(f"/tmp/.X11-unix/X{n}").exists())


def gone(pids):
    """Waits until none of them runs. Gives back the ones that still do after PATIENCE."""
    end = time.monotonic() + PATIENCE
    while any(alive(pid) for pid in pids) and time.monotonic() < end:
        time.sleep(0.05)
    return [pid for pid in pids if alive(pid)]


class Stage:
    """A script beside the fakes: COMMANDS after lib.sh was sourced, or rehearse.sh with ARGUMENTS."""

    def __init__(self, commands=None, rehearse=None, **env):
        self.folder = pathlib.Path(tempfile.mkdtemp(prefix="stage-"))
        for fake, text in FAKES.items():
            (self.folder / fake).parent.mkdir(parents=True, exist_ok=True)
            (self.folder / fake).write_text(text)
            (self.folder / fake).chmod(0o755)
        for name in ("state", "stage"):
            (self.folder / name).mkdir()
        self.state, self.stage = self.folder / "state", self.folder / "stage"
        self.port = free_port()
        self.env = os.environ | {
            "PATH": f"{self.folder / 'bin'}:{os.environ['PATH']}", "FOLDER": str(self.folder), "STAGE": str(self.stage),
            "RECORD_TOOLS": str(self.folder / "tools"), "CHROME": str(self.folder / "bin/chrome"), "SCREEN": free_screen(),
            "STAGE_PORT": str(self.port), "HISTFILE": "/somebody/.bash_history", "WAYLAND_DISPLAY": "wayland-9",
            "DBUS_SESSION_BUS_ADDRESS": "unix:path=/somebody/bus"} | env
        if rehearse is None:
            self.command = ["bash", "-c", f'. "$1/lib.sh"; trap stage_down EXIT; {commands}', "stage", str(RECORD)]
        else:
            self.command = ["bash", str(RECORD / "rehearse.sh"), *rehearse]
        self.run = None

    def start(self):
        self.run = subprocess.Popen(self.command, env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        return self

    def up(self):
        """What the script said before its line `up`. It fails if the script ended before."""
        said = []
        for line in self.run.stdout:
            if line.strip() == "up":
                return said
            said.append(line.strip())
        raise AssertionError(f"the stage did not come up: {said} {self.run.stderr.read()}")

    def ended(self):
        out, err = self.run.communicate(timeout=PATIENCE * 3)
        return self.run.returncode, out + err

    def started(self, what):
        file = self.state / f"{what}.pids"
        return [int(pid) for pid in file.read_text().split()] if file.exists() else []

    def run_folder(self):
        return next(iter(self.stage.glob("run.*")), None)

    def close(self):
        if self.run and self.run.poll() is None:
            self.run.kill()
        if self.run:
            self.run.communicate()
        folder = self.run_folder()
        listed = [int(pid) for pid in (folder / "pids").read_text().split()] if folder and (folder / "pids").exists() else []
        for pid in {*listed, *self.started("xvfb"), *self.started("chrome")}:
            if alive(pid):
                os.kill(pid, signal.SIGKILL)
        shutil.rmtree(self.folder, ignore_errors=True)


class TheStage(unittest.TestCase):
    def stage(self, commands, **env):
        stage = Stage(commands, **env)
        self.addCleanup(stage.close)
        return stage.start()

    def test_it_comes_up_with_its_screen_its_page_and_the_window_behind_and_ends_them(self):
        stage = self.stage("stage_up; echo up; read -r _ || true")
        stage.up()
        folder = stage.run_folder()
        pids = [int(pid) for pid in (folder / "pids").read_text().split()]
        self.assertEqual((len(stage.started("xvfb")), len(stage.started("chrome")), len(pids)), (1, 1, 3))
        status = json.loads((folder / "frame/status.json").read_text())
        self.assertEqual(status["words"], "nobody has written a status yet")
        self.assertLessEqual(abs(status["at"] - time.time() * 1000), PATIENCE * 1000)
        self.assertEqual(stage.ended()[0], 0)  # its input ends there, so its `read` returns
        self.assertEqual(gone(pids), [])

    def test_after_kill_9_of_the_script_nothing_that_it_started_stays(self):
        stage = self.stage("stage_up; echo up; read -r _")
        stage.up()
        pids = [int(pid) for pid in (stage.run_folder() / "pids").read_text().split()]
        self.assertEqual([pid for pid in pids if not alive(pid)], [], "the screen, the web server and the browser run")
        stage.run.kill()
        self.assertEqual(gone(pids), [], "still there after kill -9 of the script")

    def test_a_screen_that_is_not_a_colon_and_a_number_is_refused_before_anything_starts(self):
        for screen in (":95.0", "host:95", "95", ":"):
            with self.subTest(screen):
                stage = self.stage("stage_up; echo up", SCREEN=screen)
                code, said = stage.ended()
                self.assertEqual(code, 1, said)
                self.assertIn("SCREEN has to be a colon and a number", said)
                self.assertEqual((stage.started("xvfb"), stage.run_folder()), ([], None))

    def test_a_screen_on_which_our_own_server_did_not_start_is_not_ours(self):
        stage = Stage("stage_up; echo up")
        self.addCleanup(stage.close)
        (stage.state / "xvfb-dies").touch()
        code, said = stage.start().ended()
        self.assertEqual(code, 1, said)
        self.assertIn("is not ours", said)
        self.assertEqual(stage.started("chrome"), [], "no window was put on that screen")

    def test_a_port_that_somebody_else_serves_is_refused(self):
        stage = Stage("stage_up; echo up")
        self.addCleanup(stage.close)
        (stage.folder / "theirs").mkdir()
        theirs = subprocess.Popen(["python3", "-m", "http.server", str(stage.port), "--bind", "127.0.0.1", "--directory", stage.folder / "theirs"],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.addCleanup(lambda: (theirs.kill(), theirs.wait()))
        end = time.monotonic() + PATIENCE
        while socket.socket().connect_ex(("127.0.0.1", stage.port)) != 0:
            self.assertLess(time.monotonic(), end, "the other server did not start")
            time.sleep(0.05)
        code, said = stage.start().ended()
        self.assertEqual(code, 1, said)
        self.assertIn(f"port {stage.port} does not serve this run's page", said)
        self.assertEqual(stage.started("chrome"), [])

    def test_a_start_that_fails_ends_nothing_of_another_stage_that_the_shell_knows(self):
        theirs = subprocess.Popen(["sleep", "infinity"])
        self.addCleanup(lambda: (theirs.kill(), theirs.wait()))
        other = pathlib.Path(tempfile.mkdtemp(prefix="stage-other-"))
        self.addCleanup(shutil.rmtree, other, True)
        (other / "pids").write_text(f"{theirs.pid}\n")
        code, said = self.stage("stage_up; echo up", SCREEN=":95.0", STAGE_RUN=str(other), RUN=str(other)).ended()
        self.assertEqual(code, 1, said)
        self.assertIsNone(theirs.poll(), "the program of the other stage was ended")

    def test_a_terminal_and_a_browser_get_neither_the_owners_history_nor_their_desktop(self):
        stage = self.stage("stage_up; term kill 0 0 10 10 bash; echo up; read -r _")
        stage.up()
        end = time.monotonic() + PATIENCE
        while not (stage.state / "xterm.env").exists():
            self.assertLess(time.monotonic(), end, "the terminal did not start")
            time.sleep(0.05)
        got = dict(line.split("=", 1) for line in (stage.state / "xterm.env").read_text().splitlines() if "=" in line)
        self.assertEqual(got.get("HISTFILE"), "")
        self.assertNotIn("WAYLAND_DISPLAY", got)
        self.assertNotIn("DBUS_SESSION_BUS_ADDRESS", got)
        self.assertEqual(got.get("DISPLAY"), stage.env["SCREEN"])

    def test_a_browser_without_a_window_of_its_own_did_not_appear_whatever_else_is_on_the_screen(self):
        stage = Stage("stage_up; echo up")
        self.addCleanup(stage.close)
        (stage.state / "no-window").touch()
        code, said = stage.start().ended()
        self.assertEqual(code, 1, said)
        self.assertIn("the window back did not appear", said)

    def test_a_window_that_was_shut_is_gone_when_shut_returns_and_is_not_signalled_again(self):
        stage = self.stage('stage_up; shut back; if kill -0 "$(cat "$STAGE_RUN/win-back.pid")" 2>/dev/null; then echo runs; else echo gone; fi; echo up; read -r _')
        self.assertEqual(stage.up(), ["gone"])
        folder = stage.run_folder()
        self.assertNotIn((folder / "win-back.pid").read_text().strip(), (folder / "pids").read_text().split())
        self.assertEqual(len((folder / "pids").read_text().split()), 2)

    def test_a_take_has_its_name_only_when_it_is_complete_and_says_what_it_was_made_from(self):
        stage = self.stage('stage_up; take good 1; echo "good $?"; still seen; echo "seen $?"; echo up; read -r _')
        self.assertEqual(stage.up(), ["good 0", "seen 0"])
        takes = stage.run_folder() / "takes"
        self.assertEqual(sorted(one.name for one in takes.iterdir()), ["good.mp4", "good.txt", "seen.png"])
        self.assertRegex((takes / "good.txt").read_text(), r"(?m)^commit:  [0-9a-f]{40}( with changes that are not committed)?$")

    def test_a_take_or_a_picture_that_fails_ends_the_script(self):
        for what, left in (("take cut 1", ["cut.part.mp4"]), ("still cut", ["cut.part.png"])):
            with self.subTest(what):
                stage = self.stage(f"stage_up; {what}; echo went-on", FFMPEG_ENDS="255")
                code, said = stage.ended()
                self.assertEqual(code, 1, said)
                self.assertIn("cut failed", said)
                self.assertNotIn("went-on", said)
                self.assertEqual(sorted(one.name for one in (stage.run_folder() / "takes").iterdir()), left)

    def test_a_take_or_a_picture_whose_screen_died_in_the_middle_gets_no_name_and_ends_the_script(self):
        for what, left in (("take cut 8", ["cut.part.mp4"]), ("still cut", ["cut.part.png"])):
            with self.subTest(what):
                stage = self.stage(f"stage_up; {what}; echo went-on", SCREEN_DIES="1")
                code, said = stage.ended()
                self.assertEqual(code, 1, said)
                self.assertIn("cut failed", said)
                self.assertNotIn("went-on", said)
                self.assertEqual(sorted(one.name for one in (stage.run_folder() / "takes").iterdir()), left)

    def test_a_take_or_a_picture_never_replaces_one_of_the_same_name(self):
        for what, file in (("take one 1", "one.mp4"), ("still one", "one.png")):
            with self.subTest(what):
                stage = self.stage(f'stage_up; {what}; echo first >"$STAGE_RUN/takes/{file}"; {what}; echo went-on')
                code, said = stage.ended()
                self.assertEqual(code, 1, said)
                self.assertIn("is there already: nothing is replaced", said)
                self.assertNotIn("went-on", said)
                self.assertEqual((stage.run_folder() / "takes" / file).read_text(), "first\n")
                self.assertEqual(len((stage.state / "ffmpeg.calls").read_text().splitlines()), 1)

    def test_no_letter_of_the_stage_is_under_24_px_at_1080p(self):
        # docs/DEMO.md, "Rules for the recording". 18 points of a terminal are 24 px at the 96 dpi of the screen.
        style = re.search(r"<style>(.*?)</style>", (RECORD / "frame/frame.html").read_text(), re.S).group(1)
        sizes = [int(size) for size in re.findall(r"(?:font|font-size):[^;}]*?(\d+)px", style)]
        self.assertGreaterEqual(len(sizes), 6)
        self.assertEqual([size for size in sizes if size < 24], [])
        self.assertEqual([size for size in re.findall(r"-fs (\d+)", (RECORD / "lib.sh").read_text()) if int(size) < 18], [])
        # A browser of a person is at 150 % unless its line says otherwise. Only the page behind the windows is at 100 %.
        lib, rehearse = (RECORD / "lib.sh").read_text(), (RECORD / "rehearse.sh").read_text()
        self.assertIn("scale=${8:-1.5}", lib)
        self.assertEqual(re.findall(r"^win .* (?:app|bar) [0-9.]+$", rehearse, re.M), [])


class ThePageBehindTheWindows(unittest.TestCase):
    def test_the_strips_line_counts_only_while_it_is_young(self):
        line = json.dumps({"words": "release-1 | saves: open", "at": 1_000_000})
        cases = [{"file": line, "now": 1_000_300}, {"file": line, "now": 1_005_000}, {"file": line, "now": 1_005_001},
                 {"file": line, "now": 1_042_400}, {"file": json.dumps({"words": "a line without its time"}), "now": 1_000_300},
                 {"file": "{", "now": 1_000_300}, {"file": None, "now": 1_000_300}]
        done = subprocess.run(["node", "-e", IN_NODE, str(RECORD / "frame/frame.html"), json.dumps(cases)], capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(json.loads(done.stdout), [
            ["", "release-1 | saves: open"], ["", "release-1 | saves: open"],
            ["stale", "the strip has no answer for 5 s"], ["stale", "the strip has no answer for 42 s"],
            ["stale", "the strip has no answer"], ["stale", "the strip has no answer"], ["stale", "the strip has no answer"]])


if __name__ == "__main__":
    unittest.main()
