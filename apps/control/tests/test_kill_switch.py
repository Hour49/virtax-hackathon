"""Tests how kill-switch-live.sh holds, kills and starts again: `python3 apps/control/tests/test_kill_switch.py`.

kill_switch/kill.sh, live-helpers.sh, saves-helpers.sh and ledger.py are the real ones, and `control` is a real process that is
really killed. The database, virtax and the owner are stand-ins. So this says nothing about virtax, and nothing about the two
triggers: crates/adapters/postgres/tests/cases/concurrency.rs runs those in a real Postgres.
"""
import json
import os
import pathlib
import re
import shutil
import sqlite3
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
SCHEMA = HERE.parents[2] / "crates/adapters/sqlite/src/schema.sql"
STEPS = ["take the point", "change the database", "switch", "let saves in"]
SCRIPT = r"""set -euo pipefail
HERE=$1 work=$2 bin=$2/bin PUBLIC=127.0.0.1:1 OWNER=teacher-2 RUN=kill-x LONGEST=${LONGEST:-20}
die() { echo "die: $*"; exit 1; }
trap 'kill -9 $control $events $watcher 2>/dev/null || true; touch "$work/answers.stop"; rm -f "$work/lock"' EXIT
. "$HERE/live-helpers.sh"
. "$HERE/saves-helpers.sh"
. "$HERE/take-hooks.sh"
. "$HERE/kill_switch/kill.sh"
does() { echo "$*" >>"$work/calls"; }
sleep() { command sleep 0.02; }
program=program_
program_() { case $1 in owner-begins) does begins; touch "$work/begun"; echo "begun: 200 Updates · Wishtree" ;; esac; }
# One database, and a second one as soon as the update has its copy.
live_database() { echo db-1; if [ -n "${NO_ANSWER:-}" ] && [ -e "$work/begun" ]; then echo no-answer; return 1; fi; [ ! -e "$work/begun" ] || [ -n "${NO_COPY:-}" ] || echo db-copy; }
is_alive() { kill -0 "$control" 2>/dev/null; }
# The lock is a file. The statement of `control` waits while it is there.
vx() {
    case "$1 $2" in
    "cluster events") [ -z "${NO_EVENTS:-}" ] || { echo "no answer" >&2; return 1; }; exec tail -n +1 -f "$work/happens" ;; # `exec`, so that a kill of this ends `tail`
    "machine get") does "looks at $3, control is $(state)"; at=$(<"$work/machine"); [ -z "${GOES_ON:-}" ] || is_alive || at="running running"
        echo "{\"phase\": \"${at% *}\", \"wanted\": \"${at#* }\"}" ;;
    *) is_held_here ;;
    esac
}
state() { if is_alive; then sed 's/.*) \(.\).*/\1/' "/proc/$control/stat"; else echo dead; fi; }
is_held_here() { touch "$work/lock"; while [ -e "$work/lock" ]; do command sleep 0.02; done; }
sql() {
    case $2 in
    *"CREATE FUNCTION"*) does "trigger on $(sed -n 's/.*BEFORE UPDATE ON \([a-z]*\).*/\1/p' <<<"$2") in $1" ;;
    *pg_terminate_backend*) does "lets go of $1, control is $(is_alive && echo alive || echo dead)"; rm -f "$work/lock" ;;
    *"NOT granted"*)
        if [ -n "${NEVER_WAITS:-}" ] || [ ! -e "$work/lock" ] || { [ -n "${STATEMENT_ENDS:-}" ] && [ -z "$control" ]; }; then echo 0; else echo 1; fi ;;
    *granted*) [ -e "$work/lock" ] && echo 1 || echo 0 ;;
    *concat_ws*) echo "$ROW" ;;
    esac
}
touch "$work/happens"
start_control
ready
"""


def ledger(file, at="switch", state="started", safety="safe"):
    """A ledger with a switch that has come to this step."""
    on = sqlite3.connect(file)
    on.executescript(SCHEMA.read_text())
    number = STEPS.index(at)
    states = [{"done": None}] * number + [state] + ["waiting"] * (len(STEPS) - number - 1)
    steps = [{"name": name, "state": one} for name, one in zip(STEPS, states)]
    on.execute("INSERT INTO operations (id, kind, state, rest) VALUES ('s', 'updates/switch', 'open', ?)", [json.dumps({"steps": steps})])
    on.execute("INSERT INTO operations (id, kind, state, rest) VALUES ('t', 'another', 'open', '{}')")
    old = {"build": "b", "safety": safety} if safety else None
    on.execute("INSERT INTO updates (id, state, rest) VALUES ('u', 'done', ?)", [json.dumps({"versions": {"this-week": {"old_version": old}}})])
    for name, its in (("a", "running"), ("b", "gone"), ("c", "running")):
        on.execute("INSERT INTO machines (id, state, operation, rest) VALUES (?, ?, 'o', '{}')", [name, its])
    on.commit()
    on.close()


def run(commands, control="trap 'exit 0' TERM; echo ready; while :; do sleep 0.02; done", at="switch", **env):
    with tempfile.TemporaryDirectory(prefix="kill-switch-") as name:
        work = pathlib.Path(name)
        (work / "bin").mkdir()
        (work / "killed").mkdir()
        # `control` is a copy of bash, so that the process has this file as its program, and its profile is what it runs.
        shutil.copy(shutil.which("bash"), work / "bin/control")
        (work / "live.json").write_text(control)
        ledger(work / "live.ledger", at)
        ledger(work / "later.ledger", "let saves in")
        done = subprocess.run(["bash", "-c", f"{SCRIPT}{commands}\necho \"failed: $failed\"", "bash", str(HERE), str(work)], text=True, timeout=60,
                              env={"PATH": "/usr/bin:/bin", "ROW": "release-1 f 1 0"} | env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        calls = work / "calls"
        return done.stdout, calls.read_text().splitlines() if calls.exists() else []


BEFORE = 'begins_and_is_killed before switch "release-1 f 1 0"'


class Kill(unittest.TestCase):
    def test_it_holds_then_kills_then_lets_go_and_then_starts_control(self):
        said, calls = run(f"{BEFORE}\nstarts_again\nis_alive && echo 'control runs'")
        self.assertIn("control runs\nfailed: 0\n", said)
        self.assertEqual(calls, ["begins", "trigger on release in db-1", "lets go of db-1, control is dead"], said)
        self.assertLess(said.index('THE SCRIPT HOLDS THE DATABASE at the step "switch"'), said.index("control ended by kill -9"))
        self.assertLess(said.index("control ended by kill -9"), said.index("THE SCRIPT STARTS control AGAIN"))

    def test_the_second_kill_has_its_own_trigger_and_step(self):
        said, calls = run('begins_and_is_killed after "let saves in" "release-2 f 1 0"', at="let saves in", ROW="release-2 f 1 0")
        self.assertIn("failed: 0\n", said)
        self.assertIn("trigger on gate in db-1", calls)

    def test_the_ledger_of_each_kill_is_kept(self):
        # Between the two kills the ledger comes to the second step, as in the live run.
        said, _ = run(f"""{BEFORE}
starts_again
stop_answers
cp "$work/later.ledger" "$work/live.ledger"
rm "$work/begun"
ROW="release-2 f 1 0"
begins_and_is_killed after "let saves in" "release-2 f 1 0"
for one in before after; do echo "$one: $(python3 "$HERE/kill_switch/ledger.py" "$work/killed/$one/live.ledger" step)"; done""")
        self.assertIn("before: switch: started\nafter: let saves in: started\nfailed: 0\n", said)

    # A run that ends at once sets the stop before the part in the background has done anything. The owner's stand-in ends that part, so that
    # this test ends without the repair too.
    def test_a_stop_that_was_there_first_counts(self):
        said, calls = run("""program_() { does asks; exit 1; }
touch "$work/answers.stop"
answers_questions
echo 'it ended'""")
        self.assertIn("it ended\nfailed: 0\n", said)
        self.assertEqual(calls, [])

    def test_an_older_stop_does_not_keep_the_next_update_from_its_answers(self):
        said, _ = run(f"""touch "$work/answers.stop"
{BEFORE}
[ -e "$work/answers.stop" ] || echo 'nothing stops it'""")
        self.assertIn("nothing stops it\nfailed: 0\n", said)

    # Nobody can write into the old file, so the new `control` never comes to it, however quick it is.
    def test_the_ready_of_the_control_before_does_not_count(self):
        said, calls = run("""stop_control
chmod a-w "$work/control.out"
start_control
ready
echo 'ready again'""", control=COUNTS)
        self.assertIn("ready again\nfailed: 0\n", said)
        self.assertEqual(calls, ["control starts", "control starts"], said)

    def test_a_kill_somewhere_else_is_red(self):
        for why, red, options in (("another row", "the columns of this step", {"ROW": "release-1 t 0 1"}),
                                  ("another step in the ledger", "the ledger was at this step", {"at": "change the database"}),
                                  ("the statement had ended by itself", "still waited after the kill", {"STATEMENT_ENDS": "yes"})):
            with self.subTest(why):
                said, _ = run(BEFORE, **options)
                self.assertRegex(said, f"FAILED  .*{red}")
                self.assertIn("failed: 1\n", said)

    def test_nothing_is_killed_when_nothing_is_held(self):
        over = "echo ready; while :; do [ ! -e \"${0%/*}/begun\" ] || echo 'the update is over' >&2; sleep 0.02; done"
        for why, says, options in (("the update went through", "the update is over, and nothing was held", {"control": over, "NEVER_WAITS": "yes"}),
                                   ("control has ended", "control has ended by itself", {"control": "echo ready; sleep 0.3", "NEVER_WAITS": "yes"}),
                                   ("there is never a copy", "not in time: is_copied", {"NO_COPY": "yes", "LONGEST": "1"}),
                                   ("virtax does not say what is there", "not in time: is_copied", {"NO_ANSWER": "yes", "LONGEST": "1"}),
                                   ("the switch does not come in time", "not in time: is_held", {"NEVER_WAITS": "yes", "LONGEST": "1"})):
            with self.subTest(why):
                said, calls = run(BEFORE, **options)
                self.assertIn(says, said)
                self.assertNotIn("control ended by kill -9", said)
                self.assertNotIn("lets go of db-1, control is dead", calls)


# `control` in a switch, as far as virtax's events show it. It never goes on by itself, so no test depends on who is quicker. LATE: virtax
# told us only when the machine ran again. OVER: nobody told us, and the update went through. NEVER: the
# switch does not come. FORGETS: the next start doesn't wake it. LATER: it does, and virtax tells us a moment after we could ask.
PAUSES = r"""w=${0%/*}; trap 'exit 0' TERM
says() { echo '{"what":"machine-phase","machine":"'$1'","to":"'$2'","time":"2026-12-28T19:00:0'$3'.250000000Z"}' >>"$w/happens"; }
[ ! -e "$w/begun" ] || [ -n "${FORGETS:-}" ] || { echo running running >"$w/machine"
    if [ -n "${LATER:-}" ]; then { until [ -e "$w/answers.stop" ]; do sleep 0.02; done; sleep 0.3; says db-1 running 3; } & else says db-1 running 3; fi; }
again=$([ ! -e "$w/begun" ] || echo yes)
echo ready
until [ -e "$w/begun" ]; do sleep 0.02; done
[ -z "${OVER:-}" ] || { echo 'the update is over' >&2; again=yes; }
[ -n "$again" ] || [ -n "${NEVER:-}" ] || { echo ${LATE:-paused paused} >"$w/machine"; says db-copy paused 1; says db-1 paused 1; }
while :; do sleep 0.02; done"""
IN_THE_PAUSE = "begins_and_is_killed_in_the_pause\nstarts_again\nstop_answers\nwent_on"


class KillInThePause(unittest.TestCase):
    def test_it_stops_then_looks_then_kills_and_the_next_start_lets_the_machine_go_on(self):
        said, calls = run(f"{IN_THE_PAUSE}\npython3 \"$HERE/kill_switch/ledger.py\" \"$work/killed/pause/live.ledger\" step", control=PAUSES, at="take the point")
        self.assertIn("take the point: started\nfailed: 0\n", said)
        self.assertEqual(calls, ["begins", "looks at db-1, control is T", "looks at db-1, control is dead"], said)
        order = [said.index(one) for one in ("THE SCRIPT STOPPED control FIRST (SIGSTOP)", "control ended by kill -9", 'the ledger was at "take the point: started"',
                                             "THE SCRIPT STARTS control AGAIN", "it stood still for 2000 ms, by virtax's clock")]
        self.assertEqual(order, sorted(order))

    def test_the_last_event_may_still_be_on_its_way(self):
        """On a slow computer the script asked before it had come, and called a good run red."""
        said, _ = run(IN_THE_PAUSE, control=PAUSES, at="take the point", LATER="yes")
        self.assertIn("it stood still for 2000 ms, by virtax's clock\n", said)
        self.assertIn("failed: 0\n", said)

    def test_a_kill_that_comes_too_late_is_not_hit_and_never_passes(self):
        for why, killed, options in (("the machine runs again", False, {"LATE": "running running"}), ("the machine is on its way", False, {"LATE": "paused running"}),
                                     ("nobody heard it", False, {"OVER": "yes"}), ("the switch was further", True, {"at": "change the database"})):
            with self.subTest(why):
                said, _ = run(IN_THE_PAUSE, **{"control": PAUSES, "at": "take the point"} | options)
                self.assertIn("die: NOT HIT, so this run says nothing", said)
                self.assertEqual("control ended by kill -9" in said, killed, said)
                self.assertNotIn("STARTS control AGAIN", said)
                self.assertNotIn("failed: 0", said)

    def test_a_machine_that_nobody_or_somebody_else_wakes_is_red(self):
        for red, options in (("after the kill the machine of the database still stands still", {"GOES_ON": "yes"}),
                             ("the machine of the database stood still once, and went on", {"FORGETS": "yes", "LAST_NEWS": "1"})):
            with self.subTest(red):
                said, _ = run(IN_THE_PAUSE, control=PAUSES, at="take the point", **options)
                self.assertRegex(said, f"FAILED  {red}")
                self.assertIn("failed: 1\n", said)

    def test_it_waits_for_as_long_as_the_machine_has_not_stood_still(self):
        said, calls = run(IN_THE_PAUSE, control=PAUSES, NEVER="yes", LONGEST="1")
        self.assertIn("die: not in time: is_stopped", said)
        self.assertEqual(calls, ["begins"], said)

    def test_without_the_events_of_virtax_it_ends(self):
        said, _ = run(IN_THE_PAUSE, control=PAUSES, NO_EVENTS="yes")
        self.assertRegex(said, "die: nobody hears virtax's events any more: (?s:.*)no answer")
        self.assertNotIn("control ended by kill -9", said)

    def test_only_the_pause_of_this_machine_stops_the_program_and_only_once(self):
        pause = {"what": "machine-phase", "machine": "db-1", "to": "paused"}
        others = [json.dumps(pause | change) for change in ({"machine": "db-2"}, {"to": "running"}, {"what": "another"})] + ["error: no answer", "[]"]
        for lines, stops in ((others, False), ([*others, json.dumps(pause), json.dumps(pause | {"at": 2})], True)):
            with self.subTest(stops=stops), tempfile.TemporaryDirectory() as folder, subprocess.Popen(["sleep", "60"]) as program:
                try:
                    subprocess.run(["python3", HERE / "kill_switch/stops_at_the_pause.py", str(program.pid), "db-1", f"{folder}/events", f"{folder}/stopped"],
                                   input="".join(f"{line}\n" for line in lines), text=True, check=True, timeout=30)
                    self.assertEqual(pathlib.Path(folder, "events").read_text().splitlines(), lines)
                    stopped = pathlib.Path(folder, "stopped")
                    self.assertEqual(stopped.read_text() if stopped.exists() else None, f"{lines[-2]}\n" if stops else None)
                    if stops:
                        self.assertTrue(os.WIFSTOPPED(os.waitpid(program.pid, os.WUNTRACED)[1]))
                finally:
                    program.kill()


# demo/record/kill-take.sh, as far as the run sees it. ENTER and DARK can be left out.
FILMED = f"""TAKE_FACTS=$work/facts TAKE_KILL_SECONDS=1 TAKE_DARK_SECONDS=1 TAKE_END_SECONDS=1; mkdir "$TAKE_FACTS"
sees() {{ until [ -e "$TAKE_FACTS/$1" ]; do [ ! -e "$work/answers.stop" ] || exit 0; command sleep 0.02; done; }}
# One save gets its answer before Enter. Another one is under way, and it ends in the moment in which `control` does.
dies_with_a_save() {{
    echo "$(cat "$TAKE_FACTS/run.json.at") $(ms) save-pupil-1-1 saved" >>"$work/saves"
    kill -9 "$1"
    while [ -e "/proc/$1" ] && ! grep -q ') Z' "/proc/$1/stat" 2>/dev/null; do :; done
    echo "$(cat "$TAKE_FACTS/run.json.at") $(ms) save-pupil-2-1 unknown" >>"$work/saves"
}}
takes() {{
    sees run.json; ms >"$TAKE_FACTS/run.json.at"; touch "$TAKE_FACTS/ready"; sees held; does "the take sees held"
    [ -z "${{COMPLETE_ANYWAY:-}}" ] || {{ sees lost; echo complete >"$TAKE_FACTS/filmed"; exit 0; }}
    [ -n "${{NO_ENTER:-}}" ] || dies_with_a_save "$(jq -r .control "$TAKE_FACTS/run.json")"
    sees dead; [ -z "${{NO_DARK:-}}" ] || exit 0
    until grep -q "^lets go" "$work/calls"; do [ ! -e "$work/answers.stop" ] || exit 0; command sleep 0.02; done
    does "the browser is dark"; touch "$TAKE_FACTS/dark"
    sees back; does "the take sees back"; echo complete >"$TAKE_FACTS/filmed"
}}
takes & kill_gets_ready
{BEFORE}
starts_again
take_is_over
[ ! -e "$work/saves" ] || echo "under way: $(under_way)"
is_alive && echo 'control runs'"""
COUNTS = "echo 'control starts' >>\"${0%/*}/calls\"; trap 'exit 0' TERM; echo ready; while :; do sleep 0.02; done"


class Filmed(unittest.TestCase):
    def test_the_terminal_kills_and_control_starts_only_when_the_browser_has_shown_its_error(self):
        said, calls = run(FILMED, control=COUNTS)
        self.assertIn("the kill came from the terminal in the film", said)
        self.assertIn("control runs\nfailed: 0\n", said)
        self.assertIn("under way: 1\n", said)
        self.assertEqual(calls, ["control starts", "begins", "trigger on release in db-1", "the take sees held", "lets go of db-1, control is dead",
                                 "the browser is dark", "control starts", "the take sees back"], said)

    def test_without_enter_the_script_kills_and_only_the_film_is_red(self):
        said, calls = run(FILMED, control=COUNTS, NO_ENTER="yes")
        self.assertIn("not within 1 seconds: Enter came", said)
        self.assertNotIn("the kill came from the terminal", said)
        self.assertRegex(said, "FAILED  the film of this run")
        self.assertIn("control runs\nfailed: 1\n", said)
        self.assertNotIn("the take sees back", calls)

    def test_a_take_that_was_given_up_is_red_also_if_it_says_that_its_film_is_complete(self):
        said, _ = run(FILMED, control=COUNTS, COMPLETE_ANYWAY="yes")
        self.assertIn("not within 1 seconds: Enter came", said)
        self.assertRegex(said, "FAILED  the film of this run")
        self.assertIn("control runs\nfailed: 1\n", said)

    def test_a_browser_that_never_shows_its_error_does_not_keep_control_down(self):
        said, _ = run(FILMED, control=COUNTS, NO_DARK="yes")
        self.assertIn("the browser showed its error page. The test program presses", said)
        self.assertRegex(said, "FAILED  the film of this run")
        self.assertIn("control runs\nfailed: 1\n", said)


class After(unittest.TestCase):
    STANDS = """live=db-1 killed=2000000000000; stop_control
some_saves() { :; }; stop_savers() { :; }; nothing_lost() { does "nothing_lost $1"; }
live_database() { echo "$NOW"; }
printf '%s\\n' "$SAVES" >"$work/saves"
stands "after it" "release-1 t 0 1" another"""
    GOOD = {"NOW": "db-2", "ROW": "release-1 t 0 1", "SAVES": "1999999999000 2000000001000 save-pupil-1-1 unknown"}

    def test_the_database_and_the_saves_are_looked_at(self):
        said, calls = run(self.STANDS, **self.GOOD)
        self.assertIn("failed: 0\n", said)
        self.assertEqual(calls, ["nothing_lost db-2"])

    def test_each_of_them_can_be_red(self):
        for red, change in (("the machine of the database", {"NOW": "db-1"}), ("there is one database", {"NOW": "db-2 db-3"}),
                            ("the release, the gate", {"ROW": "release-1 f 0 1"}),
                            ("no answer at the kill", {"SAVES": "1999999999000 1999999999500 save-pupil-1-1 saved"})):
            with self.subTest(red):
                said, _ = run(self.STANDS, **self.GOOD | change)
                self.assertRegex(said, f"FAILED  after it: .*{red}")
                self.assertIn("failed: 1\n", said)


class Files(unittest.TestCase):
    def test_in_a_filmed_run_mira_saves_in_the_place_of_elia_whose_messages_cai_would_have_above_the_one_in_the_film(self):
        script = (HERE / "kill-switch-live.sh").read_text()
        people = re.search(r'^PEOPLE=.*$', script, re.M)[0]
        rule = re.search(r'^! is_filmed \|\| PEOPLE=.*$', script, re.M)
        self.assertLess(rule.start(), script.index("\nsave_with "))
        # Three save at a time, and one of the first three has a version of their own.
        for filmed, own, elia in (("true", "teacher-1", False), ("false", "pupil-3", True)):
            said = subprocess.run(["bash", "-c", f'is_filmed() {{ {filmed}; }}\n{people}\n{rule[0]}\necho "$PEOPLE"'],
                                  capture_output=True, text=True, check=True).stdout.split()
            self.assertIn(own, said[:3])
            self.assertEqual("pupil-3" in said, elia)
            self.assertEqual(len(said), len(set(said)))

    def test_the_sql_gets_through_two_shells(self):
        for name in ("before.sql", "after.sql"):
            text = (HERE / "kill_switch" / name).read_text()
            self.assertEqual([one for one in '"$`\\' if one in text], [], name)
            self.assertIn("pg_advisory_xact_lock(8800001)", text)
        self.assertIn("\nLOCK=8800001 ", (HERE / "kill_switch/kill.sh").read_text())

    def test_the_ledger_is_read(self):
        with tempfile.TemporaryDirectory() as folder:
            for number, (safety, says) in enumerate((("safe", "safe"), ("unsafe", "unsafe"), (None, "not tested"))):
                file = f"{folder}/{number}"
                ledger(file, "let saves in", safety=safety)
                ask = lambda *words: subprocess.run(["python3", HERE / "kill_switch/ledger.py", file, *words], capture_output=True, text=True, check=True).stdout
                self.assertEqual((ask("step"), ask("machines"), ask("old", "this-week")), ("let saves in: started\n", "2\n", f"{says}\n"))


if __name__ == "__main__":
    unittest.main()
