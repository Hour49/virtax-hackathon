# /// script
# requires-python = ">=3.11"
# dependencies = ["jsonschema==4.26.0"]
# ///
"""Whose entry for the new label of release 2 a run uses: that of the release if its owner has signed it, or else one that is made up.
Needs no container: uv run evidence/faults/test_versions.py

versions.py runs here as run.sh starts it, in a tree of links to this repository. Only release.json is another one there. Its entries are
signed by "owner-1", as in apps/control/tests/our_releases/labels.rs: only the owner signs one in the repository."""
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import ANY

ROOT = Path(__file__).resolve().parents[2]
SCRIPT, MANIFEST = Path("evidence/faults/versions.py"), Path("releases/release-2/release.json")
RELEASE_2 = json.loads((ROOT / MANIFEST).read_text(encoding="utf-8"))
SIGNED = {"reviewed_by": "owner-1", "reviewed_at": "2026-12-26T09:30:00Z"}
ENTRY, ANOTHER = {"from": "Deadline", "to": "Due date and time"}, {"from": "Title", "to": "Headline"}
MADE_UP = "Deadline -> Due date and time. Made up for this run, nobody has signed it\n"


def tree(folder, changes):
    """A root in which everything is a link to this repository, but not the changed files."""
    real = {parent for path in changes for parent in path.parents}
    for place in sorted(real, key=lambda path: len(path.parts)):
        (folder / place).mkdir(exist_ok=True)
        for child in (ROOT / place).iterdir():
            if place / child.name not in real | set(changes):
                (folder / place / child.name).symlink_to(child)
    for path, text in changes.items():
        (folder / path).write_text(text, encoding="utf-8")


def prepare(entries, old_label=""):
    """versions.py with a release 2 that has these entries. `None`: it has no list. What the program did, and the entries of each line in its
    plan. Those are `None` if it made no plan."""
    release = {key: value for key, value in RELEASE_2.items() if key != "label_renames"}
    release |= {} if entries is None else {"label_renames": entries}
    with tempfile.TemporaryDirectory(prefix="versions-") as name:
        root, to = Path(name, "root"), Path(name, "to")
        to.mkdir()
        # The script looks for the rest from where it really is, so it is no link.
        tree(root, {SCRIPT: (ROOT / SCRIPT).read_text(encoding="utf-8"), MANIFEST: json.dumps(release)})
        done = subprocess.run([sys.executable, "-B", root / SCRIPT, to, "H03"], env=os.environ | {"OLD_LABEL": old_label},
                              capture_output=True, text=True, encoding="utf-8", timeout=60)
        plan = to / "plan.json"
        if not plan.exists():
            return done, None
        return done, [line.get("label_renames") for line in json.loads(plan.read_text(encoding="utf-8"))]


class NewLabels(unittest.TestCase):
    def test_a_signed_entry_of_the_release_is_used_as_it_is_there(self):
        done, used = prepare([ENTRY | SIGNED])
        self.assertEqual(used, [[ENTRY | SIGNED]] * 2, done.stderr)
        self.assertIn("Deadline -> Due date and time", done.stdout)
        self.assertIn("Signed by owner-1 at 2026-12-26T09:30:00Z", done.stdout)
        self.assertNotIn("nobody", done.stdout)

    def test_release_2_as_it_is_here_fits_the_texts_of_versions_py(self):
        done, used = prepare(RELEASE_2["label_renames"])
        self.assertEqual(used, [RELEASE_2["label_renames"]] * 2, done.stderr)

    def test_without_one_or_with_one_that_is_not_signed_an_entry_is_made_up_and_the_run_says_so(self):
        half = [[ENTRY | {field: value}] for field, value in SIGNED.items()]
        for entries in (None, [], [ENTRY], *half, [ENTRY | SIGNED | {"reviewed_by": ""}], [ENTRY | SIGNED, ANOTHER]):
            with self.subTest(entries):
                done, used = prepare(entries)
                self.assertEqual(used, [[ENTRY | {"reviewed_by": "nobody", "reviewed_at": ANY}]] * 2, done.stderr)
                self.assertEqual(done.stdout, MADE_UP)

    def test_with_the_old_label_no_check_gets_another_text(self):
        for entries in (None, [ENTRY | SIGNED]):
            with self.subTest(entries):
                done, used = prepare(entries, old_label="1")
                self.assertEqual((used, done.stdout), ([[], []], "none\n"), done.stderr)

    def test_a_signed_entry_that_does_not_fit_them_ends_the_run(self):
        """Otherwise the checks look for a text that no page has, and every wish with that field fails for it."""
        to, of = ENTRY | {"to": "Hand in until"}, ENTRY | {"from": "Title"}
        for entries, its in (([to], "Hand in until"), ([of], "Title"), ([ENTRY, ANOTHER], "Headline")):
            for old_label in ("", "1"):
                with self.subTest(entries, old_label=old_label):
                    done, used = prepare([entry | SIGNED for entry in entries], old_label)
                    self.assertEqual((done.returncode, done.stdout, used), (1, "", None))
                    for word in (its, "Due date and time", MANIFEST.as_posix(), "versions.py"):
                        self.assertIn(word, done.stderr)
                    self.assertNotIn("Traceback", done.stderr)


if __name__ == "__main__":
    unittest.main()
