"""Is each update of copy_switch/switch.sh cleared up before the next one? `python3 apps/control/tests/test_switch_clears_up.py`.

The product refuses to begin an update before the last one is cleared up. The test program of that script writes its
updates straight into the ledger, so the script has to keep to it. This runs the whole script with the real helpers on a
small model of `control` and virtax. It says nothing about virtax.

The model has no processes: its people who save and its test program are only functions. So whether the real ones can end
while the others go on is a test of its own.
"""
import pathlib
import subprocess
import tempfile
import unittest

from test_missing_answers import lines_of

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent
OVER = "the update is over"
# Time passes only when the script sleeps. `control` does one thing in each sleep: it removes the database that it goes
# back from, gets ready, removes what ONE update has left, and writes down that this one is cleared up.
MODEL = r"""
live=1 gate=t change=0 number=1 its_db=db1 releases=' 1 ' apps=' 1 ' open='' halfway='' program=program control='' desk='' removed='' clock=0
VIRTAX_REGISTRY_PUSH=registry
echo "1 3 save-pupil-1-1 saved" >"$work/saves"
ms() { echo "$clock"; }
docker() { cat >/dev/null; }
push() { echo image; }
some_saves() { :; }
start_savers() { :; }
stop_savers() { :; }
nothing_lost() { :; }
nobody_sent_too_much() { :; }
program() {
    case "$2" in
    bases) for one in "${@:3}"; do releases+="${one#release-} "; done ;;
    *) if [ "$live" = 1 ]; then echo Classroom; else echo "Classroom, the next one"; fi ;;
    esac
}
address() { echo "at-$1"; }
in_vm() { if [[ -n "$its_db" && "$1" == *" at-$its_db "* ]]; then echo reached; else echo blocked; fi; }
live_database() { echo "$its_db"; }
our_ids() { printf '%s\n' $its_db $apps; }
sql() { echo "release-$live $gate $change"; }
things() {
    local machines points
    machines=$(our_ids | wc -l) points=$(wc -w <<<"$releases")
    echo "$machines $machines $machines $((2 * points))"
}
another_database() { number=$((number + 1)); its_db=db$number; }
goes_forward() { releases=${releases/" $live "/ } apps=${apps/" $live "/ } live=$1 gate=t; }

alone() { [ -z "$control$desk" ] || die "two programs have the ledger"; }
start_desk() { alone; desk=yes; }
end_desk() { desk=''; }
kill_desk() { desk=''; }
desk() { # switch UPDATE OPERATION RELEASE CHANGE STOP
    [ -n "$desk" ] || die "the test program does not run"
    [ -z "$open" ] || echo "TOO EARLY $2 begins, and not cleared up: $open"
    local to=${4#release-}
    [[ "$releases" == *" $to "* ]] || echo "NO BASE $4 for $2"
    open+="$2:$to "
    [[ "$apps" == *" $to "* ]] || apps+="$to "
    echo 2 >"$work/saves.stopped"
    case "$5 $6" in
    "bad never") another_database; heard='Ok(OldRelease)' ;;
    "good never") change=1; goes_forward "$to"; heard='Ok(NewRelease)' ;;
    "good before") change=1 gate=f halfway=back heard='stands still' ;;
    "none after") halfway=$to heard='stands still'; before=$live live=$to gate=f ;;
    *) die "not $*" ;;
    esac
}
hears() { [[ "$heard" == *"$1"* ]] || die "wanted '$1', got '$heard'"; }
does() { desk "$@"; }

start_control() { alone; control=$$ since=$clock removed=''; : >"$work/control.out"; : >"$work/control.said"; }
stop_control() { control=''; }
kill_control() { control=''; }
sleep() {
    clock=$((clock + 500))
    [ -n "$control" ] || return 0
    if [ "$halfway" = back ] && [ -n "$its_db" ]; then its_db=''; return; fi
    if [ "$halfway" = back ]; then another_database; change=0 gate=t halfway=''; fi
    if [ -n "$halfway" ]; then live=$before; goes_forward "$halfway"; halfway=''; fi
    if [ ! -s "$work/control.out" ]; then echo ready >"$work/control.out"; return; fi
    if [ -s "$work/control.said" ] || [ -z "$open" ]; then return 0; fi
    local first=${open%% *} to
    to=${first#*:}
    if [ -z "$removed" ]; then
        removed=yes
        if [ "$to" != "$live" ]; then releases=${releases/" $to "/ } apps=${apps/" $to "/ }; fi
        return
    fi
    open=${open#* }
    echo " INFO control::updates: OVER update=${first%:*} switched=$([ "$to" = "$live" ] && echo true || echo false)" >"$work/control.said"
}
"""

# In the place of the test program: `serves` answers each line until its input ends, and `saves` goes on until it is told to end.
STAND_IN = '''#!/usr/bin/env bash
if [ "$1" = saves ]; then until [ -e "$3.stop" ]; do sleep 0.02; done; exit; fi
echo ready
while IFS= read -r line; do echo "$line"; done
'''


class SwitchClearsUp(unittest.TestCase):
    def test_each_update_is_cleared_up_before_the_next_one(self):
        with tempfile.TemporaryDirectory(prefix="clears-up-") as work:
            script = (f'set -euo pipefail\n. "{ROOT}/infra/lib.sh"\n. "{HERE}/live-helpers.sh"\n. "{HERE}/saves-helpers.sh"\n'
                      f'work="{work}" RUN=run PUBLIC=nowhere\n{MODEL.replace("OVER", OVER)}\n. "{HERE}/copy_switch/switch.sh"\n'
                      'echo "still open: $open"\nends\n')
            done = subprocess.run(["bash", "-c", script], stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=60)
        said = done.stdout + done.stderr
        wrong = [line for line in said.splitlines() if line.startswith(("FAILED", "TOO EARLY", "NO BASE"))]
        self.assertEqual(wrong, [], said)
        self.assertEqual(done.returncode, 0, said)
        self.assertEqual(said.count("and nothing else is left: wanted and got"), 5, said)
        self.assertIn("\nstill open: \n", said)

    def test_the_test_program_can_end_while_people_save(self):
        # The people start after it, and whoever has its input open keeps it running.
        real = lines_of(HERE / "copy-switch-live.sh", "start_desk() ", "hears() ", "desk() ", "end_desk() ", "start_savers() ")
        with tempfile.TemporaryDirectory(prefix="clears-up-") as work:
            program = pathlib.Path(work) / "program"
            program.write_text(STAND_IN)
            program.chmod(0o755)
            script = (f'set -euo pipefail\n. "{ROOT}/infra/lib.sh"\nwork="{work}" program="{program}" PUBLIC=nowhere\n{real}\n'
                      'start_desk\nstart_savers 5000\ndesk hello\nhears hello\nend_desk\necho "it has ended"\n'
                      'kill -0 "$savers" && echo "they still save"\ntouch "$work/saves.stop"\nwait "$savers"\n')
            # If it hangs, `timeout` ends it with all that it has started.
            done = subprocess.run(["timeout", "20", "bash", "-c", script], stdin=subprocess.DEVNULL, capture_output=True, text=True)
        self.assertEqual((done.returncode, done.stdout), (0, "it has ended\nthey still save\n"), done.stderr)

    def test_control_still_says_it_in_these_words(self):
        # The script waits for this line of the log.
        self.assertIn(f'"{OVER}"', (HERE.parent / "src/updates/mod.rs").read_text())


if __name__ == "__main__":
    unittest.main()
