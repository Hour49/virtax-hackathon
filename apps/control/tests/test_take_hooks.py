"""Tests what golden-2-live.sh does when its run is filmed: `python3 apps/control/tests/test_take_hooks.py`.

It runs the script's own part from "the owner begins the update" until "it has switched" with stand-ins for the program,
the ledger and the people, and writes down everything that the script calls. With TAKE_FACTS the owner's buttons are
pressed by the pointer of demo/record/update-take.sh, and here a thread takes its place. This says nothing about virtax.
"""
import json
import os
import pathlib
import subprocess
import tempfile
import threading
import time
import unittest

HERE = pathlib.Path(__file__).resolve().parent
TEXT = (HERE / "golden-2-live.sh").read_text()
PART = TEXT[TEXT.index('part "the owner begins the update"'):TEXT.index('part "what became of the four versions"')]
PATIENCE = 120  # seconds, on a busy computer too. Only a test that hangs waits that long, and scripts-test/run ends a file after 300.
# What `desk stands` says, one after the other. The last one stays.
STANDS = ["Planned works", "Copied works", "Migrated works", "Migrated asks-the-owner missed-deadlines put-away",
          "VersionsTested works", "Switching works", "Done works", "Done over Switched"]
SCRIPT = r"""set -euo pipefail
HERE=$1 work=$2 ROOT=$2 PLANTED=${PLANTED:-} LONGEST=120 PUBLIC=127.0.0.1:18180 OWNER=teacher-2 RUN=golden2-x
die() { echo "die: $*"; exit 1; }
say() { echo "$*"; }
. "$HERE/live-helpers.sh"
[ ! -e "$HERE/take-hooks.sh" ] || . "$HERE/take-hooks.sh"
does() { echo "$*" >>"$work/calls"; }
# The stand-ins.
desk=1 program=program_ savers='' bin=$work
vx() { :; }
python3() { :; }
sleep() { command sleep 0.01; }
live_database() { echo database; }
# Whose version the database names: KEEPS has the people who still have the one with their wish.
sql() { does sql; case "$KEEPS" in none) ;; *) for one in teacher-1:missed-deadlines pupil-3:handed-in parent-2:this-week; do
    [[ $2 != *"'${one%%:*}'"* ]] || { [[ " $KEEPS " == *" ${one%%:*} "* ]] && echo "${one#*:}" || echo another; }; done ;; esac; }
KEEPS=${KEEPS-parent-2}
load() { :; }
part() { :; }
took() { :; }
last_seen() { echo "page old-with-wish-says-nothing"; }
longest() { echo some; }
not_saved() { echo 0; }
for one in save_with save_for some_saves stop_savers; do eval "$one() { does $one \"\$@\"; }"; done
finds_mistaken() { does finds_mistaken "$@"; mistaken=${MISTAKEN:-}; }
desk() {
    case $1 in
    stands)
        IFS= read -r heard <"$work/stands"
        # In a filmed run nothing begins before the pointer presses, and a question stays until one of its wishes has an
        # answer. What comes then is the next line: a piece of work, the other question, or the end.
        case "${TAKE_FACTS:+filmed}$heard" in
        "filmed nothing") [ -e "$work/pressed.begin" ] || return 0; next_line ;;
        filmed*asks-the-owner*) has_one_answer ${heard#*asks-the-owner} || return 0; next_line ;;
        esac
        [ "$(wc -l <"$work/stands")" = 1 ] || sed -i 1d "$work/stands" ;;
    found)
        does desk found
        # The ledger has the owner's yes for each wish that was pressed, or what the test wants it to have.
        heard=$(cat "$work/ledger" 2>/dev/null) || heard=$(for wish in missed-deadlines put-away; do
            echo "$wish $([ -e "$work/pressed.$wish" ] && echo true || echo false)"; done | jq -Rn '{to: "release-2", versions: ([inputs / " "
                | {key: .[0], value: {tries: {last: {built: {owner: (if .[1] == "true" then {by: "teacher-2", is_fine: true} else null end)}}}}}]
                | from_entries)}') ;;
    esac
}
next_line() { sed -i 1d "$work/stands"; IFS= read -r heard <"$work/stands"; }
has_one_answer() { local wish; for wish in "$@"; do [ ! -e "$work/pressed.$wish" ] || return 0; done; return 1; }
program_() {
    does program "$@"
    case $1 in
    owner-begins) touch "$work/pressed.begin"; echo "begun: 200 Updates · Wishtree" ;;
    owner-answers | owner-looks)
        for wish in "${questions[@]}"; do
            [ "$1" = owner-looks ] || touch "$work/pressed.$wish"
            echo "$wish: asked"
        done ;;
    esac
}
"""
# At 68637b94, before there was any hook.
AS_BEFORE = """\
program owner-begins 127.0.0.1:18180 teacher-2 release-2
some_saves 4
stop_savers
save_for 120 1 30 pupil-4 pupil-5 pupil-6
desk found
finds_mistaken missed-deadlines put-away
program owner-answers 127.0.0.1:18180 teacher-2
stop_savers
save_with 1500 26 48 4 teacher-1 pupil-1 pupil-2 teacher-2
some_saves 6
stop_savers
save_for 10 31 48 pupil-4 pupil-5 pupil-6
some_saves 3
stop_savers
"""


def ledger(**said):
    """The row of the update, with what the owner has said about each wish."""
    row = lambda yes: {"tries": {"number": 1, "last": {"built": {"owner": yes}}}}
    return json.dumps({"to": "release-2", "versions": {wish.replace("_", "-"): row(yes) for wish, yes in said.items()}})


YES = {"by": "teacher-2", "is_fine": True}


class Run:
    """The part of the script. `take`, if there is one, is called in a thread of its own with this and does what the
    program that films would do."""

    def __init__(self, take=None, stands=STANDS, found=None, text=PART, **env):
        with tempfile.TemporaryDirectory(prefix="hooks-") as folder:
            self.work = pathlib.Path(folder) / "work"
            self.facts = pathlib.Path(folder) / "facts"
            self.work.mkdir()
            self.facts.mkdir()
            (self.work / "stands").write_text("\n".join(stands) + "\n")
            if found:
                (self.work / "ledger").write_text(found)
            (self.work / "calls").touch()
            environment = {key: value for key, value in os.environ.items() if key != "TAKE_FACTS"} | env
            if take:
                environment["TAKE_FACTS"] = str(self.facts)
            script = SCRIPT + text + '\necho "checks: $checks, failed: $failed"\n'
            run = subprocess.Popen(["bash", "-c", script, "bash", str(HERE), str(self.work)], env=environment, text=True,
                                   stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            if take:
                threading.Thread(target=take, args=(self,), daemon=True).start()
            try:
                self.said, _ = run.communicate(timeout=PATIENCE)
            except subprocess.TimeoutExpired:
                run.kill()
                raise AssertionError(f"the script did not end: {run.communicate()[0][-2000:]}") from None
            self.code = run.returncode
            self.calls = (self.work / "calls").read_text()
            self.told = {one.name: one.read_text() for one in self.facts.iterdir()}

    def waits_for(self, name):
        end = time.monotonic() + PATIENCE
        while not (self.facts / name).exists() and time.monotonic() < end:
            time.sleep(0.01)

    def tells(self, name, text=""):
        (self.facts / f"{name}.tmp").write_text(text)
        (self.facts / f"{name}.tmp").rename(self.facts / name)

    def presses(self, *buttons):
        for button in buttons:
            (self.work / f"pressed.{button}").touch()

    def waits_until_it_stands(self, line):
        end = time.monotonic() + PATIENCE
        while time.monotonic() < end and not (self.work / "stands").read_text().startswith(line):
            time.sleep(0.01)


def pressing(run):
    """The pointer presses each button when the run asks for it."""
    run.waits_for("begin")
    run.presses("begin")
    run.waits_for("asks")
    run.presses("missed-deadlines", "put-away")


class NotFilmed(unittest.TestCase):
    def test_without_a_take_the_script_does_what_it_always_did(self):
        run = Run()
        self.assertEqual((run.code, run.calls.replace(" \n", "\n")), (0, AS_BEFORE), run.said)
        self.assertIn("failed: 0", run.said)
        self.assertIn('the owner presses "Begin" on their page: wanted and got \'begun: 200 Updates · Wishtree\'', run.said)
        self.assertEqual(run.told, {})


class Filmed(unittest.TestCase):
    # The first line is there only so that the script waits: nothing has begun.
    BEFORE = [" nothing", *STANDS]

    def run_with(self, take=pressing, **more):
        return Run(take=take, stands=self.BEFORE, **more)

    def test_the_pointer_presses_both_buttons_and_the_test_program_only_looks(self):
        run = self.run_with()
        self.assertEqual(run.code, 0, run.said)
        self.assertIn("failed: 0", run.said)
        self.assertNotIn("owner-begins", run.calls)
        self.assertNotIn("owner-answers", run.calls)
        self.assertIn("program owner-looks 127.0.0.1:18180 teacher-2", run.calls)
        self.assertEqual(run.told["asks"].split(), ["missed-deadlines", "put-away"])
        self.assertEqual(run.told["switched"].split(), ["parent-2"])
        # Everything else is the same, in the same order.
        same = [line for line in AS_BEFORE.splitlines() if not line.startswith("program ")]
        rest = [line.strip() for line in run.calls.splitlines() if not line.startswith(("program ", "sql"))]
        self.assertEqual([line for line in rest if line != "desk found"], [line for line in same if line != "desk found"])

    def test_it_asks_for_the_press_only_after_every_check_of_the_question(self):
        # A question with a page that is missing: the test program ends with 1, and nobody is asked to press.
        broken = PART.replace('part "the owner begins', 'eval "real_$(declare -f program_)"; program_() { [ "$1" != owner-looks ] || return 1; real_program_ "$@"; }\npart "the owner begins', 1)
        run = self.run_with(text=broken)
        self.assertNotEqual(run.code, 0)
        self.assertNotIn("asks", run.told)

    def test_a_question_without_the_owners_own_yes_in_the_ledger_is_red(self):
        for why, no in (("a no", YES | {"is_fine": False}), ("somebody else", YES | {"by": "teacher-1"})):
            with self.subTest(why):
                run = self.run_with(found=ledger(missed_deadlines=YES, put_away=no))
                self.assertIn("FAILED  the owner has said yes on their page", run.said)

    def test_between_the_two_answers_the_update_asks_nobody_and_that_is_not_the_end_of_the_questions(self):
        # The first must of the review of #339: after the first yes it works for a moment, and then it asks the rest again.
        rest = "Migrated asks-the-owner put-away"

        def one_after_the_other(run):
            run.waits_for("begin")
            run.presses("begin")
            run.waits_for("asks")
            run.presses("missed-deadlines")
            run.waits_until_it_stands(rest)
            run.presses("put-away")
        run = Run(take=one_after_the_other, stands=[*self.BEFORE[:5], "Migrated works", rest, *STANDS[4:]])
        self.assertEqual(run.code, 0, run.said)
        self.assertIn("failed: 0", run.said)
        self.assertEqual(run.calls.count("program owner-looks"), 1, "it asks only once")

    def test_a_take_that_gives_up_before_begin_costs_the_film_and_not_the_run(self):
        def gives_up(run):
            run.waits_for("begin")
            run.tells("filmed", "no button Begin")
        run = self.run_with(take=gives_up)
        self.assertEqual(run.code, 0, run.said)
        self.assertIn("the take has ended before the owner pressed \"Begin\": no button Begin. The test program presses from now on", run.said)
        self.assertIn("program owner-begins", run.calls)
        self.assertIn("program owner-answers 127.0.0.1:18180 teacher-2", run.calls)
        self.assertNotIn("asks", run.told)
        self.assertIn("no button Begin", run.told["lost"])

    def test_a_pointer_that_never_presses_costs_the_film_and_hears_that_it_must_not_press_any_more(self):
        run = self.run_with(take=lambda run: None, TAKE_PRESS_SECONDS="1")
        self.assertEqual(run.code, 0, run.said)
        self.assertIn("not within 1 seconds: the owner pressed \"Begin\"", run.told["lost"])
        self.assertIn("program owner-begins", run.calls)

    def test_a_take_that_gives_up_after_the_first_yes_leaves_the_rest_to_the_test_program(self):
        rest = "Migrated asks-the-owner put-away"

        def gives_up(run):
            run.waits_for("begin")
            run.presses("begin")
            run.waits_for("asks")
            run.presses("missed-deadlines")
            run.waits_until_it_stands(rest)
            run.tells("filmed", "the window owner is gone")
        run = Run(take=gives_up, stands=[*self.BEFORE[:5], "Migrated works", rest, *STANDS[4:]])
        self.assertEqual(run.code, 0, run.said)
        self.assertIn("program owner-answers 127.0.0.1:18180 teacher-2", run.calls)
        self.assertIn("failed: 0", run.said)

    def test_the_time_of_a_missing_answer_is_from_before_the_look(self):
        # An answer that comes during the look must not be older than `switching`: "since the owner's yes" starts there.
        looks = """
            echo 1 >"$work/clock"; ms() { cat "$work/clock"; }
            desk() { echo 2 >"$work/clock"; case $1 in stands) heard=$STANDS ;; found) heard='{"versions": {}}' ;; esac; }
            each_has_an_answer put-away || echo "missing at $switching"
        """
        for stands in ("Migrated asks-the-owner put-away", "Migrated works"):
            with self.subTest(stands):
                self.assertIn("missing at 1\n", Run(text=looks, STANDS=stands).said)

    def test_nobody_says_yes_to_a_planted_mistake(self):
        def begins(run):
            run.waits_for("begin")
            run.presses("begin")
        run = self.run_with(take=begins, MISTAKEN="put-away ")
        self.assertIn("program owner-answers 127.0.0.1:18180 teacher-2 put-away", run.calls)
        self.assertNotIn("asks", run.told)


    def test_the_take_hears_who_keeps_the_old_version_and_a_database_that_says_nothing_is_not_nobody(self):
        for keeps, told in (("parent-2 pupil-3", ["pupil-3", "parent-2"]), ("", []), ("none", ["unknown"])):
            with self.subTest(keeps):
                self.assertEqual(self.run_with(KEEPS=keeps).told["switched"].split(), told)


class Around(unittest.TestCase):
    """The hooks before and after that part."""

    def hook(self, commands, take=None, **env):
        return Run(take=take, text=commands, **env)

    def test_the_run_says_who_it_is_and_goes_on_when_the_take_is_ready(self):
        def ready(run):
            run.waits_for("run.json")
            run.tells("ready")
        run = self.hook("take_gets_ready", ready)
        self.assertEqual(run.code, 0, run.said)
        facts = json.loads(run.told["run.json"])
        self.assertEqual((facts["public"], facts["owner"], facts["release"], facts["mark"]), ("127.0.0.1:18180", "teacher-2", "release-2", "golden2-x"))
        self.assertEqual(facts["work"], str(run.work))
        self.assertEqual([one["person"] for one in facts["people"]], ["pupil-3", "teacher-1", "parent-2", "teacher-2"])
        self.assertEqual([one.get("opens") for one in facts["people"]], [None, "Missed deadlines", "This week", None])

    def test_the_end_waits_for_the_film_and_a_film_that_is_not_complete_is_red(self):
        for text, failed in (("complete", 0), ("the window mira has no button", 1)):
            with self.subTest(text):
                run = self.hook("take_is_over", lambda run, text=text: run.tells("filmed", text))
                self.assertEqual(run.code, 0, run.said)
                self.assertIn(f"checks: 1, failed: {failed}", run.said)
        run = self.hook("take_is_over", lambda run: None, TAKE_END_SECONDS="1")
        self.assertIn("checks: 1, failed: 1", run.said)
        self.assertEqual(run.code, 0, "the other checks still run")

    def test_a_take_that_was_given_up_is_red_also_if_it_says_later_that_its_film_is_complete(self):
        # The must of a review of #452: what the pointer did after that was checked by nobody.
        def comes_too_late(run):
            run.waits_for("lost")
            run.tells("filmed", "complete")
        run = self.hook("take_gets_ready; take_is_over", comes_too_late, TAKE_READY_SECONDS="1")
        self.assertEqual(run.code, 0, "the other checks still run")
        self.assertIn("checks: 1, failed: 1", run.said)
        self.assertRegex(run.said, "FAILED  the film of this run: .*the run went on without it")

    def test_without_a_take_none_of_them_does_or_waits_for_anything(self):
        run = self.hook("take_folder_is_empty; take_gets_ready; take_is_over; take_hears over 3")
        self.assertEqual((run.code, run.said, run.told), (0, "checks: 0, failed: 0\n", {}))

    def test_an_old_sign_in_the_folder_is_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "ready").touch()
            for facts, says in ((folder, "is not empty"), (f"{folder}/none", "is not a folder"), ("facts", "a full path")):
                with self.subTest(facts):
                    run = self.hook("take_folder_is_empty", TAKE_FACTS=facts)
                    self.assertEqual(run.code, 1, run.said)
                    self.assertIn(says, run.said)

    def test_the_take_hears_how_the_run_ended_also_when_it_was_cut_off(self):
        run = self.hook("take_hears over 3", lambda run: None)
        self.assertEqual(run.told["over"], "3\n")

    def test_the_script_calls_each_of_them_at_its_place(self):
        places = [TEXT.index(one) for one in (
            "\ntake_folder_is_empty\n", "\nuse_our_vm\n", "\ntake_gets_ready\n", "\nsave_with 3000 ",
            'part "the owner begins the update"', 'part "what people see"', "\ntake_is_over\n", 'part "the database, and what is left"')]
        self.assertEqual(places, sorted(places))
        clean = TEXT[TEXT.index("\nclean() {"):TEXT.index("\ntrap clean EXIT")]
        self.assertIn('take_hears over "$code"', clean)


if __name__ == "__main__":
    unittest.main()
