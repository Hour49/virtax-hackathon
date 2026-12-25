"""Tests the recording stage without a screen: `python3 demo/record/test_stage.py` (no Xvfb, no browser, no virtax).

lib.sh and frame/frame.html are the real ones (rehearse.sh has its tests in test_rehearse.py). Xvfb, xdotool, the
browser, xterm, xwininfo, ffmpeg and ffprobe are fakes: they write down that they were started, and stay until somebody ends them. The page's
script runs in node, with a clock that the test sets. `setpriv`, `curl`, `jq`, git and Python's web server are real.

So this says nothing about a real take: only that the stage refuses a screen or a port that is not its own, that its
programs end with it and none of them can hold it, what a terminal and a browser get from the owner's shell, that no
take is replaced or passed off as a newer one or as a longer one, when a take with a sign ends, and when the strip's
line turns red.
"""
import json
import os
import pathlib
import re
import shutil
import signal
import socket
import stat
import subprocess
import tempfile
import threading
import time
import unittest
from unittest import mock

RECORD = pathlib.Path(__file__).resolve().parent
PATIENCE = 60  # seconds for something that has to come. Only a failing test waits that long.
BASH = "#!/usr/bin/env bash\n"
# It has a window of its own unless the test says no, and it takes a moment to go, as a browser does. If the test
# asks for it (state/says-its-end), it writes a line into state/order as the last thing before it ends. With
# state/stays it does not end at a TERM at all, as a browser that hangs.
BROWSER = '''#!/usr/bin/env python3
import os, pathlib, signal, sys, time
state = pathlib.Path(os.environ["FOLDER"]) / "state"
with (state / "chrome.pids").open("a") as file:
    file.write(f"{os.getpid()}\\n")
with (state / "chrome.words").open("a") as file:
    file.write(" ".join(sys.argv[1:]) + "\\n")
window = state / f"window-{os.getpid()}"
if not (state / "no-window").exists():
    window.touch()
def end(*_):
    time.sleep(0.3)
    window.unlink(missing_ok=True)
    if (state / "says-its-end").exists():
        with (state / "order").open("a") as file:
            file.write("browser\\n")
    sys.exit(0)
signal.signal(signal.SIGTERM, signal.SIG_IGN if (state / "stays").exists() else end)
while True:
    signal.pause()
'''
FAKES = {
    # As the real one with -displayfd 3: it says its number there when it is ready. One that can't start says nothing.
    # With state/says-its-end it writes a line into state/order when it is told to end, and only then ends. It can't
    # become the sleep then, so the sleep is its child, and goes with it whatever ends it.
    "tools/usr/bin/Xvfb": BASH + 'echo $$ >>"$FOLDER/state/xvfb.pids"\n[ ! -e "$FOLDER/state/xvfb-dies" ] || exit 1\n'
                                 'if [ -e "$FOLDER/state/says-its-end" ]; then\n'
                                 """    trap 'echo screen >>"$FOLDER/state/order"; exit 0' TERM\n"""
                                 '    setpriv --pdeathsig KILL sleep infinity &\n    echo "${1#:}" >&3\n    wait $!\n    exit 1\nfi\n'
                                 'echo "${1#:}" >&3\nexec sleep infinity\n',
    # `search --onlyvisible --pid PID` finds the window of that program, if it has one. Every other word is done.
    "tools/usr/bin/xdotool": BASH + 'if [ "$1 $2 $3" = "search --onlyvisible --pid" ] && [ -e "$FOLDER/state/window-$4" ]; then echo 1; fi\n',
    "bin/chrome": BROWSER,
    # Windows of other programs are there all the time.
    "bin/xwininfo": BASH + '''printf ' 0x1 "a window of somebody"\\n 0x2 "another"\\n'\n''',
    "bin/xterm": BASH + 'echo "$*" >"$FOLDER/state/xterm.words"\nenv >"$FOLDER/state/xterm.tmp" && mv "$FOLDER/state/xterm.tmp" "$FOLDER/state/xterm.env"\nexec sleep infinity\n',
    # SCREEN_DIES: as the real one when its screen goes away in the middle (tried with a real Xvfb on 24 December 2026,
    # #237): it writes what it has, and ends with 0, or with 187 if it was started with -xerror.
    # With state/film-stays it goes on until a SIGINT, as the real one until its -t, and ends with 255 then. bash
    # starts it with SIGINT ignored, and a bash script can't listen for a signal that it was started without. So that
    # part is Python, which can, as ffmpeg can. It listens before its film is there, as ffmpeg does.
    "bin/ffmpeg": BASH + 'echo "$*" >>"$FOLDER/state/ffmpeg.calls"\necho $$ >>"$FOLDER/state/ffmpeg.pids"\nfor last; do :; done\n'
                         '[ ! -e "$FOLDER/state/film-stays" ] || exec python3 -c "$STAYS" "$last"\necho film >"$last"\n'
                         'if [ -n "${SCREEN_DIES:-}" ]; then case " $* " in *" -xerror "*) exit 187 ;; *) exit 0 ;; esac; fi\nexit "${FFMPEG_ENDS:-0}"\n',
    # The length is the test's: 7 s unless it says otherwise.
    "bin/ffprobe": BASH + 'case "$*" in *format=duration,size*) echo "${FILM_SECONDS-7.000000},4883" ;; *) echo "${FILM_SECONDS-7.000000}" ;; esac\nexit "${FFPROBE_ENDS:-0}"\n',
}
STAYS = '''
import os, pathlib, signal, sys
def end(*_):
    with (pathlib.Path(os.environ["FOLDER"]) / "state/ffmpeg.signals").open("a") as file:
        file.write("INT\\n")
    sys.exit(255)
signal.signal(signal.SIGINT, end)
pathlib.Path(sys.argv[1]).write_text("film\\n")
while True:
    signal.pause()
'''
# The page's own script, with a document, a file and a clock that the test gives it.
IN_NODE = r'''
const fs = require("fs"), vm = require("vm");
const [page, cases] = process.argv.slice(-2);
const script = fs.readFileSync(page, "utf8").match(/<script>([\s\S]*?)<\/script>/)[1];
(async () => {
  const said = [];
  for (const one of JSON.parse(cases)) {
    const words = {textContent: "", className: ""}, clock = {textContent: "", hidden: false};
    const other = {textContent: "", className: "", dataset: {}, replaceChildren() {}, append() {}};
    const world = {
      document: {getElementById: id => (id === "words" ? words : id === "clock" ? clock : other), createElement: () => other},
      fetch: async name => {
        if (name === "layout.txt" && typeof one.layout === "string") return {text: async () => one.layout};
        if (name !== "status.json" || one.file === null) throw new Error("no such file");
        return {json: async () => JSON.parse(one.file), text: async () => one.file};
      },
      setInterval() {}, URLSearchParams,
      Date: class extends Date { static now() { return one.now; } },
    };
    vm.runInNewContext(script, world);
    await world.status();
    await world.layout();
    said.push("layout" in one ? [clock.hidden, clock.textContent !== ""] : [words.className, words.textContent]);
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


def end_now(pid):
    """Kills it. One that has gone by itself since the look at it needs nothing."""
    try:
        os.kill(pid, signal.SIGKILL)
    except ProcessLookupError:
        pass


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
            "DBUS_SESSION_BUS_ADDRESS": "unix:path=/somebody/bus", "STAYS": STAYS} | env
        if rehearse is None:
            self.command = ["bash", "-c", f'. "$1/lib.sh"; trap stage_down EXIT; {commands}', "stage", str(RECORD)]
        else:
            self.command = ["bash", str(RECORD / "rehearse.sh"), *rehearse]
        self.run = None

    def start(self):
        self.run = subprocess.Popen(self.command, env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        return self

    def end_all(self):
        """Ends the script and the film's stand-in. That one is no program of the stage, so nothing else ends it, and
        while it runs it holds what the script writes to: a read of the script's words would never end."""
        if self.run and self.run.poll() is None:
            self.run.kill()
        for pid in self.started("ffmpeg"):
            if alive(pid):
                end_now(pid)

    def up(self, limit=PATIENCE * 3):
        """What the script said before its line `up`. It fails if the script ended before, or did not get there within
        LIMIT seconds: then the script and the film are ended, so that the failure is said and not waited for."""
        said = []
        watch = threading.Timer(limit, self.end_all)
        watch.start()
        try:
            for line in self.run.stdout:
                if line.strip() == "up":
                    return said
                said.append(line.strip())
        finally:
            watch.cancel()
        raise AssertionError(f"the stage did not come up: {said} {self.run.stderr.read()}")

    def ended(self):
        out, err = self.run.communicate(timeout=PATIENCE * 3)
        return self.run.returncode, out + err

    def started(self, what):
        file = self.state / f"{what}.pids"
        return [int(pid) for pid in file.read_text().split()] if file.exists() else []

    def film(self):
        """Waits until the film's stand-in has written its number, and gives the numbers back: none if the script ended
        before, or if no film began within three times PATIENCE."""
        end = time.monotonic() + PATIENCE * 3
        while not self.started("ffmpeg") and self.run.poll() is None and time.monotonic() < end:
            time.sleep(0.05)
        return self.started("ffmpeg")

    def run_folder(self):
        return next(iter(self.stage.glob("run.*")), None)

    def close(self):
        self.end_all()
        if self.run:
            self.run.communicate()
        folder = self.run_folder()
        listed = [int(pid) for pid in (folder / "pids").read_text().split()] if folder and (folder / "pids").exists() else []
        for pid in {*listed, *self.started("xvfb"), *self.started("chrome")}:
            if alive(pid):
                end_now(pid)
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

    def test_when_stage_down_returns_each_of_its_programs_has_ended(self):
        # After the real rehearsal the screen and ten programs were still there for a moment, and stage_up refuses while
        # the screen is there. Here the screen and the browser each write a line as the last thing before they end, and
        # the script writes its own after stage_down. A stage_down that waits puts theirs first, whatever the speed.
        stage = Stage('stage_up; stage_down; echo down >>"$FOLDER/state/order"; echo up; read -r _ || true')
        self.addCleanup(stage.close)
        (stage.state / "says-its-end").touch()
        stage.start().up()
        order = (stage.state / "order").read_text().split()
        self.assertEqual((sorted(order[:-1]), order[-1:]), (["browser", "screen"], ["down"]), order)

    def test_a_program_that_does_not_end_at_its_signal_is_killed_and_said_and_holds_neither_shut_nor_stage_down(self):
        # Without a limit the script, and its EXIT trap, would wait for a browser that hangs for ever. Here this test
        # would end in an error after three minutes.
        for what in ("stage_down", "shut back"):
            with self.subTest(what):
                stage = Stage(f"stage_up; {what}; echo returned", STAGE_PATIENCE="1")
                self.addCleanup(stage.close)
                (stage.state / "stays").touch()
                code, said = stage.start().ended()
                self.assertEqual(code, 0, said)
                self.assertIn("returned", said)
                browser, = stage.started("chrome")
                self.assertIn(f"record: program {browser} did not end within 1 s of its TERM, so it is killed", said)
                self.assertFalse(alive(browser))
                self.assertEqual(said.count("so it is killed"), 1, "the screen and the web server ended at their TERM")

    def test_a_number_in_the_list_that_is_not_a_running_program_of_this_script_is_never_signalled(self):
        # A number can be somebody else's by the time the stage ends: here it is a program of the test, written into
        # the stage's list. Without the rule it gets a TERM before stage_down returns, and is all but always gone here.
        theirs = subprocess.Popen(["sleep", "infinity"])
        self.addCleanup(lambda: (theirs.kill(), theirs.wait()))
        stage = self.stage(f'stage_up; echo {theirs.pid} >"$STAGE_RUN/win-theirs.pid"; shut theirs; echo {theirs.pid} >>"$STAGE_RUN/pids"; stage_down; echo up; read -r _ || true')
        self.assertEqual(stage.up(), [])
        self.assertIsNone(theirs.poll(), "a program that the stage did not start was ended")

    def test_in_a_pipe_or_in_brackets_stage_down_and_shut_end_nothing_say_so_and_fail(self):
        # bash's list of children is empty there. Until 24 December 2026 both returned 0 and the browser still ran.
        stage = self.stage('stage_up; ( stage_down ); echo "brackets $?"; stage_down | cat; echo "pipe ${PIPESTATUS[0]}"; '
                           '( shut back ); echo "shut $?"; echo up; read -r _')
        self.assertEqual(stage.up(), ["brackets 1", "pipe 1", "shut 1"])
        folder = stage.run_folder()
        listed = (folder / "pids").read_text().split()
        self.assertEqual(len(listed), 3)
        self.assertIn((folder / "win-back.pid").read_text().strip(), listed)
        self.assertEqual([pid for pid in listed if not alive(int(pid))], [])
        code, said = stage.ended()
        self.assertEqual(said.count("record: stage_down and shut end nothing in a pipe or in ( )"), 3, said)
        self.assertEqual(gone([int(pid) for pid in listed]), [])

    def test_the_tests_own_end_takes_a_program_that_went_between_the_look_and_the_kill(self):
        # The script is killed first, and its programs go with it (--pdeathsig). One of them ended between the look
        # and the kill, and a green test was red: once in three whole runs on a busy computer, 24 December 2026.
        # Nothing is signalled here: the look says "runs" and the kill says "no such program", as it was then.
        stage = Stage("true")
        (stage.state / "chrome.pids").write_text("4000000\n")
        (stage.state / "ffmpeg.pids").write_text("4000001\n")
        with mock.patch(f"{__name__}.alive", return_value=True), mock.patch("os.kill", side_effect=ProcessLookupError) as kill:
            stage.close()
        self.assertEqual(sorted(call.args for call in kill.call_args_list), [(4000000, signal.SIGKILL), (4000001, signal.SIGKILL)])
        self.assertFalse(stage.folder.exists())

    def test_a_take_whose_seconds_are_no_whole_number_is_refused_before_it_records(self):
        # `take cut 1:00` with a film of 7 s got its name: ffmpeg read a minute, and the comparison read a word.
        # One stage for the four spellings: three in brackets, which end only their own shell, and the last ends the script.
        stage = self.stage('stage_up; for seconds in 1:00 7.5 0; do (take cut "$seconds"); echo "in brackets: $?"; done; take cut soon; echo went-on')
        code, said = stage.ended()
        self.assertEqual(code, 1, said)
        for seconds in ("1:00", "7.5", "0", "soon"):
            self.assertIn(f"record: the take cut wants a whole number of seconds, not '{seconds}'", said)
        self.assertEqual(said.count("in brackets: 1"), 3, said)
        self.assertNotIn("went-on", said)
        self.assertEqual(sorted(one.name for one in (stage.run_folder() / "takes").iterdir()), [])
        self.assertFalse((stage.state / "ffmpeg.calls").exists())

    def test_a_stage_that_does_not_come_up_is_said_within_the_limit_also_while_a_film_holds_its_words(self):
        # A red test for the sign stood for ever: the film's stand-in holds what the script writes to.
        stage = Stage('stage_up; take long 3600 "$FOLDER/state/a-sign-that-never-comes"; echo up')
        self.addCleanup(stage.close)
        (stage.state / "film-stays").touch()
        # The limit begins only when the film runs: on a busy computer a stage that needs longer than the limit would
        # be ended before there is a film, and this test would be green whatever `end_all` does with it.
        film = stage.start().film()
        self.assertEqual(len(film), 1, "the film has to run before the limit begins")
        with self.assertRaisesRegex(AssertionError, "the stage did not come up"):
            stage.up(limit=5)
        self.assertEqual(gone(film), [])

    def test_a_rate_or_a_patience_that_is_no_whole_number_is_refused_before_anything_starts(self):
        # Letters of a terminal under 18 points are under 24 px (docs/DEMO.md, "Rules for the recording").
        for name, value in (("STAGE_RATE", "fast"), ("STAGE_RATE", "0"), ("STAGE_RATE", "29.97"), ("STAGE_PATIENCE", "soon"),
                            ("STAGE_TERM_POINTS", "17"), ("STAGE_TERM_POINTS", "9"), ("STAGE_TERM_POINTS", "large"), ("STAGE_TERM_POINTS", "24.5")):
            with self.subTest(name=name, value=value):
                stage = self.stage("stage_up; echo up", **{name: value})
                code, said = stage.ended()
                self.assertEqual(code, 1, said)
                self.assertIn(f"{name} has to be a whole number", said)
                self.assertEqual((stage.started("xvfb"), stage.run_folder()), ([], None))
        stage = self.stage("stage_up; echo up", STAGE_POINTER="no")
        code, said = stage.ended()
        self.assertEqual(code, 1, said)
        self.assertIn("STAGE_POINTER has to be 0 or 1", said)
        self.assertEqual((stage.started("xvfb"), stage.run_folder()), ([], None))

    def test_a_terminals_letters_and_the_pointer_of_a_take_are_as_asked_and_as_always_without_a_word(self):
        for env, points, pointer in (({}, "18", "1"), ({"STAGE_TERM_POINTS": "24", "STAGE_POINTER": "0"}, "24", "0")):
            with self.subTest(points=points):
                stage = self.stage("stage_up; term lines 0 0 10 10 bash; take one 1; still one; echo up; read -r _", **env)
                stage.up()
                end = time.monotonic() + PATIENCE
                while not (stage.state / "xterm.env").exists():
                    self.assertLess(time.monotonic(), end, "the terminal did not start")
                    time.sleep(0.05)
                self.assertIn(f" -fs {points} ", (stage.state / "xterm.words").read_text())
                take, still = (stage.state / "ffmpeg.calls").read_text().splitlines()
                self.assertIn(f" -draw_mouse {pointer} ", take)
                self.assertIn(f" -draw_mouse {pointer} ", still)

    def test_the_profiles_go_where_STAGE_PROFILES_says_one_folder_for_each_run_and_the_browser_gets_its_extra_words(self):
        stage = self.stage("stage_up; echo up; read -r _ || true")
        stage.up()
        self.assertIn(f"--user-data-dir={stage.run_folder()}/profile-back ", (stage.state / "chrome.words").read_text())
        elsewhere = pathlib.Path(tempfile.mkdtemp(prefix="stage-profiles-"))
        self.addCleanup(shutil.rmtree, elsewhere, True)
        stage = self.stage("stage_up; echo up; read -r _ || true", STAGE_PROFILES=str(elsewhere), STAGE_BROWSER_WORDS="--one-more --and=another")
        stage.up()
        run = stage.run_folder()
        words = (stage.state / "chrome.words").read_text()
        self.assertIn(f"--user-data-dir={elsewhere}/{run.name}/profile-back ", words)
        self.assertRegex(words, r" --one-more --and=another --app=http://127\.0\.0\.1:\d+/frame\.html$")
        self.assertTrue((elsewhere / run.name / "profile-back").is_dir())
        self.assertEqual(stat.S_IMODE((elsewhere / run.name).stat().st_mode), 0o700, "the profiles have the people's cookies")
        self.assertFalse((run / "profile-back").exists())

    def test_a_take_has_its_name_only_when_it_is_complete_and_says_what_it_was_made_from(self):
        stage = self.stage('stage_up; take good 1; echo "good $? $STAGE_TAKE"; still seen; echo "seen $?"; echo up; read -r _')
        said = stage.up()
        takes = stage.run_folder() / "takes"
        self.assertEqual(said, [f"good 0 {takes}/good.mp4", "seen 0"])
        self.assertEqual(sorted(one.name for one in takes.iterdir()), ["good.mp4", "good.txt", "seen.png"])
        self.assertRegex((takes / "good.txt").read_text(), r"(?m)^commit:  [0-9a-f]{40}( with changes that are not committed)?$")
        self.assertRegex((takes / "good.txt").read_text(), r"(?m)^length:  7\.000000 s$")

    def test_what_a_take_asks_of_ffmpeg_beside_a_live_run(self):
        # Pieces that can be read after a cut, no key of the script's input, and a rate and a preset that leave the
        # processors to the run. What ffmpeg makes of these words is not seen here: README.md says what was tried.
        for env, rate, preset, key in (({}, "20", "ultrafast", "40"), ({"STAGE_RATE": "15", "STAGE_PRESET": "veryfast"}, "15", "veryfast", "30")):
            with self.subTest(rate=rate):
                stage = self.stage("stage_up; take one 1; still one; echo up; read -r _", **env)
                stage.up()
                take, still = (stage.state / "ffmpeg.calls").read_text().splitlines()
                for words in ("-nostdin ", " -xerror ", f" -framerate {rate} ", " -t 1 ", f" -preset {preset} ", f" -g {key} ", " -movflags +frag_keyframe+empty_moov+default_base_moof -flush_packets 1 "):
                    self.assertIn(words, take)
                self.assertIn("-nostdin ", still)

    def signed(self, **env):
        """A take `long` of an hour at most that waits for its sign, and gets it once its film is there. Gives the stage
        and the folder of its takes."""
        stage = Stage('stage_up; take long 3600 "$FOLDER/state/sign"; echo "long $?"; echo up; read -r _', **env)
        self.addCleanup(stage.close)
        (stage.state / "film-stays").touch()
        stage.start()
        takes = None
        end = time.monotonic() + PATIENCE
        while takes is None or not (takes / "long.part.mp4").exists():
            self.assertLess(time.monotonic(), end, "the take did not begin")
            time.sleep(0.05)
            takes = stage.run_folder() / "takes" if stage.run_folder() else None
        self.assertFalse((stage.state / "ffmpeg.signals").exists(), "ended before its sign")
        (stage.state / "sign").touch()
        return stage, takes

    def test_a_take_with_a_sign_ends_when_the_sign_is_there_and_is_complete(self):
        for seconds in ("7.000000", "0.4"):
            with self.subTest(seconds=seconds):
                stage, takes = self.signed(FILM_SECONDS=seconds)
                self.assertEqual(stage.up(), ["long 0"])
                self.assertEqual((stage.state / "ffmpeg.signals").read_text(), "INT\n")
                self.assertEqual(sorted(one.name for one in takes.iterdir()), ["long.mp4", "long.txt"])

    def test_a_take_with_a_sign_and_a_film_of_no_length_gets_no_name(self):
        stage, takes = self.signed(FILM_SECONDS="0.000000")
        code, said = stage.ended()
        self.assertEqual(code, 1, said)
        self.assertIn("the take long is '0.000000' s long", said)
        self.assertEqual(sorted(one.name for one in takes.iterdir()), ["long.part.mp4"])

    def test_a_sign_that_is_there_before_the_take_begins_is_refused_and_nothing_is_recorded(self):
        # With the real ffmpeg such a take was 0.6 s long and got its name (take-real-1, 24 December 2026).
        stage = self.stage('stage_up; touch "$FOLDER/state/sign"; take early 60 "$FOLDER/state/sign"; echo went-on')
        code, said = stage.ended()
        self.assertEqual(code, 1, said)
        self.assertIn("the sign of the take early is there before the take begins", said)
        self.assertNotIn("went-on", said)
        self.assertFalse((stage.state / "ffmpeg.calls").exists())
        self.assertEqual(list((stage.run_folder() / "takes").iterdir()), [])

    def test_a_take_that_ends_without_its_sign_keeps_what_there_is_and_ends_the_script(self):
        # The fake ends by itself with 0, as the real one after its -t.
        stage = self.stage('stage_up; take long 1 "$FOLDER/state/never"; echo went-on')
        code, said = stage.ended()
        self.assertEqual(code, 1, said)
        self.assertIn("the take long ended after 1 s without its sign", said)
        self.assertNotIn("went-on", said)
        self.assertEqual(sorted(one.name for one in (stage.run_folder() / "takes").iterdir()), ["long.part.mp4"])

    def test_a_take_that_is_shorter_than_asked_or_cannot_be_read_gets_no_name(self):
        # ffmpeg ended with 0 in each of these.
        for what, env, why in (("take cut 60", {}, "the take cut is '7.000000' s long"), ("take cut 7", {"FILM_SECONDS": "6.4"}, "the take cut is '6.4' s long"),
                               ("take cut 7", {"FFPROBE_ENDS": "1"}, "the take cut can't be read"), ("take cut 7", {"FILM_SECONDS": "N/A"}, "the take cut is 'N/A' s long")):
            with self.subTest(what=what, env=env):
                stage = self.stage(f"stage_up; {what}; echo went-on", **env)
                code, said = stage.ended()
                self.assertEqual(code, 1, said)
                self.assertIn(why, said)
                self.assertNotIn("went-on", said)
                self.assertEqual(sorted(one.name for one in (stage.run_folder() / "takes").iterdir()), ["cut.part.mp4"])
        code, said = self.stage("stage_up; take whole 7; echo went-on", FILM_SECONDS="6.6").ended()
        self.assertEqual((code, said.strip()), (0, "went-on"))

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
        # A browser of a person is at 150 % unless its line says otherwise. Only the page behind the windows is at 100 %.
        lib, rehearse = (RECORD / "lib.sh").read_text(), (RECORD / "rehearse.sh").read_text()
        # A terminal has 18 points unless a script asks for more: stage_up refuses less (tested above).
        self.assertEqual(re.findall(r"-fs (\S+)", lib), ['"$STAGE_TERM_POINTS"'])
        self.assertIn("STAGE_TERM_POINTS=${STAGE_TERM_POINTS:-18}\n", lib)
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

    def test_the_clock_is_there_unless_the_layout_says_clock_no(self):
        # Each answer: whether the clock is hidden, and whether it has a time written in it.
        cases = [{"file": None, "now": 1_000_300, "layout": layout} for layout in ("n1=The run&s1=One run", "n1=The run&s1=One run&clock=no", "clock=yes", "")]
        done = subprocess.run(["node", "-e", IN_NODE, str(RECORD / "frame/frame.html"), json.dumps(cases)], capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(json.loads(done.stdout), [[False, True], [True, True], [False, True], [False, True]])


if __name__ == "__main__":
    unittest.main()
