"""Does live.sh tell a slow computer from a doorman with a fault? `python3 apps/doorman/tests/test_live.py`.

The lines of L3, of the log and of the 20 requests are the real ones of live.sh. The machines, the doorman and the clock
are stand-ins, and nobody waits: whatever takes time moves the clock. So this says nothing about virtax or the real doorman.
"""
import os
import pathlib
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
LIVE = HERE.parent / "live.sh"
LIB = HERE.parents[2] / "infra/lib.sh"

# The doorman gives a request 5 seconds and then asks again who is calling. $DOORMAN is its fault, $STEP what the
# computer needs for each of the three steps between the two halves, and $FIRST what it needs once more in the first try, in ms.
CLOCK = r"""
now() { cat "$FOLDER/now"; }
date() { echo "$(now)000000"; }
AT=10.64.255.201; echo 0 >"$FOLDER/now"
"""
STAND_INS = CLOCK + r"""
pass_time() { echo $(($(now) + $1)) >"$FOLDER/now"; }
sleep() { pass_time "$(awk -v s="$1" 'BEGIN { print s * 1000 }')"; }
capture() { pass_time "$STEP"; if [ ! -e "$FOLDER/tried" ]; then : >"$FOLDER/tried"; pass_time "$FIRST"; fi; echo point; }
remove_machine() { pass_time "$STEP"; }
fork_now() { pass_time "$STEP"; echo "$2" >"$FOLDER/machine"; echo "$2"; }
address() { echo 10.64.0.5; }
who_is() { cat "$FOLDER/machine"; }
call() { echo 200; }
refuse() { echo "WARN refused address=10.64.0.5 why=\"$1\"" >>"$FOLDER/log"; echo 403; }
passed_on() { echo "{\"path\":\"$path\",\"vm\":[\"$1\"],\"status\":200}" >>"$FOLDER/calls"; echo 200; }
in_vm() {
    case "$*" in
    "ss "*) if [ $(($(now) - $(cat "$FOLDER/began"))) -lt 5000 ]; then echo "0 0 10.64.255.201:80 10.64.0.5:40000"; fi ;;
    "cat doorman-live/calls.jsonl") cat "$FOLDER/calls" ;;
    "sudo cat "*) cat "$FOLDER/log" ;;
    *) echo "the stand-in does not know: $*" >&2; return 2 ;;
    esac
}
inside() { # the first half, or the sign for the rest
    local first path said all="$*"
    case "$*" in
    *"touch /dev/shm/go"*)
        read -r first path <"$FOLDER/half"
        if [ $(($(now) - $(cat "$FOLDER/began"))) -ge 5000 ]; then refuse "the request took too long"
        elif [ "$first" = "$1" ]; then passed_on "$1"
        elif [ "$DOORMAN" = hangs ]; then pass_time 8000; echo nothing
        elif [ "$DOORMAN" = does-not-compare ]; then passed_on "$first"
        else
            said=$(refuse "the address changed its machine")
            case $DOORMAN in
            logs-and-hangs) pass_time 8000; echo nothing ;;
            slow) pass_time 4000; echo "$said" ;;
            *) echo "$said" ;;
            esac
        fi ;;
    *"GET /l3/"*)
        path=${all#*GET }
        now >"$FOLDER/began"
        echo "$1 ${path%% *}" >"$FOLDER/half" ;;
    *) echo "the stand-in does not know: $*" >&2; return 2 ;;
    esac
}
FILES=/files c=c failed=0 key=the-key pass_a=pass-of-a pass_b=pass-of-b pass_c=pass-of-c
echo c >"$FOLDER/machine"; : >"$FOLDER/log"; : >"$FOLDER/calls"
"""
# Runs the command here, and ends it when the clock is past its --timeout.
VX = r"""#!/usr/bin/env bash
[ "$1 $2 $4 $5 $7 $8 $9" = "machine exec --no-terminal --timeout -- sh -c" ] || { echo "the fake vx does not know: $*" >&2; exit 2; }
LIMIT=$((${6%s} * 1000)) exec setsid --wait sh -c "${10//\/dev\/shm/$FOLDER}"
"""
# One of 20 requests, four at a time. $GROUPS_TAKE says how long each group waits, in ms; 5000 is what `nc -w 5` waits for nothing.
NC = r"""#!/usr/bin/env bash
cat >/dev/null
echo >>"$FOLDER/requests"
group=$((($(wc -l <"$FOLDER/requests") + 3) / 4))
read -ra takes <<<"$GROUPS_TAKE"
end=0
for ((i = 0; i < group; i++)); do end=$((end + takes[i])); done
[ "$end" -le "$LIMIT" ] || kill -9 0
echo "$end" >"$FOLDER/now"
[ "${takes[group - 1]}" -ge 5000 ] || echo "HTTP/1.1 504 Gateway Timeout"
"""


def between(start, end=None):
    text = LIVE.read_text()
    assert text.count(start) == 1, f"live.sh has {text.count(start)} times: {start}"
    text = text[text.index(start):]
    return text if end is None else text[:text.index(end)]


def run(script, **settings):
    """(exit code, what it said) of these lines with the helpers of live.sh."""
    with tempfile.TemporaryDirectory(prefix="doorman-live-") as name:
        folder = pathlib.Path(name)
        (folder / "bin").mkdir()
        for tool, text in (("vx", VX), ("nc", NC)):
            (folder / "bin" / tool).write_text(text)
            (folder / "bin" / tool).chmod(0o755)
        helpers = between("expect() {", 'say "== build') + between("calls() {", 'say "== L1')
        done = subprocess.run(["bash", "-c", f'set -euo pipefail\n. "{LIB}"\n{helpers}\n{script}'],
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=60,
                              env=os.environ | settings | {"PATH": f"{folder / 'bin'}:{os.environ['PATH']}", "FOLDER": name})
        return done.returncode, done.stdout


class HalfARequest(unittest.TestCase):
    HEARD, ANSWER, LOG = "control never heard of it", "F hears in time that it is refused", "F was refused for being another machine"

    def l3(self, doorman, step, first=0):
        """(exit code, the red lines, everything)"""
        code, said = run(STAND_INS + between('say "== L3', 'say "== L2 again') + between('say "== the log'),
                         DOORMAN=doorman, STEP=str(step), FIRST=str(first))
        self.assertIn("neither the key nor anything of a request is in it", said)  # it got to its end
        return code, [line.split("  ", 1) for line in said.splitlines() if line.startswith(("FAILED", "NOT TESTED"))], said

    def fails(self, doorman, *checks, **times):
        code, red, said = self.l3(doorman, 500, **times)
        self.assertNotEqual(code, 0, said)
        self.assertEqual([(word, any(text.startswith(check) for check in checks)) for word, text in red], [("FAILED", True)] * len(checks), said)
        self.assertNotIn("too late to show anything", said)
        return said

    def test_a_good_doorman_on_a_quiet_computer(self):
        code, red, said = self.l3("good", 500)
        self.assertEqual((code, red), (0, []), said)
        for check in (self.HEARD, self.ANSWER, self.LOG):
            self.assertIn(f"    ok  {check}", said)

    def test_a_good_doorman_is_not_red_because_the_first_try_was_slow(self):
        for first in (2100, 2700, 5000):  # the first try has its answer after 3.6 s, after 4.2 s, or is too late
            with self.subTest(first):
                code, red, said = self.l3("good", 500, first=first)
                self.assertEqual((code, red), (0, []), said)

    def test_a_computer_that_is_late_three_times_is_not_tested_and_red(self):
        for doorman in ("good", "hangs", "logs-and-hangs", "slow", "does-not-compare"):
            with self.subTest(doorman):
                code, red, said = self.l3(doorman, 2000)
                self.assertNotEqual(code, 0)
                self.assertEqual([word for word, _ in red], ["NOT TESTED"], said)
                self.assertNotIn(self.LOG, said)
                self.assertEqual(said.count("too late to show anything"), 3)

    def test_a_doorman_that_hangs_is_not_a_late_computer(self):
        self.fails("hangs", self.ANSWER, self.LOG)

    def test_a_doorman_that_logs_the_refusal_and_never_answers(self):
        self.assertIn("wanted '403', got 'nothing, too late'", self.fails("logs-and-hangs", self.ANSWER))

    def test_a_doorman_that_refuses_after_seconds(self):
        self.assertIn("wanted '403', got '403, too late'", self.fails("slow", self.ANSWER))

    def test_a_doorman_that_does_not_compare_its_two_answers(self):
        self.assertIn("wanted '', got 'c 200'", self.fails("does-not-compare", self.HEARD, self.ANSWER, self.LOG))


class TwentyRequests(unittest.TestCase):
    def counted(self, *groups):
        _, said = run(CLOCK + between("answers() {", "before=$(heard_count)") + "\nanswers b 0", GROUPS_TAKE=" ".join(map(str, groups)))
        return said.strip()

    def test_a_quiet_computer(self):
        self.assertEqual(self.counted(*[1500] * 5), "20 504")

    def test_a_doorman_or_a_computer_that_needs_too_long_loses_no_line_and_is_red(self):
        self.assertEqual(self.counted(*[3000] * 5), "20 504, but after 15000 ms")

    def test_a_doorman_that_hangs_says_nothing_and_loses_no_line(self):
        self.assertEqual(self.counted(1500, 1500, 1500, 1500, 5000), "16 504 4 nothing, but after 11000 ms")
        self.assertEqual(self.counted(*[5000] * 5), "20 nothing, but after 25000 ms")


if __name__ == "__main__":
    unittest.main()
