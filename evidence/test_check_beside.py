"""Tests what evidence/check-readme reads beside the table of the README: its other sentences, the front page's template and a
built front page: `python3 evidence/test_check_beside.py`. See docs/specs/09-evidence.md, "The numbers in the README"."""
import functools
import io
import json
import re
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from test_check_readme import (
    CHANGES, COMMAND, LINE, NEWEST_APART, NOT_PLANTED, OUTSIDE, PLANTED, LONG, RESULTS_FILE, ROOT, IN_THE_PAUSE, a_moment_less, a_right_line_is_lost, a_save_less_after_the_second_kill, a_save_less_at_the_end, call, check, did_not_pass, faults, first, it_passed, killed, live_run, of_results, once, one_wish_less, other, read, sentence_runs, side_by_side, table, tree, update, with_json,
)

TEMPLATE = "evidence/site/index.template.html"
SITE = f"The front page's own words, {TEMPLATE}"
BUILT = "The built front page"
THE_UPDATE = "An update from beginning to end, with a real AI"
FILL = ROOT / "evidence/site/fill.py"
MEMORY = "spikes/live/results/g2-{}-run{}.json"
COPIES = "spikes/live/results/postgres-single.json"
OTHERS = "evidence/others/brun-2013-figure-4.json"
SECONDS = "crates/fleet/tests/machines/idle.rs"
SLEEPS = "evidence/machines/tries/often-2026-12-25-5f44be55.json"
EARLIER_UPDATE = "evidence/golden-2/results/golden-2-2026-12-24-163738.txt"
EXPECTED = "evidence/faults/EXPECTED-3.md"
# It did not pass, and came after all that did.
AFTER_THEM = "evidence/golden-2/results/golden-2-2026-12-25-091235"
HOME = "evidence/everybody-home/results/everybody-home-2026-12-25-074245.txt"
SHARED = "evidence/shared-branch/results/shared-branch-2026-12-28-204529"
EMPTY = "evidence/empty-container/results/2026-12-28-154800.txt"


def lines(said, title):
    """The lines of one part of the output."""
    _, there, below = f"\n{said}".partition(f"\n== {title}\n")
    if not there:
        raise AssertionError(f"there is no part {title!r}: {said}")
    found = []
    for line in below.splitlines():
        if not line.startswith(("    ok", "FAILED")):
            break
        found.append(LINE.fullmatch(line))
    if None in found:
        raise AssertionError(f"a line can't be read: {said}")
    return found


def red(said, title):
    return [line for line in lines(said, title) if line[1] == "FAILED"]


def the_same(text, old):
    """This text stands in the file once."""
    if text.count(old) != 1:
        raise AssertionError(f"{old!r} is there {text.count(old)} times: change this test")
    return old


def another_number(text, pattern, group):
    """`text` with another number in the place of this group."""
    found = re.search(pattern, text)
    if not found:
        raise AssertionError(f"there is no {pattern!r}: change this test")
    begin, end = found.span(group)
    return text[:begin] + other(text[begin:end]) + text[end:]


def more_memory(kind):
    """In each run with the most people of this kind, the server needs 100 MiB more after 100 pages."""
    def change(run):
        run["100 pages"]["server"] += 100 * 2**20

    changed = {}
    for run in (1, 2, 3):
        changed |= with_json(MEMORY.format(kind, run), change)
    return changed


def the_newest_run_showed_one_page_less():
    name = did_not_pass(newest=True).replace(".txt", "-pages.txt")
    return {name: read(name).split("\n", 1)[1]}


def the_run_after_them_showed_no_error():
    return once(f"{AFTER_THEM}-pages.txt", " told-it-is-slow ", " page ")


def the_run_after_them_left_a_wish_behind():
    """Nobody is on the new version of Cai's wish at the end."""
    [line] = [line for line in read(f"{AFTER_THEM}.txt").splitlines(keepends=True) if '"live" {"app":{"kind":"private"' in line and '"parent-2"' in line]
    return once(f"{AFTER_THEM}.txt", line, "")


def the_command():
    """The commands with which the README takes one save out, as a stranger types them."""
    [block] = [block for block in re.findall(r"(?s)```bash\n(.*?)```", LONG) if "evidence/history/check.py" in block]
    return re.sub(r"(?m)^   ", "", block)


def one_save_is_hidden():
    """What the README's command does, in the file itself."""
    name = str(last_update_that_passed()).replace(".txt", "-looks.txt")
    [save] = re.findall(r"sed '\$s/(\S+)//'", the_command())
    last = read(name).splitlines(keepends=True)[-1]
    return {name: read(name).replace(last, the_same(last, save) and last.replace(save, ""))}


def two_looks_less():
    """The last two pages that somebody opened. All that is left is right, and there is less of it."""
    name = str(last_update_that_passed()).replace(".txt", "-looks.txt")
    return {name: "".join(read(name).splitlines(keepends=True)[:-2])}


def another_wish_in_an_earlier_run():
    return once(EARLIER_UPDATE, '"put-away":{', '"put-back":{')


def one_wish_more_in_an_earlier_run():
    return once(EARLIER_UPDATE, '"put-away":{', '"put-back":{},"put-away":{')


def an_earlier_run_met_the_release_of_today():
    """The same name, and since 25 December it says that a label has another text."""
    today = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()
    [before] = re.findall(r"(?m)^commit: +([0-9a-f]{40})$", read(EARLIER_UPDATE))
    return once(EARLIER_UPDATE, before, today)


def another_release_in_an_earlier_run():
    line = next(line for line in read(EARLIER_UPDATE).splitlines() if line.startswith('{"id":'))
    row = json.loads(line)
    row["to"] = "release-3"
    return once(EARLIER_UPDATE, line, json.dumps(row))


def the_last_of_the_six_had_its_ledger_on_the_same_disk():
    return once(f"{update()}.txt", "with the ledger, was in /data/", "with the ledger, was in /")


def a_save_of_the_last_update_was_given_back():
    return once(str(last_update_that_passed()).replace(".txt", "-saves.txt"), " saved\n", " given-back\n")


def a_merge_of_others_more_passed():
    def change(figure):
        git = figure["projects"]["Git"]
        git["clean, failed a test"] -= 1
        git["clean, passed"] += 1

    return with_json(OTHERS, change)


def a_later_save_in_a_copy():
    return with_json(COPIES, lambda run: run["result"]["newest save in a copy, ms after the capture call returned"].update(highest=140.4))


def a_moved_wish_lost_a_right_line():
    return with_json("evidence/first-test-2/run/wish-06/judge.json", a_right_line_is_lost)


def a_merge(number, change):
    """The stored move of this wish is another one."""
    return with_json(f"evidence/first-test-2/run/wish-{number:02}/move/result.json", change)


def the_page_was_there(move):
    old = '"status": 502'
    move["merge"]["text"] = the_same(move["merge"]["text"], old) and move["merge"]["text"].replace(old, '"status": 200')


# Without its ending.
TEAM_APP_RUN = "evidence/team-app-wishes/live/team-app-2026-12-28-123615"


def the_only_run_with_its_sentence():
    words = {run: json.loads(read(f"{run}-wishes.json"))[0]["words"] for run in sentence_runs()}
    [run] = [run for run, said in words.items() if list(words.values()).count(said) == 1]
    return run


def a_run_less(run):
    return {f"{run}.txt": None}


def the_storage(change):
    """What the storage held in the run of the fork that slept often is changed: `change` gets the run."""
    return with_json(SLEEPS, lambda result: change(result["runs"][0]["outcome"]["worked"]))


def nothing_came_back_after_the_sixth_sleep(run):
    """So all that came later is as much more."""
    missing = run["cycles"][5]["asleep"]["stored"]["used"] - run["cycles"][5]["awake"]["stored"]["used"]
    later = [look for cycle in run["cycles"][6:] for look in (cycle["asleep"], cycle["awake"])]
    for look in (run["cycles"][5]["awake"], *later, run["asleep"], run["later"], run["awake_later"]):
        look["stored"]["used"] += missing


def some_came_back_during_the_long_sleep(run):
    run["later"]["stored"]["used"] -= 64 * 2**20


def some_was_left_after_the_fork(run):
    run["removed"]["stored"]["used"] += 64 * 2**20


def a_sleep_took_no_room(run):
    run["cycles"][1]["asleep"]["stored"]["used"] = run["cycles"][0]["awake"]["stored"]["used"]


def in_each_look(when, what, change):
    """`what` was another number of bytes in each of the five looks at the memory at this time."""
    text, looks = re.subn(rf"(memory, {when}, look \d+: .*\b{what} )(\d+)", lambda found: f"{found[1]}{int(found[2]) + change}", read(HOME))
    if looks != 5:
        raise AssertionError(f"{looks} looks: change this test")
    return {HOME: text}


def in_the_shared_ledger(*commands):
    return in_a_ledger(f"{SHARED}/live.ledger", *commands)


def in_a_ledger(name, *commands):
    """This stored ledger after these commands."""
    base = sqlite3.connect(":memory:")
    base.deserialize((ROOT / name).read_bytes())
    for command in commands:
        if base.execute(command).rowcount < 1:
            raise AssertionError(f"{command} changes nothing: change this test")
    base.commit()
    return {name: base.serialize()}


# The parts that turn red, one change in the raw files, and what the red lines are about.
RAW = {
    "a container needs more": ([OUTSIDE, SITE], lambda: more_memory("containers-10"), "container"),
    "a fork needs more": ([OUTSIDE, SITE], lambda: more_memory("forks-256M-10-health"), "fork"),
    "a machine needs more": ([OUTSIDE, SITE], lambda: more_memory("machines-256M-5"), "machine"),
    "a page less in the newest run": ([OUTSIDE], the_newest_run_showed_one_page_less, "pages"),
    "a wish less in the last update that passed": ([OUTSIDE], one_wish_less, "wishes in the ledger"),
    "a save less in the last update that passed": ([OUTSIDE], a_save_of_the_last_update_was_given_back, "none twice"),
    "the run between them passed": ([OUTSIDE], lambda: it_passed(did_not_pass(newest=False)), "between the first"),
    "the run after them showed no error": ([OUTSIDE], the_run_after_them_showed_no_error, "error pages of the run after them"),
    "the run after them left a wish behind": ([OUTSIDE], the_run_after_them_left_a_wish_behind, "3 of 4 wishes came along"),
    "the ledger was on the same disk": ([OUTSIDE], the_last_of_the_six_had_its_ledger_on_the_same_disk, "another disk"),
    "a merge of others more passed": ([OUTSIDE], a_merge_of_others_more_passed, "the figure of others"),
    "one save is hidden from one page": ([OUTSIDE], one_save_is_hidden, "missing parent-1"),
    "two looks less": ([OUTSIDE], two_looks_less, "had to be on a page"),
    "we expected another number of faults": ([OUTSIDE], lambda: once(EXPECTED, "that is 19 of 20.", "that is 18 of 20."), "what we expected"),
    "another wish in an earlier update": ([THE_UPDATE], another_wish_in_an_earlier_run, "in each run that passed"),
    "a wish more in an earlier update": ([THE_UPDATE], one_wish_more_in_an_earlier_run, "in each run that passed"),
    "an earlier update met the release of today": ([THE_UPDATE], an_earlier_run_met_the_release_of_today, "another label_renames"),
    "a fault less in our guess": ([OUTSIDE], lambda: once(EXPECTED, "| F06, ", "| f06, "), "no row in our guess"),
    "another release in an earlier update": ([THE_UPDATE], another_release_in_an_earlier_run, "release-3"),
    "a later save in a copy": ([OUTSIDE], a_later_save_in_a_copy, "latest save"),
    "the run with the other sentence is gone": ([OUTSIDE], lambda: a_run_less(the_only_run_with_its_sentence()), "different wishes"),
    "another wish in the second app's run that passed": ([OUTSIDE], lambda: with_json(f"{TEAM_APP_RUN}-wishes.json", lambda wishes: wishes[-1].update(words="Something else.")), "different wishes"),
    "the second app's run did not pass": ([OUTSIDE], lambda: once(f"{TEAM_APP_RUN}.txt", "\nended with: 0\n", "\nended with: 1\n"), "different wishes"),
    "a save less after a kill of our server": ([SITE], a_save_less_after_the_second_kill, "after going forward"),
    "a save less at the end of the newest run with kills": ([SITE], lambda: a_save_less_at_the_end(IN_THE_PAUSE), "after going forward"),
    "a kill and its moment less in the newest run with kills": ([SITE], lambda: a_moment_less(IN_THE_PAUSE), "ended by kill -9"),
    "both kills of our server at one step": ([SITE], lambda: once(f"{killed()}.txt", 'at the step "let saves in"', 'at the step "switch"'), "held the database"),
    "a kill of our server less": ([SITE], lambda: once(f"{killed()}.txt", "ok  control ended by kill -9", "ok  control ended by itself"), "ended by kill -9"),
    "a moved wish lost a right line": ([OUTSIDE, SITE], a_moved_wish_lost_a_right_line, "moved"),
    "a merge more had a conflict": ([OUTSIDE, SITE], lambda: a_merge(6, lambda move: move.update(conflicts=["public/app.css"])), "without a conflict"),
    "a page less was unavailable after a merge": ([OUTSIDE, SITE], lambda: a_merge(8, the_page_was_there), "unavailable"),
    "a harmless change less": ([OUTSIDE], lambda: with_json(faults(), lambda result: [first("H")(result) for _ in range(20)]), "harmless"),
    "other times for the idle forks": ([SITE], lambda: once(SECONDS, "goes.as_secs()), (379, ", "goes.as_secs()), (380, "), "idle"),
    "a sleep less": ([SITE], lambda: the_storage(lambda run: run["cycles"].pop(0)), "sleeps of the fork"),
    "a wake gave nothing back": ([SITE], lambda: the_storage(nothing_came_back_after_the_sixth_sleep), "less after a wake"),
    "some came back while it slept": ([SITE], lambda: the_storage(some_came_back_during_the_long_sleep), "while the fork slept"),
    "a sleep took no room": ([SITE], lambda: the_storage(a_sleep_took_no_room), "not each sleep took more room"),
    "sleeping machines held less": ([OUTSIDE, SITE], lambda: in_each_look("all four sleep", "held", -(100 * 2**20)), "MiB held, all four sleep"),
    "machines held more when they were back": ([OUTSIDE, SITE], lambda: in_each_look("all four are back", "held", 100 * 2**20), "MiB held, all four are back"),
    "the sleeps took no storage": ([OUTSIDE, SITE], lambda: in_each_look("all four sleep", "stored", -(768 * 2**20)), "MiB stored, all four sleep"),
    "the storage came back": ([OUTSIDE, SITE], lambda: in_each_look("all four are back", "stored", -(768 * 2**20)), "some of the storage came back"),
    "one machine did not sleep": ([OUTSIDE, SITE], lambda: once(HOME, "virtax's list: wanted and got 'parent-1=hibernated", "virtax's list: wanted and got 'parent-1=running"), "these machines slept"),
    "one person did not find their save": ([OUTSIDE, SITE], lambda: once(HOME, "    ok  pupil-3 finds their wish and their save, back again", "FAILED  pupil-3 finds their wish and their save, back again"), "did not pass"),
    "the first build took longer": ([OUTSIDE], lambda: once(EMPTY, "target(s) in 2m 59s", "target(s) in 4m 59s"), "minutes, rounded"),
    "the first build left more on the disk": ([OUTSIDE], lambda: once(EMPTY, "has 14462 MiB", "has 55296 MiB"), "GiB in target/, rounded"),
    "a command failed in the empty container": ([OUTSIDE], lambda: once(EMPTY, "[exit 0, 347 s]", "[exit 101, 347 s]"), "did not pass"),
    "a wish less on virtax": ([OUTSIDE], CHANGES["a wish less on virtax"][1], "kept, in runs without a red check"),
    "an update followed on virtax": ([OUTSIDE], lambda: with_json(f"{live_run(3)}/ledger.json", lambda its: its["updates"].append({"to": "release-2"})), "no update followed in the ten runs"),
    "a check on virtax was red": ([OUTSIDE], CHANGES["a check on virtax was red"][1], "no check of a run was red"),
    "a second night": ([OUTSIDE, SITE], lambda: {HOME.replace("074245", "094245"): read(HOME)}, "stored run of everybody-home"),
    "a second shared run": ([OUTSIDE], lambda: {f"{SHARED.replace('204529', '224529')}.txt": read(f"{SHARED}.txt")}, "stored run of the shared branch"),
    "the shared run did not pass": ([OUTSIDE], lambda: once(f"{SHARED}.txt", "\nended with: 0\n", "\nended with: 1\n"), "did not pass"),
    "a check of the shared run failed": ([OUTSIDE], lambda: once(f"{SHARED}.txt", "    ok  rule 4: no machine is shared", "FAILED  rule 4: no machine is shared"), "shared-branch"),
    "nobody joined": ([OUTSIDE], lambda: in_the_shared_ledger("""UPDATE shared_wishes SET rest = json_set(rest, '$.joined', json('[]'))"""), "people who joined"),
    "a second one joined": ([OUTSIDE], lambda: in_the_shared_ledger("""UPDATE shared_wishes SET rest = json_insert(rest, '$.joined[#]', 'parent-9')"""), "people who joined"),
    "a machine for several people was approved": ([OUTSIDE], lambda: in_the_shared_ledger("INSERT INTO approvals VALUES (1, 'b', 'teacher-2', 1, NULL, '{}')"), "machine for several people"),
    "a version is there for several people": ([OUTSIDE], lambda: in_the_shared_ledger("UPDATE versions SET sharing = 'shared'"), "machine for several people"),
    "the ledger of the shared run is gone": ([OUTSIDE], lambda: {f"{SHARED}/live.ledger": None}, "unable to open"),
    "something was left of the fork": ([SITE], lambda: the_storage(some_was_left_after_the_fork), "did not give back all"),
}


class OutsideOfTheTable(unittest.TestCase):
    maxDiff = None

    def test_a_wrong_number_about_the_memory_is_red(self):
        """A wrong number about it was green once: only the table was read."""
        for group in (1, 2):
            with self.subTest(group=group):
                code, said = check({RESULTS_FILE: another_number(LONG, r"each further one (\d+) MiB and not (\d+)", group)})
                self.assertEqual((code, len(red(said, OUTSIDE))), (1, 1), said)

    def test_each_number_that_it_counts_turns_it_red(self):
        """Each number and each number word outside of the table gets another one. As many turn it red as the command counts, and one at a time."""
        _, said = check()
        counted = sorted(line[2].lower() for line in lines(said, OUTSIDE))
        self.assertGreater(len(counted), 15, said)
        begin, end = table()
        without = LONG[:begin] + " " * (end - begin) + LONG[end:]
        for hide in (r"(?s)```.*?```|<!--.*?-->", r"`[^`\n]*`|\]\([^)]*\)|\brelease \d+|\([1-4]\)"):  # The last ones are the marks of the picture.
            without = re.sub(hide, lambda found: " " * len(found[0]), without)
        self.assertEqual(len(without), len(LONG))
        # The longest first: "1,428" is not a 1.
        places = [found.span() for found in re.finditer(rf"\b(?:{'|'.join(map(re.escape, sorted(set(counted), key=len, reverse=True)))})\b", without, re.I)]

        def changed(place):
            return check({RESULTS_FILE: LONG[: place[0]] + other(LONG[slice(*place)]) + LONG[place[1] :]})

        turned = []
        for (begin, end), (_, said) in side_by_side(changed, places):
            with self.subTest(number=LONG[begin - 30 : end + 20]):
                found = [line[2] for line in red(said, OUTSIDE)]
                if "-" in found:  # A word like "one" that belongs to a sentence that the command knows: then the sentence is gone, and that is red too.
                    continue
                self.assertIn(found, ([], [other(LONG[begin:end])]), said)
                turned += [LONG[begin:end].lower()] * len(found)
        self.assertEqual(sorted(turned), counted)

    def test_a_new_number_that_nobody_counts_is_red(self):
        for words, number in (("It took 77 tries.", "77"), ("Over 1,234 people liked it.", "1,234")):
            code, said = check({RESULTS_FILE: LONG.replace("\n## What was hard\n", f"\n{words}\n\n## What was hard\n", 1)})
            self.assertEqual((code, [line[2] for line in red(said, OUTSIDE)]), (1, [number]), said)

    def test_a_number_is_found_however_it_is_written(self):
        begin, end = table()
        for words in ("It needs 77MiB.", "It is 77x faster.", "It took _77 tries_.", "It took __77__ tries.", "The other judge found more (77)."):
            with self.subTest(words):
                code, said = check({RESULTS_FILE: LONG.replace("\n## What was hard\n", f"\n{words}\n\n## What was hard\n", 1)})
                self.assertEqual((code, [line[2] for line in red(said, OUTSIDE)]), (1, ["77"]), said)
        code, said = check({RESULTS_FILE: LONG[:end].rstrip("\n") + "\nIt took 77 tries.\n" + LONG[end:]})
        self.assertEqual((code, [line[2] for line in red(said, OUTSIDE)]), (1, ["77"]), said)

    def test_the_help_text_says_that_a_result_in_words_is_never_red(self):
        """This limit stays. If somebody closes it, the help text has to change too."""
        code, said = check({RESULTS_FILE: LONG.replace("\n## What was hard\n", "\nNine of ten wishes survived the update.\n\n## What was hard\n", 1)})
        self.assertEqual((code, red(said, OUTSIDE)), (0, []), said)
        told = subprocess.run([COMMAND, "--help"], capture_output=True, text=True, timeout=60, check=True).stdout
        self.assertIn("A new sentence with a result in words is never red", " ".join(told.split()))

    def test_a_day_a_version_and_a_command_are_no_such_numbers(self):
        words = "On 24 December 2026, release 2 ran on Debian 13 with 4 processors (`sleep 99`), under Apache-2.0.\n\n```bash\nsleep 88\n```\n<!-- 77 -->\n"
        code, said = check({RESULTS_FILE: LONG.replace("\n## What was hard\n", f"\n{words}\n## What was hard\n", 1)})
        self.assertEqual((code, red(said, OUTSIDE)), (0, []), said)

    def test_a_link_to_an_older_run_at_the_top_is_red(self):
        """The numbers beside it can be the same in two runs."""
        link = f"came along]({last_update_that_passed()})"
        code, said = check({RESULTS_FILE: the_same(LONG, link) and LONG.replace(link, "came along](evidence/golden-2/results/golden-2-2026-12-24-232151.txt)")})
        self.assertEqual(code, 1, said)
        self.assertIn("the result at the top links to", " ".join(line[4] for line in red(said, OUTSIDE)), said)

    def test_the_command_that_hides_one_save_does_what_the_readme_says(self):
        done = subprocess.run(["bash", "-c", the_command()], capture_output=True, text=True, timeout=60, cwd=ROOT)
        [said] = re.findall(r"It prints `(WRONG [^`]+)`", " ".join(LONG.split()))
        self.assertEqual((done.returncode, done.stderr), (1, ""), done.stdout)
        self.assertEqual([line[: len(said)] for line in done.stdout.splitlines() if line.startswith("WRONG")], [said], done.stdout)
        without = re.sub(r"<\(sed '[^']*' (\S+)\)", r"\1", the_command())
        self.assertNotEqual(without, the_command())
        done = subprocess.run(["bash", "-c", without], capture_output=True, text=True, timeout=60, cwd=ROOT)
        self.assertEqual((done.returncode, "WRONG" in done.stdout), (0, False), done.stdout + done.stderr)

    def test_the_command_is_about_the_last_update(self):
        """The numbers beside it are those of the last one."""
        run = f"run={str(last_update_that_passed()).removesuffix('.txt')}\n"
        code, said = check({RESULTS_FILE: the_same(LONG, run) and LONG.replace(run, f"run={EARLIER_UPDATE.removesuffix('.txt')}\n")})
        self.assertEqual(code, 1, said)
        self.assertIn("is not about the newest run that passed", " ".join(line[4] for line in red(said, OUTSIDE)), said)

    def test_a_sentence_that_is_gone_is_red(self):
        """Otherwise a number with new words around it would be read by nobody."""
        code, said = check({RESULTS_FILE: re.sub(r"(MiB) and not", r"\1 against", LONG, count=1)})
        self.assertEqual(code, 1, said)
        self.assertTrue(red(said, OUTSIDE), said)

    def test_the_raw_files_decide(self):
        for name, (code, said) in side_by_side(lambda name: check(RAW[name][1]()), list(RAW)):
            parts, _, about = RAW[name]
            for part in parts:
                with self.subTest(change=name, part=part):
                    self.assertEqual(code, 1, said)
                    self.assertIn(about, " ".join(line[4] for line in red(said, part)), said)

    def test_the_time_without_the_growing_disk_is_red(self):
        """408 seconds is for a disk that doesn't grow with each sleep. The server doesn't count like that any more."""
        page = re.sub(r"\bafter \d+ seconds, with the numbers", "after 408 seconds, with the numbers", read(TEMPLATE))
        self.assertEqual(page.count("after 408 seconds, with the numbers"), 1)
        code, said = check({TEMPLATE: page})
        self.assertEqual(code, 1, said)
        self.assertIn("idle", " ".join(line[4] for line in red(said, SITE)), said)

    def test_a_missing_raw_file_is_red(self):
        for name, (code, said) in side_by_side(lambda name: check(dict.fromkeys(RAW[name][1]())), ["a container needs more", "other times for the idle forks"]):
            with self.subTest(change=name):
                self.assertEqual(code, 1, said)
                self.assertTrue(red(said, SITE), said)

    def test_each_line_names_its_raw_file(self):
        _, said = check()
        for part in (OUTSIDE, SITE):
            for line in lines(said, part):
                named = re.findall(r"(?:evidence|experiments|spikes|crates)/[\w./*-]+", line[4])
                self.assertTrue(named and all(list(ROOT.glob(name)) for name in named), line[0])


class TheTemplate(unittest.TestCase):
    maxDiff = None

    def test_each_number_in_its_own_words_turns_it_red(self):
        text = read(TEMPLATE)
        wanted = {
            "a fork": r"One more fork added (\d+) MiB", "a machine": r"one more whole machine (\d+)", "the idle fork": r"after (\d+) seconds",
            "the sleeps": r"run of (\d+) sleeps", "the people who slept": r"the machines of (\w+) people", "held awake": r"held (\d+) MiB for machines", "held asleep": r"awake, (\d+) asleep",
            "held when back": r"asleep and (\d+) when all", "the storage before": r"rose from ([\d,]+) to", "the storage after": r"to ([\d,]+) MiB and stayed so", "how often a part came back": r"gave a part back (twice)",
            "wishes that came along": r"<b>(\d+) of 10</b> wishes came along", "the target": r"written down (\d+) as the target",
            "one judge": r"<b>(\d+) or 3 of 10</b>", "the other": r"<b>2 or (\d+) of 10</b>", "came out": r"and (\d+) came out",
            "without a conflict": r"<b>(\d+) of \d+</b> wishes: git alone merged", "all that git merged": r"<b>\d+ of (\d+)</b> wishes: git alone merged",
            "unavailable": r"<b>(\d+) of these \d+</b>", "all without a conflict": r"<b>\d+ of these (\d+)</b>", "the answer": r"was unavailable \((\d+)\)",
            "the runs with kills": r"In (\w+) runs on virtax", "the kills": r"our server was killed (\w+) in the middle", "saves of the first run": r"(\d+) in the first run", "saves of the second": r"first run, (\d+) in the second",
            "the steps": r"Our script chose the (\w+) steps",
            "the fork again": r"<b>(\d+) MiB</b> for one more fork", "a container": r"for one more fork, (\d+) for one more container",
        }
        for name, (code, said) in side_by_side(lambda name: check({TEMPLATE: another_number(text, wanted[name], 1)}), list(wanted)):
            with self.subTest(number=name):
                self.assertEqual((code, len(red(said, SITE))), (1, 1), said)

    def test_a_new_number_that_nobody_counts_is_red(self):
        old = the_same(read(TEMPLATE), "<h2>What virtax does here</h2>")
        code, said = check(once(TEMPLATE, old, f"{old}<p>It took 77 tries.</p>"))
        self.assertEqual((code, [line[2] for line in red(said, SITE)]), (1, ["77"]), said)


def last_update_that_passed():
    runs = sorted((ROOT / "evidence/golden-2/results").glob("golden-2-*.txt"))
    said = {run: run.read_text(encoding="utf-8") for run in runs}
    return max(run for run in runs if said[run].endswith("\nended with: 0\n") and (PLANTED not in said[run] or NOT_PLANTED in said[run])).relative_to(ROOT)


def before_the_newest_pass():
    """The repository as it was when this page was online: without the run of 28 December, and with what the README said then. Since that run
    fill.py writes no page any more, because its numbers are those of "the last run that passed"."""
    results, new = "evidence/golden-2/results", "golden-2-2026-12-28-150806"
    then = LONG
    for old, was in ((f"[4 of 4 came along]({results}/{new}.txt), and each of 31 confirmed", f"[3 of 4 came along]({update()}.txt), and each of 32 confirmed"),
                     (f"run={results}/{new}\n", f"run={update()}\n"), ("one of the 31 saves 1,493 times, 276 of them", "one of the 32 saves 1,614 times, 283 of them"),
                     ("The run after them failed too: all four", "The newest run failed too: all four"), (NEWEST_APART, ""),
                     (f" After release 2 had named its new label, the update passed on 28 December: [all 48 checks]({results}/{new}.txt) were ok, "
                      "all 4 wishes came along, and each of 31 confirmed saves was there once.", "")):
        then = the_same(then, old) and then.replace(old, was)
    return {RESULTS_FILE: then} | {f"{results}/{path.name}": None for path in (ROOT / results).glob(f"{new}*")}


def build(changes=None):
    """The front page as evidence/site/README.md says that it is made, by its own two programs."""
    with tempfile.TemporaryDirectory() as folder:
        root = tree(Path(folder) / "tree", before_the_newest_pass() | (changes or {}))
        run, out = root / f"{update()}.txt", Path(folder) / "index.html"
        attacks = Path(folder) / "break-it.html"
        results = root / "evidence/attacks/results"
        subprocess.run([
            ROOT / "evidence/break-it/page", "--out", attacks, "--golden", root / "evidence/golden-3/results/golden-3-2026-12-24-054254.txt",
            "--attacks", results / "live-2026-12-24-0625.json", "--attacks", results / "offline-2026-12-24-2246.json"], check=True, capture_output=True)
        # The folder with the pages has to be beside the run's file, and a link to it is not.
        wish = max((root / "evidence/golden-1/results").glob("golden-1-*[0-9].txt"))
        subprocess.run([
            sys.executable, FILL, "--run", run, "--break-it", attacks, "--template", root / TEMPLATE, "--out", out, "--shown", run.with_name(f"{run.stem}-shown"),
            "--wish-run", wish], check=True, capture_output=True)
        return out.read_text(encoding="utf-8")


@functools.cache
def built():
    return build()


def check_page(page, changes=None):
    """(exit code, what it says) about this built page."""
    with tempfile.TemporaryDirectory() as folder:
        file = Path(folder) / "index.html"
        if page is not None:
            file.write_text(page, encoding="utf-8")
        root = tree(Path(folder) / "tree", before_the_newest_pass() | (changes or {}))
        done = subprocess.run([COMMAND, "--root", root, "--page", file], capture_output=True, text=True, timeout=60, cwd="/")
    if "Traceback" in done.stderr or done.returncode == 2:
        raise AssertionError(done.stderr)
    return of_results((done.returncode, done.stdout))


class TheBuiltPage(unittest.TestCase):
    maxDiff = None

    def test_the_page_of_today_is_right(self):
        code, said = check_page(built())
        self.assertEqual((code, red(said, BUILT)), (0, []), said)
        self.assertGreater(len(lines(said, BUILT)), 40, said)

    def test_since_a_newer_run_has_passed_it_is_red(self):
        """It says that its numbers are those of the last run that passed."""
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "index.html"
            file.write_text(built(), encoding="utf-8")
            code, said = call("--page", str(file))
        self.assertEqual((code, len(red(said, BUILT))), (1, 1), said)
        self.assertIn("a newer run of the update passed", red(said, BUILT)[0][4])

    def test_without_a_page_there_is_no_such_part(self):
        self.assertNotIn(f"== {BUILT}", check()[1])

    def test_a_page_that_is_older_than_the_last_run_is_red(self):
        """On 24 December it said two of two for hours, and the README three of three."""
        runs = sentence_runs()
        numbers = "zero one two three four five six seven eight nine ten".split()
        before, now = numbers[len(runs) - 1], numbers[len(runs)]
        older = build({f"{runs[-1]}.txt": None})
        self.assertIn(f"in {before} of {before} runs", older)
        code, said = check_page(older)
        self.assertEqual(code, 1, said)
        found = red(said, BUILT)
        self.assertEqual((found[0][2], found[0][3]), (before, now), said)
        self.assertIn(f"{before} of {before} runs", found[0][4])
        self.assertIn(f"{now} of {now} runs", found[0][4])

    def test_each_changed_count_is_red(self):
        page = built()
        wanted = {
            "saves": r"<b>(\d+) of \d+</b> saves that got", "looks": r"<b>\d+ of (\d+)</b> looks", "scenes": r"in (\d+) attack scenes",
            "wishes": r"<b>(\d+) of \d+</b> wishes of the run", "runs": r"(\d+) earlier runs did not pass", "sentences": r"with (two) sentences",
            "a fixed one": r"added (\d+) MiB here",
        }
        for name, (code, said) in side_by_side(lambda name: check_page(another_number(page, wanted[name], 1)), list(wanted)):
            with self.subTest(count=name):
                self.assertEqual((code, len(red(said, BUILT))), (1, 1), said)
                changed = red(said, BUILT)[0]
                self.assertNotEqual(changed[2], changed[3], said)

    def test_a_sentence_too_many_or_too_few_is_red(self):
        sentence = "<li><b>7 of 7</b> people liked it</li>"
        fixed = the_same(built(), "<h2>Three numbers against us</h2>")
        for name, page in (("more", built().replace(fixed, fixed + sentence)), ("fewer", built().replace(fixed, ""))):
            with self.subTest(name):
                code, said = check_page(page)
                self.assertEqual((code, bool(red(said, BUILT))), (1, True), said)

    def test_it_reads_the_page_from_a_pipe(self):
        with tempfile.TemporaryDirectory() as folder:
            root = tree(folder, before_the_newest_pass())
            done = subprocess.run([COMMAND, "--root", root, "--page", "-"], input=built(), capture_output=True, text=True, timeout=60, cwd="/")
        code, said = of_results((done.returncode, done.stdout))
        self.assertEqual((code, red(said, BUILT)), (0, []), said + done.stderr)

    def test_a_pipe_on_windows_is_read_as_utf_8_too(self):
        """Python reads a pipe there in the old encoding of the system. Then the quotation marks of the page are other signs."""
        with mock.patch.object(sys, "stdin", io.TextIOWrapper(io.BytesIO(built().encode()), encoding="cp1252")):
            with tempfile.TemporaryDirectory() as folder:
                code, said = of_results(call("--root", str(tree(folder, before_the_newest_pass())), "--page", "-"))
        self.assertEqual((code, red(said, BUILT)), (0, []), said)

    def test_no_page_and_an_empty_one_are_red(self):
        for page in (None, "", "<html></html>"):
            with self.subTest(page=page):
                code, said = check_page(page)
                self.assertEqual((code, bool(red(said, BUILT))), (1, True), said)

    def test_a_run_that_can_not_be_read_is_red_and_says_why(self):
        run = f"{update()}.txt"
        code, said = check_page(built(), {run: "["})
        self.assertEqual((code, bool(red(said, BUILT))), (1, True), said)


if __name__ == "__main__":
    unittest.main()
