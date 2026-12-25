"""Is a check of the live scripts red when its answer is missing or empty? `python3 apps/control/tests/test_missing_answers.py`.

The helpers are the real files. Of the scripts that need virtax, each test takes the few lines that it is about, as they
stand there. `vx` and the VM are fakes, so this says nothing about virtax.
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
COPY, SWITCH, DOORMAN = HERE / "copy_switch/copy.sh", HERE / "copy_switch/switch.sh", ROOT / "apps/doorman/live.sh"
UPDATE, RUN_10 = HERE / "golden-2-live.sh", ROOT / "evidence/golden-2/results/golden-2-2026-12-24-163738"
VX = """#!/usr/bin/env bash
# The lists and the machines of the test. A machine without a file gives no answer. `list` also takes away what `goes` names.
case "$1 $2" in
"machine list") [ ! -e "$FOLDER/no-list" ] || exit 1
    cat "$FOLDER/list"
    if [ -e "$FOLDER/later" ]; then mv "$FOLDER/later" "$FOLDER/list"; fi ;;
"machine get") cat "$FOLDER/$3" ;;
"machine exec") [ -e "$FOLDER/rows" ] && cat "$FOLDER/rows" ;;
"machine logs") [ -e "$FOLDER/log" ] && cat "$FOLDER/log" ;;
*) echo "the fake vx does not know: $*" >&2; exit 2 ;;
esac
"""


def lines_of(script, *starts):
    """The lines of a script that begin with these, up to the end of a function that has several."""
    text = script.read_text()
    found = []
    for start in starts:
        one = re.search(rf"^{re.escape(start)}.*?(?:\{{(?: #[^\n]*)?\n.*?^\}}|$)", text, re.M | re.S)
        assert one, f"{script.name} has no line that begins with: {start}"
        found.append(one[0])
    return "\n".join(found)


def run(commands, **files):
    """(exit code, output) of a script that sources the helpers, with these files in its folder `work`."""
    with tempfile.TemporaryDirectory(prefix="missing-") as name:
        folder = pathlib.Path(name)
        (folder / "bin").mkdir()
        (folder / "bin/vx").write_text(VX)
        (folder / "bin/vx").chmod(0o755)
        for file, text in files.items():
            (folder / file.replace("_", "-")).write_text(text)
        script = f'set -euo pipefail\n. "{ROOT}/infra/lib.sh"\n. "{HERE}/live-helpers.sh"\n. "{HERE}/saves-helpers.sh"\nwork=$FOLDER RUN=run\n{commands}\n'
        done = subprocess.run(["bash", "-c", script], capture_output=True, text=True, timeout=60,
                              env=os.environ | {"PATH": f"{folder / 'bin'}:{os.environ['PATH']}", "FOLDER": name})
        return done.returncode, done.stdout


def listed(*ids):
    return json.dumps({"machines": [{"id": one, "labels": {"yours": "run.ledger"}} for one in ids]})


def machine(name, mib):
    return json.dumps({"id": name, "shape": {"memory": mib << 20}})


SAVES = "1000000000001 1000000000002 save-pupil-1-1 saved\n1000000000003 1000000000004 save-pupil-2-1 saved\n"


class Saves(unittest.TestCase):
    def lost(self, rows, saves=SAVES):
        code, said = run('nothing_lost db "at the end"', rows=rows, saves=saves)
        self.assertEqual(code, 0, said)
        return next(line for line in said.splitlines() if "is there once" in line)

    def test_all_are_there(self):
        self.assertEqual(self.lost("save-pupil-1-1|1\nsave-pupil-2-1|1\n"), "    ok  at the end: each of 2 answered saves is there once: wanted and got '0'")

    def test_one_is_missing(self):
        self.assertIn("wanted '0', got '1'", self.lost("save-pupil-1-1|1\n"))

    def test_the_database_has_none_of_them(self):
        self.assertIn("wanted '0', got '2'", self.lost(""))

    def test_nobody_has_saved_anything(self):
        self.assertIn("wanted '0', got 'no answered save'", self.lost("", saves="1000000000001 1000000000002 save-pupil-1-1 nothing\n"))

    def test_the_copy_has_none_of_them(self):
        # copy_switch/copy.sh, "every save that was answered before the copy began is in it".
        check = next(line for line in COPY.read_text().splitlines() if line.startswith('expect "every save that was answered before'))
        for copied, ok in (("save-pupil-1-1|1\nsave-pupil-2-1|1\n", True), ("", False)):
            with self.subTest(copied=copied):
                _, said = run(f"begun=2000000000000 ended=2000000000001\n{lines_of(COPY, 'wrong() ')}\n{check}", copied=copied, saves=SAVES)
                self.assertEqual(said.startswith("    ok"), ok, said)


class History(unittest.TestCase):
    """golden-2-live.sh asks evidence/history/check.py. The files are those of a stored run on virtax (run 10)."""

    def setUp(self):
        self.saves, self.looks = (pathlib.Path(f"{RUN_10}-{name}.txt").read_text() for name in ("saves", "looks"))

    def asked(self, **files):
        code, said = run(f'ROOT="{ROOT}"\n{lines_of(UPDATE, "nobody_saw_it_lost")}\necho "failed: $failed"', **files)
        self.assertEqual(code, 0, said)
        return said

    def test_a_good_run(self):
        said = self.asked(saves=self.saves, looks=self.looks)
        self.assertIn("335 of them across the switch\n    ok  ", said)
        self.assertIn("\nfailed: 0\n", said)

    def test_an_answered_save_is_not_on_a_later_page(self):
        looks = self.looks.splitlines()
        last = max(looks, key=lambda line: json.loads(line)["asked"])
        page = json.loads(last)
        gone = page["saves"].pop(0)
        looks[looks.index(last)] = json.dumps(page)
        said = self.asked(saves=self.saves, looks="\n".join(looks) + "\n")
        self.assertIn(f"WRONG missing {page['who']} {gone} ", said)
        self.assertIn("got '1'\nfailed: 1\n", said)

    def test_what_people_saw_was_not_kept(self):
        for files in ({}, {"looks": ""}):
            with self.subTest(files):
                self.assertIn("got '2'\nfailed: 1\n", self.asked(saves=self.saves, **files))


class LiveDatabase(unittest.TestCase):
    """golden-2-live.sh counts what this prints: "there is one database: no test world is left"."""
    ALL = {"app": machine("app", 256), "db": machine("db", 512), "test": machine("test", 512)}

    def asked(self, **files):
        code, said = run("live_database", **files)
        return code == 0, said.split()

    def test_every_database_is_named(self):
        self.assertEqual(self.asked(list=listed("app", "db", "test"), **self.ALL), (True, ["db", "test"]))

    def test_a_machine_that_gives_no_answer_is_not_skipped(self):
        for answer in ({}, {"test": ""}, {"test": "{}"}):
            with self.subTest(answer):
                files = {"app": self.ALL["app"], "db": self.ALL["db"], **answer}
                worked, said = self.asked(list=listed("app", "db", "test"), **files)
                self.assertFalse(worked)
                self.assertIn("no-answer", said)

    def test_a_machine_that_goes_away_meanwhile_is_skipped(self):
        # Right after a switch the old machines are still being taken away.
        files = {"app": self.ALL["app"], "db": self.ALL["db"]}
        self.assertEqual(self.asked(list=listed("app", "test", "db"), later=listed("app", "db"), **files), (True, ["db"]))

    def test_no_list_is_no_answer(self):
        self.assertEqual(self.asked(no_list=""), (False, ["no-answer"]))


class Scripts(unittest.TestCase):
    def test_a_machine_without_the_tool_does_not_say_blocked(self):
        # copy.sh, "its database does not" and "its database does neither". Here `inside` is a shell that has only `sh`.
        inside = 'mkdir "$work/only"; ln -s "$(command -v sh)" "$work/only/sh"\ninside() { shift; PATH=$work/only "$@"; }\n'
        code, said = run(inside + lines_of(COPY, "database_port() ", "database_name() ")
                         + '\necho "port: $(database_port db 192.0.2.1 1 2>/dev/null)"; echo "name: $(database_name db a.invalid 2>/dev/null)"')
        self.assertEqual((code, said), (0, "port: \nname: \n"))

    def test_a_log_that_does_not_come_does_not_say_that_nobody_asked(self):
        # copy.sh, "and nobody asked the other machine".
        ask = lines_of(COPY, "asked_in() ") + '\necho "$(asked_in other)"'
        failed = "FATAL:  password authentication failed\n"
        for files, wanted in (({}, "no-answer"), ({"log": ""}, "no-answer"), ({"log": "ready\n"}, "0"), ({"log": "ready\n" + failed}, "1")):
            with self.subTest(files):
                self.assertEqual(run(ask, **files), (0, wanted + "\n"))

    def test_only_the_expected_refusal_says_that_nobody_is_reached(self):
        # copy.sh, "with the old ID, nobody is reached". `does` is a fake that says for each machine what the test wants.
        text = COPY.read_text()
        block = text.split('soon 20 answers "$other"\n')[1].split("remove_labelled")[0]
        gone = 'Err(Failed { why: "the machine could not be reached: it does not exist" })'
        asked = 'Err(Failed { why: "connect: SQLSTATE 28P01" })'
        does = 'gone=gone other=other\ndoes() { heard="1 ms $(cat "$work/says-$2")"; }\n'
        for old, own, red in (
            (gone, asked, 0),
            ('Err(Failed { why: "the machine could not be reached: no connection" })', asked, 1),
            ('Err(Failed { why: "connect: no answer in time" })', asked, 1),
            (asked, asked, 1),
            ("Ok(())", asked, 1),
            (gone, gone, 1),
            (gone, 'Err(Failed { why: "connect: no answer in time" })', 1),
        ):
            with self.subTest(old=old, own=own):
                code, said = run(lines_of(COPY, "asked_in() ") + "\n" + does + block, says_gone=old, says_other=own, log="ready\n")
                self.assertEqual((code, said.count("FAILED")), (0, red), said)

    def test_the_next_machine_has_to_have_the_same_address(self):
        # copy.sh, part 8. Without it, "nobody is reached" would say nothing about an address that belongs to another machine.
        check = lines_of(COPY, 'expect "the next machine has the same address')
        for at, its, ok in (("10.0.0.2", "10.0.0.2", True), ("10.0.0.2", "10.0.0.3", False), ("", "", False), ("10.0.0.2", "", False)):
            with self.subTest(at=at, its=its):
                _, said = run(f"at={at} its={its}\n{check}")
                self.assertEqual(said.startswith("    ok"), ok, said)

    def test_a_page_that_does_not_come_is_not_the_old_app(self):
        # switch.sh, "people see the old app".
        for title, wanted in (("false", "no-answer"), ("true", "no-answer"), ("echo Classroom", "0"), ("echo Classroom, the next one", "1")):
            with self.subTest(title):
                commands = f"{lines_of(SWITCH, 'sees_the_next() ')}\ntitle() {{ {title}; }}\n" + 'echo "$(sees_the_next)"'
                self.assertEqual(run(commands), (0, wanted + "\n"))

    def test_the_doorman_script_needs_an_answer_for_never_heard(self):
        # apps/doorman/live.sh, "control never heard of it".
        call = json.dumps({"path": "/l3/other", "vm": ["f"], "status": 403}) + "\n"
        for calls, wanted in (("false", "no-answer\n"), ("cat $work/calls", "")):
            with self.subTest(calls):
                self.assertEqual(run(f"calls() {{ {calls}; }}\n{lines_of(DOORMAN, 'heard() ')}\nheard /l3/none", calls=call)[1], wanted)
        self.assertEqual(run(f"calls() {{ cat $work/calls; }}\n{lines_of(DOORMAN, 'heard() ')}\nheard /l3/other", calls=call), (0, "f 403\n"))

    def test_the_doorman_script_knows_a_call_that_was_never_made(self):
        # apps/doorman/live.sh, "but from the address of B it gets no answer".
        call = "AT=192.0.2.1\n" + lines_of(DOORMAN, "from() ") + '\necho "[$(from c 192.0.2.2 pass || true)]"'
        for nc, wanted in (("exit 0", "[nothing]"), ("echo HTTP/1.1 200 OK", "[200]")):
            with self.subTest(nc):
                fake = f'printf "#!/bin/sh\\ncat >/dev/null\\n{nc}\\n" >"$FOLDER/bin/nc"; chmod +x "$FOLDER/bin/nc"\ninside() {{ shift; "$@"; }}\n'
                self.assertEqual(run(fake + call), (0, wanted + "\n"))
        self.assertEqual(run("inside() { return 1; }\n" + call), (0, "[]\n"))


if __name__ == "__main__":
    unittest.main()
