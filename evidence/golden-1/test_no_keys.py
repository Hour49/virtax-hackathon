"""With SHARED=yes the raw files of a run are always stored, and somebody commits them. This runs the end of live.sh itself, its `clean`, on a folder with a planted
key: the run has to be red then and name the file, and never print the key. The name of the account is searched there since the first run."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
# Made up. In pieces, so that nobody who searches this repository for keys finds them here.
KEYS = {"CONTROL_VIRTAX_KEY": "made-up-virtax-" + "k" * 24, "CONTROL_DOORMAN_KEY": "made-up-doorman-" + "d" * 24, "CONTROL_MACHINE_DATABASE_PASSWORD": "made-up-database-" + "p" * 24}
PASS = "v1." + "eyJ2ZXJzaW9uIjoi" * 4 + "." + "T" * 43  # as crates/access/src/pass.rs writes it
SESSION = "__Host-" + "session=" + "s" * 32
SIGN_IN = "sk-" + "ant-oat01-" + "x" * 40
FORBIDDEN = {**KEYS, "a pass": PASS, "the cookie of a session": SESSION, "the sign-in of the AI": SIGN_IN}
FILES = ("control.said", "live.ledger", "ledger.json", "events.json", "ai/spent.jsonl", "ai/answers/one.json", "shared-offered.json")
STUBS = r"""
. "$1/helpers.sh"
say() { echo "== $*"; }
nothing_stops_the_cleanup() { :; }; look() { :; }; stop_both() { :; }; in_vm() { echo "a line of the doorman"; }; remove_ours() { :; }; clean_vm() { :; }
ROOT=$2 RESULTS=results NAME=shared-branch stamp=now RUN=run FILES=/nowhere UPDATE='' SHARED=yes installs=yes
"""


def ends(planted=(), code=0, keys=KEYS, stubs=STUBS):
    """The end of a run whose files have these texts in them, (file, text): its exit code, all that it said, and the names of the files that it stored."""
    script = (HERE / "live.sh").read_text(encoding="utf-8")
    its_end = script[script.index("\nload() {") : script.index("\ntrap clean EXIT\n") + len("\ntrap clean EXIT\n")]
    with tempfile.TemporaryDirectory(prefix="no-keys-") as folder:
        root, work = Path(folder, "root"), Path(folder, "work")
        for path in (root / "results", work / "ai/answers", work / "shots"):
            path.mkdir(parents=True)
        for name in FILES:
            (work / name).write_bytes(b'{"nothing": "of a key"}\n')
        for name, text in planted:
            # Between bytes that are no text, as in the file of the ledger.
            (work / name).write_bytes(b"\x00\xff before " + text.encode() + b" after \x00\n")
        begin = "account='' kept='' events='' is_up=''\n"
        command = ["bash", "-euo", "pipefail", "-c", f"{stubs}work=$3\n{begin}{its_end}\naccount=nobody-here@example.test\nexit {code}\n", "live.sh", str(HERE), str(root), str(work)]
        env = {name: value for name, value in os.environ.items() if name not in KEYS and name != "KEEP"} | keys | {"HOME": folder, "TMPDIR": folder}
        ran = subprocess.run(command, capture_output=True, env=env, timeout=60)
        said = (ran.stdout + ran.stderr).decode(errors="replace")
        return ran.returncode, said, sorted(str(path.relative_to(root / "results/shared-branch-now")) for path in (root / "results/shared-branch-now").rglob("*") if path.is_file())


class NoKeys(unittest.TestCase):
    def test_without_a_key_it_is_green_and_every_raw_file_is_stored(self):
        code, said, stored = ends()
        self.assertEqual(code, 0, said)
        self.assertNotIn("do not commit", said)
        self.assertEqual(stored, sorted(["answers/one.json", "doorman.log", *(name.removeprefix("ai/") for name in FILES if "answers" not in name)]))

    def test_each_kind_of_key_makes_it_red_and_is_not_printed(self):
        for kind, text in FORBIDDEN.items():
            with self.subTest(kind=kind):
                code, said, _ = ends([("shared-offered.json", text)])
                self.assertEqual(code, 1, said)
                self.assertRegex(said, r"do not commit .*shared-offered\.json")
                self.assertNotIn(text, said)

    def test_it_looks_into_each_file_that_is_stored(self):
        for name in FILES:
            with self.subTest(file=name):
                code, said, _ = ends([(name, KEYS["CONTROL_DOORMAN_KEY"])])
                self.assertEqual(code, 1, said)
                self.assertRegex(said, rf"do not commit .*{Path(name).name}")

    def test_a_run_of_one_wish_stores_everything_also_before_the_doorman_is_there(self):
        """evidence/ten-wishes/live/all.py counts what a run has spent from there."""
        stubs = STUBS.replace("SHARED=yes installs=yes", "SHARED='' WISH=4 installs=''")
        self.assertNotEqual(stubs, STUBS)
        code, said, stored = ends(code=1, stubs=stubs)
        self.assertEqual(code, 1, said)
        self.assertIn("spent.jsonl", stored)
        self.assertIn("== FAILED, see above\n", said)
        self.assertRegex(ends([("live.ledger", PASS)], stubs=stubs)[1], r"do not commit .*live\.ledger")

    def test_a_red_run_is_searched_too(self):
        code, said, stored = ends([("live.ledger", PASS)], code=1)
        self.assertEqual(code, 1, said)
        self.assertIn("live.ledger", stored)
        self.assertRegex(said, r"do not commit .*live\.ledger")

    def test_a_run_that_ended_before_it_had_keys_names_no_file(self):
        """An empty text is in every file."""
        for keys in ({}, dict.fromkeys(KEYS, "")):
            with self.subTest(keys=keys):
                code, said, stored = ends(code=1, keys=keys)
                self.assertEqual(code, 1, said)
                self.assertIn("control.said", stored, said)
                self.assertIn("FAILED, see above", said)
                self.assertNotIn("do not commit", said)


if __name__ == "__main__":
    unittest.main()
