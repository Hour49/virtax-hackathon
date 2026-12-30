"""What one-of-ten.sh stores of a wish, and when: a made-up database and ledger are in the place of virtax. No browser, no containers."""
import hashlib
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
WISH, PAGE = "a" * 32, "<?php // a page\n"
HASH = hashlib.sha256(PAGE.encode()).hexdigest()
STUBS = r"""
. "$1/../../apps/control/tests/live-helpers.sh"; . "$1/helpers.sh"; . "$1/behind.sh"; . "$1/one-of-ten.sh"
die() { echo "error: $*" >&2; exit 1; }
work=$2 OUT=$2/out ROOT=$1/../.. WISH=4 RUN=run SPENT=$2/spent.jsonl database=db UPDATE=''
look() { :; }; things() { echo 1 1 1 1; }
file_in() { cat "$work/machine/$2"; }
files_in() { (cd "$work/machine" && find . -type f | LC_ALL=C sort | xargs sha256sum); }
who_asks
"""
MACHINE = {"id": "m1", "state": "runs", "world": "live", "purpose": {"app": {"kind": "private", "person": "pupil-1", "version": WISH, "epoch": 2}}}


def hears(*lines, state="trial", rows="pupil-1 main -\\npupil-3 main -", row=f"main 1 {WISH} 2", hash_of=HASH):
    """The people say these lines. What the script said, and the folder of the result: a file's text by its path."""
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        (work / "machine/pages").mkdir(parents=True)
        (work / "machine/pages/assignments.php").write_text(PAGE)
        (work / "out").mkdir()
        build = None if state == "not_built" else {"files": {"pages/assignments.php": hash_of}, "made_by": {"model": "claude-opus-5-6"}, "hash": "h", "clean_point": "p", "check": {"names": {"links": ["New"], "headings": []}}}
        (work / "ledger.json").write_text(json.dumps({"versions": [{"id": WISH, "author": "pupil-1", "state": state, "build": build}], "machines": [MACHINE]}))
        (work / "spent.jsonl").write_text('{"spent_before_micro_dollars":0}\n{"call":1,"reserved":900}\n{"call":1,"cost":7}\n{"call":2,"reserved":100}\n')
        script = f"""{STUBS}
        rows() {{ printf '{rows}\\n'; }}; row() {{ echo '{row}'; }}
        before=$(printf 'pupil-1 main -\\npupil-3 main -')
        exec {{from}}<"$work/lines" {{to}}>"$work/heard"
        true & people=$!
        hear_the_people
        """
        (work / "lines").write_text("".join(f"{line}\n" for line in lines))
        done = subprocess.run(["bash", "-euo", "pipefail", "-c", script, "test", str(HERE), folder], capture_output=True, text=True, check=False)
        out = {path.relative_to(work / "out").as_posix(): path.read_text() for path in (work / "out").rglob("*") if path.is_file()}
        return done.stdout + done.stderr, out


class OneOfTen(unittest.TestCase):
    def test_role_and_words_come_from_the_frozen_file(self):
        people = {1: "teacher-1 teacher-2", 2: "pupil-1 pupil-3", 3: "parent-1 parent-2", 6: "pupil-1 pupil-3", 10: "teacher-1 teacher-2"}
        for number, who in people.items():
            said = subprocess.run(["bash", "-euc", '. "$1/one-of-ten.sh"; ROOT=$1/../.. WISH=$2; who_asks; echo "$AUTHOR $STAYS $WORDS"', "test", str(HERE), str(number)],
                                  capture_output=True, text=True, check=True).stdout
            stored = json.loads((HERE.parent / f"ten-wishes/run/wish-{number:02}/result.json").read_text(encoding="utf-8"))["words"]
            self.assertEqual(said, f"{who} {stored}\n")

    def test_a_wish_that_is_ready_has_its_result_at_once_also_without_a_machine(self):
        said, out = hears("@ ready pupil-1", row=f"main 1 {WISH} 9")
        self.assertNotIn("FAILED", said)
        self.assertNotIn("error", said)
        self.assertEqual(list(out), ["outcome.json"])
        got = json.loads(out["outcome.json"])
        self.assertEqual((got["outcome"], got["wish"], got["role"], got["files"], got["a_program_saw_it_on"]), ("ready", 4, "pupil", {"pages/assignments.php": HASH}, None))
        # An answer with its cost, and a question without one with all that was set aside.
        self.assertEqual(got["spent_micro_dollars"], 107)

    def test_its_files_are_stored_when_the_trial_is_open(self):
        said, out = hears("@ ready pupil-1", "@ opened pupil-1")
        self.assertNotIn("FAILED", said)
        self.assertEqual(out["files/pages/assignments.php"], PAGE)

    def test_a_stored_file_that_is_not_the_one_of_the_ledger_is_red_and_the_result_stays(self):
        said, out = hears("@ ready pupil-1", "@ opened pupil-1", hash_of="0" * 64)
        self.assertIn("FAILED  each changed file is stored", said)
        self.assertEqual(json.loads(out["outcome.json"])["outcome"], "ready")

    def test_a_missing_machine_ends_the_run_and_the_result_stays(self):
        said, out = hears("@ ready pupil-1", "@ opened pupil-1", row=f"main 1 {WISH} 9")
        self.assertIn("wanted one machine", said)
        self.assertEqual(json.loads(out["outcome.json"])["outcome"], "ready")

    def test_a_kept_wish_says_where_a_program_saw_it(self):
        _, out = hears("@ ready pupil-1", '@ kept pupil-1 ["/assignments"]')
        got = json.loads(out["outcome.json"])
        self.assertEqual((got["outcome"], got["a_program_saw_it_on"]), ("kept", ["/assignments"]))

    def test_a_wish_that_was_not_built_keeps_the_words_of_the_page_also_if_a_check_is_red(self):
        told = 'We didn\'t build this wish We only build what we can test, and we can\'t test how something "looks" yet.'
        said, out = hears(f"@ not-built pupil-1 {told}", state="not_built", rows=f"pupil-1 {WISH} -")
        self.assertIn("FAILED  all rows are as before the wish", said)
        got = json.loads(out["outcome.json"])
        self.assertEqual((got["outcome"], got["told"], got["files"]), ("not built", told, {}))


if __name__ == "__main__":
    unittest.main()
