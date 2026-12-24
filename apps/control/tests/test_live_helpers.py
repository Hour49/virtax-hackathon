"""Tests the counting functions of live-helpers.sh without virtax: `python3 apps/control/tests/test_live_helpers.py`.

The live scripts check with them that nothing is left in the VM, and that a second start made nothing new. A `vx`
that fails gave them an empty list, so "no point" and "the same points" passed while nobody had been asked. Here `vx`
is a fake that gives the lists of the test or fails for the kinds that the test names. live-helpers.sh and
infra/lib.sh are the real files. This says nothing about virtax.
"""
import json
import os
import pathlib
import re
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent
VX = """#!/usr/bin/env bash
# vx KIND list --json: the list of the test, or no answer.
[ "$2 $3" = "list --json" ] || { echo "the fake vx knows only: KIND list --json" >&2; exit 2; }
case " $FAILS " in *" $1 "*) echo "no connection" >&2; exit 1 ;; esac
case " ${SAYS:-} " in *" $1 "*) printf '%s' "$SAYS_WHAT"; exit 0 ;; esac
cat "$FOLDER/$1.json"
"""


def run(commands, fails="", says=("", ""), **lists):
    """What a script says that sources the helpers and runs COMMANDS: (exit code, its output). Each kind has the ids
    of `lists` under the mark `run`, and one thing of somebody else. For the kinds in `fails`, vx fails. For the
    kinds in `says[0]` it ends with 0 and says `says[1]`."""
    with tempfile.TemporaryDirectory(prefix="helpers-") as name:
        folder = pathlib.Path(name)
        (folder / "bin").mkdir()
        (folder / "bin/vx").write_text(VX)
        (folder / "bin/vx").chmod(0o755)
        for kind in ("machine", "disk", "network", "point"):
            things = [{"id": one, "labels": {"yours": "run.ledger"}} for one in lists.get(kind, [])]
            things.append({"id": f"{kind}-of-another", "labels": {"yours": "running.ledger"}})
            (folder / f"{kind}.json").write_text(json.dumps({"things": things}))
        script = f'set -euo pipefail\n. "{ROOT}/infra/lib.sh"\n. "{HERE}/live-helpers.sh"\n{commands}\n'
        done = subprocess.run(["bash", "-c", script], capture_output=True, text=True, timeout=60,
                              env=os.environ | {"PATH": f"{folder / 'bin'}:{os.environ['PATH']}", "FOLDER": str(folder), "FAILS": fails,
                                                 "SAYS": says[0], "SAYS_WHAT": says[1]})
        return done.returncode, done.stdout


ONE = {"machine": ["m1"], "disk": ["d1"], "network": ["n1"]}
# Every script with an `expect` of its own.
EXPECTS = [HERE / name for name in ("live-helpers.sh", "live-database.sh", "load-school.sh", "recovery/live.sh")]
EXPECTS += [ROOT / "apps/doorman/live.sh", ROOT / "infra/images/postgres/live.sh"]


class Expect(unittest.TestCase):
    def test_a_check_says_what_it_saw_also_when_it_is_ok(self):
        for path in EXPECTS:
            with self.subTest(path.relative_to(ROOT)):
                its = re.search(r"^expect\(\) \{.*?^\}", path.read_text(), re.M | re.S)[0]
                script = f'say() {{ echo "$*"; }}; checks=0 failed=0\n{its}\nexpect "Ana sees" "page 2" "page 2"; expect "Ben sees" "page 2" "page 1"; echo "$failed"'
                said = subprocess.run(["bash", "-euc", script], capture_output=True, text=True, timeout=60).stdout
                self.assertEqual(said, "    ok  Ana sees: wanted and got 'page 2'\nFAILED  Ben sees: wanted 'page 2', got 'page 1'\n1\n")


class Counting(unittest.TestCase):
    def test_what_is_there_is_counted_by_its_mark(self):
        self.assertEqual(run('things run; count point run; our_ids point run', point=["p2", "p1"], **ONE), (0, "1 1 1 2\n2\np1\np2\n"))

    def test_nothing_there_is_a_zero_and_an_empty_list(self):
        self.assertEqual(run('things run; count point run; echo "ids: $(our_ids point run)"'), (0, "0 0 0 0\n0\nids: \n"))

    def test_a_list_that_virtax_does_not_give_is_not_a_zero(self):
        code, said = run('count point run || echo "count failed"; things run || echo "things failed"', fails="point", **ONE)
        self.assertEqual((code, said), (0, "no-answer\ncount failed\n1 1 1 no-answer\nthings failed\n"))

    def test_an_answer_that_is_not_one_list_is_not_a_zero_either(self):
        # vx ends with 0 there. Nobody has seen the real one do that, and the list of infra/lib.sh refuses it too.
        for what in ("", '{"error":"busy"}', '{"things":[],"more":[]}', '{"things":[]}{"things":[]}', "busy"):
            with self.subTest(what):
                code, said = run('count point run || echo "count failed"; things run || echo "things failed"', says=("point", what), **ONE)
                self.assertEqual((code, said), (0, "no-answer\ncount failed\n1 1 1 no-answer\nthings failed\n"))

    def test_the_check_that_no_point_is_left_is_red_when_virtax_does_not_answer(self):
        # live-start.sh:103 and :145, and copy_switch/switch.sh:17 when no point is wanted.
        code, said = run('expect "one machine, one disk, one network, no point" "1 1 1 0" "$(things run)"; echo "failed: $failed"', fails="point", **ONE)
        self.assertEqual((code, said), (0, "FAILED  one machine, one disk, one network, no point: wanted '1 1 1 0', got '1 1 1 no-answer'\nfailed: 1\n"))

    def test_a_script_that_keeps_the_counts_for_later_ends_when_virtax_does_not_answer(self):
        # golden-2-live.sh and copy_switch/copy.sh: before=$(things "$RUN"), compared with the counts at the end.
        for kind in ("machine", "disk", "network", "point"):
            with self.subTest(kind):
                code, said = run('before=$(things run)\necho "went on with $before"', fails=kind, **ONE)
                self.assertEqual((code == 0, said), (False, ""))

    def test_ids_that_virtax_does_not_give_are_not_an_empty_list(self):
        code, said = run('our_ids machine run || echo "failed"\nmachine=$(our_ids machine run)\necho "went on with $machine"', fails="machine", **ONE)
        self.assertEqual((code == 0, said), (False, "no-answer\nfailed\n"))

    def test_two_lists_are_only_compared_when_virtax_gave_them_and_they_have_their_ids(self):
        # live-start.sh, "the same machines and the same points": one machine and two points, before and after.
        ids = 'before="$(our_ids machine run || true) $(our_ids point run || true)"; listed 3 "$before"'
        self.assertEqual(run(ids, point=["p1", "p2"], **ONE), (0, "yes\n"))
        for why, fails, lists in (("no list was given", "machine point", {"point": ["p1", "p2"], **ONE}), ("the points were not given", "point", ONE),
                                  ("the machines were not given", "machine", {"point": ["p1", "p2"], **ONE}),
                                  ("both lists are empty", "", {}), ("a point is missing", "", {"point": ["p1"], **ONE})):
            with self.subTest(why):
                self.assertEqual(run(ids, fails=fails, **lists), (0, "no\n"))


    def test_the_owner_refuses_only_a_build_that_still_has_the_planted_mistake(self):
        # golden-2-live.sh, when the owner is asked. `desk` is the program that knows the ledger.
        def refuses(planted, says, *questions):
            desk = f'desk() {{ echo "asked $1 $2 ${{3##*/planted/}}" >&2; case "$2" in {says} esac; }}'
            code, said = run(f'die() {{ echo "$1"; exit 1; }}\nROOT="{ROOT}" PLANTED="{planted}"\n{desk}\n'
                             f'finds_mistaken {" ".join(questions)}\necho "[$mistaken]"')
            return code, said
        both = "missed-deadlines put-away"
        mistaken = "put-away) heard=yes ;; *) heard=no ;;"
        self.assertEqual(refuses(both, mistaken, "missed-deadlines", "put-away", "this-week"), (0, "[put-away ]\n"))
        self.assertEqual(refuses(both, "*) heard=yes ;;", "this-week", "handed-in"), (0, "[]\n"))
        self.assertEqual(refuses("", "*) heard=yes ;;", "put-away"), (0, "[]\n"))
        # Nobody says yes because nobody knew.
        code, said = refuses(both, "*) heard='no build' ;;", "put-away")
        self.assertEqual((code, said), (1, "nobody knows if put-away has the planted mistake: no build\n"))


if __name__ == "__main__":
    unittest.main()
