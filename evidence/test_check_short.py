"""Tests what evidence/check-readme reads in README.md, the short text before docs/RESULTS.md: `python3 evidence/test_check_short.py`. See
docs/specs/09-evidence.md, "The numbers in the README".

Nothing here names a number of the README. The tests change one thing in one of the two texts, or in the raw files."""
import re
import unittest

from test_check_beside import in_a_ledger, red
from test_check_readme import (
    CHANGES, IN_THE_PAUSE, LINE, LONG, NOT_PLANTED, NUMBER, OUTSIDE, PLANTED, RESULTS_FILE, SHORT, SECOND_JUDGE, a_sentence, a_save_less_at_the_end, check_both, did_not_pass, faults, forget, now_says, once, other, read, right_wishes, side_by_side, with_json,
)

SHORT_FILE = "README.md"
THE_REST = f"{SHORT_FILE}: outside of the table"


def short_table():
    """Where its rows begin and end."""
    begin = SHORT.index("\n|---", SHORT.index("\n## What ran\n"))
    begin = SHORT.index("\n", begin + 1) + 1
    return begin, SHORT.index("\n\n", begin) + 1


def its_numbers():
    """Each number of its table, as the reader sees it: not in the address of a link."""
    begin, end = short_table()
    return [match.span(1) for match in NUMBER.finditer(SHORT, begin, end) if match[1]]


def with_other(text, place):
    begin, end = place
    return text[:begin] + other(text[begin:end]) + text[end:]


def parts(said):
    """The titles of the parts that have a FAILED line."""
    title, found = "", []
    for line in said.splitlines():
        if line.startswith("== "):
            title = line[3:]
        elif line.startswith("FAILED") and title not in found:
            found.append(title)
    return found


def replaced(old, new, text=SHORT):
    if text.count(old) != 1:
        raise AssertionError(f"{old!r} is there {text.count(old)} times: change this test")
    return text.replace(old, new)


class BothTexts(unittest.TestCase):
    maxDiff = None

    def test_a_number_that_stands_in_one_of_them_only_and_that_nobody_counts_is_red_there(self):
        for file, text, where in ((SHORT_FILE, SHORT, THE_REST), (RESULTS_FILE, LONG, OUTSIDE)):
            for words in ("It took 77 tries.", "77 of 78 checks passed."):
                with self.subTest(file=file, words=words):
                    code, said = check_both({file: f"{text}\n{words}\n"})
                    self.assertEqual((code, parts(said)), (1, [where]), said)
                    self.assertEqual([line[2] for line in red(said, where)], re.findall(r"\d+", words), said)

    def test_a_result_that_moves_to_the_other_text_is_still_counted_there(self):
        """One sentence that docs/RESULTS.md has, in the README alone, and in both."""
        sentence = "A container needs less (14 MiB)"
        self.assertIn(sentence, LONG)
        with_it, without = f"{SHORT}\n{sentence}.\n", LONG.replace(sentence, "A container needs less")
        for name, long, where in (("in the README alone", without, [THE_REST]), ("in both", LONG, [THE_REST])):
            with self.subTest(name):
                code, said = check_both({SHORT_FILE: with_it, RESULTS_FILE: long})
                self.assertEqual((code, parts(said)), (0, []), said)
                code, said = check_both({SHORT_FILE: with_it.replace("14 MiB", "15 MiB"), RESULTS_FILE: long})
                self.assertEqual((code, parts(said)), (1, where), said)
                self.assertIn("one more container", " ".join(line[4] for line in red(said, THE_REST)), said)
        code, said = check_both({RESULTS_FILE: without})
        self.assertEqual((code, parts(said)), (1, [OUTSIDE]), said)

    def test_one_text_that_is_missing_is_red(self):
        for file in (SHORT_FILE, RESULTS_FILE):
            with self.subTest(file):
                code, said = check_both({file: None})
                self.assertEqual(code, 1, said)
                self.assertIn(file, said)

    def test_the_command_that_hides_a_save_is_about_the_newest_run_in_both(self):
        code, said = check_both({SHORT_FILE: f"{SHORT}\n```bash\nrun=evidence/golden-2/results/golden-2-2026-12-24-232151\n```\n"})
        self.assertEqual(code, 1, said)
        self.assertIn("the command that hides one save is not about the newest run", said)

    def test_the_result_at_the_top_is_about_the_newest_run_in_both(self):
        code, said = check_both({SHORT_FILE: f"{SHORT}\n[Some came along](evidence/golden-2/results/golden-2-2026-12-24-232151.txt).\n"})
        self.assertEqual(code, 1, said)
        self.assertIn("the result at the top links to evidence/golden-2/results/golden-2-2026-12-24-232151.txt", said)

    def test_the_first_day_is_right_each_time_that_it_is_said(self):
        code, said = check_both({SHORT_FILE: replaced("The first commit is from 23 December 2026", "The first commit is from 22 December 2026")})
        self.assertEqual((code, parts(said)), (1, ["Written by AI agents"]), said)

    def test_the_sentence_about_the_lines_of_rust_stands_in_one_of_them(self):
        code, said = check_both({SHORT_FILE: f"{SHORT}\n{a_sentence(lines='191,000', tests='126,000')}.\n"})
        self.assertEqual((code, parts(said)), (1, ["Written by AI agents"]), said)
        self.assertIn("2 times, and once was wanted", said)


class TheShortTable(unittest.TestCase):
    maxDiff = None

    def test_each_of_its_numbers_turns_its_own_row_red(self):
        places = its_numbers()
        self.assertGreater(len(places), 12, "this test no longer finds the numbers of the table")
        _, said = check_both()
        titles = [line[3:] for line in said.splitlines() if line.startswith(f"== {SHORT_FILE}: ")]
        counted = [line[2] for title in titles if title != THE_REST for line in lines_of(said, title)]
        self.assertEqual(counted, [SHORT[begin:end] for begin, end in places])
        begin, _ = short_table()
        for place, (code, said) in side_by_side(lambda one: check_both({SHORT_FILE: with_other(SHORT, one)}), places):
            row = SHORT.count("\n", begin, place[0])
            with self.subTest(row=titles[row], number=SHORT[slice(*place)]):
                # The number may stand in the first cell, which is the title.
                now = [line[3:] for line in said.splitlines() if line.startswith(f"== {SHORT_FILE}: ")]
                self.assertEqual((code, parts(said)), (1, [now[row]]), said)

    def test_a_row_that_is_new_or_gone_is_red(self):
        begin, end = short_table()
        rows = SHORT[begin:end].splitlines(keepends=True)
        code, said = check_both({SHORT_FILE: SHORT[:end] + "| **A new thing** | Containers | It works, seven of seven times |\n" + SHORT[end:]})
        self.assertEqual((code, parts(said)), (1, [f"{SHORT_FILE}: A new thing"]), said)
        for gone, (code, said) in side_by_side(lambda row: check_both({SHORT_FILE: SHORT.replace(row, "")}), rows):
            with self.subTest(gone=gone[:40]):
                self.assertEqual(code, 1, said)
                self.assertIn("the table has no such row any more", said)

    def test_without_the_table_it_is_red(self):
        code, said = check_both({SHORT_FILE: replaced("\n## What ran\n", "\n## Something else\n")})
        self.assertEqual(code, 1, said)
        self.assertIn(f'{SHORT_FILE} has no table below "## What ran"', said)

    def test_its_numbers_come_from_the_raw_files(self):
        """One more stored run, and what docs/RESULTS.md says of it doesn't matter here."""
        a_way = read("evidence/golden-1/results/golden-1-2026-12-28-175758.txt").replace("\nended with: 0\n", "\nended with: 1\n")
        for files, row in (({"evidence/golden-1/results/golden-1-2099-01-01-000000.txt": a_way}, "A wish,"),
                           (CHANGES["a wish less on virtax"][1](), "Ten wishes on virtax"), (CHANGES["a check on virtax was red"][1](), "Ten wishes on virtax")):
            with self.subTest(row):
                code, said = check_both(files)
                self.assertEqual(code, 1, said)
                self.assertTrue(any(title.startswith(f"{SHORT_FILE}: {row}") for title in parts(said)), said)

    def test_what_the_judges_found_is_counted_in_the_long_text_only(self):
        """Since 1 January 2027 the README says how the ten runs ended and links to docs/RESULTS.md for what the judges found, in both rounds."""
        for files, row in ((with_json(SECOND_JUDGE, lambda rows: right_wishes(rows)[0][0].update(holds=False)), "Ten wishes through our own builder"),
                           (CHANGES["one judge calls a line less right"][1](), "Ten wishes on virtax")):
            with self.subTest(row):
                code, said = check_both(files)
                self.assertEqual(code, 1, said)
                self.assertTrue(any(title.startswith(row) for title in parts(said)), said)
                self.assertFalse([title for title in parts(said) if title.startswith(SHORT_FILE)], said)
        begin, end = short_table()
        for words in ("right in every line", "lines right"):
            self.assertNotIn(words, SHORT[begin:end])
        code, said = check_both({SHORT_FILE: replaced("](docs/RESULTS.md#what-ran-and-what-didnt-pass) |", "](docs/KNOWN.md) |")})
        self.assertEqual((code, parts(said)), (1, [f"{SHORT_FILE}: Ten wishes on virtax, one run each, with a real AI"]), said)
        self.assertIn("the row does not link to the table of docs/RESULTS.md", said)
        code, said = check_both({SHORT_FILE: replaced(". [What AI judges found in them", ". Two AI judges each found 31 of 45 lines right. [What AI judges found in them")})
        self.assertEqual((code, parts(said)), (1, [f"{SHORT_FILE}: Ten wishes on virtax, one run each, with a real AI"]), said)
        self.assertIn("nobody counts this number", said)

    def test_after_a_red_run_it_may_not_say_that_the_hostile_version_gets_nothing(self):
        name = max(re.findall(r"results/(golden-3-[\d-]+\.txt)", read("evidence/golden-3/README.md")))
        run = read(f"evidence/golden-3/results/{name}")
        line = re.search(r"(?m)^    ok  (PassOfAnother, all defences on: gets nothing)\n", run)
        leaked = run.replace(line[0], f"FAILED  {line[1]}\n            got 200, with a row of another person\n").replace("\n51 checks, 0 failed\n", "\n51 checks, 1 failed\n").replace("\nended with: 0\n", "\nended with: 1\n")
        new = "golden-3-2099-01-01-000000.txt"
        code, said = check_both({f"evidence/golden-3/results/{new}": leaked, "evidence/golden-3/README.md": f"{read('evidence/golden-3/README.md')}\n[file](results/{new})\n"})
        self.assertEqual(code, 1, said)
        self.assertIn(f"{SHORT_FILE}: A hostile version asks for another person's data in six ways", parts(said))

    def test_it_says_that_other_runs_did_not_pass(self):
        code, said = check_both({SHORT_FILE: replaced(" Other runs did not pass, see below", "")})
        self.assertEqual((code, len(parts(said))), (1, 1), said)
        self.assertIn('the row does not say "Other runs did not pass, see below"', said)

    def test_it_says_once_how_often_the_update_passed(self):
        for words in (" The newest run passed too.", " It passed once more.", " The newest run is another one."):
            with self.subTest(words):
                code, said = check_both({SHORT_FILE: replaced("Other runs did not pass, see below", f"Other runs did not pass, see below.{words}")})
                self.assertEqual((code, len(parts(said))), (1, 1), said)
                self.assertIn("the row says once how often it passed", said)


class BesideTheShortTable(unittest.TestCase):
    maxDiff = None

    def test_each_number_that_it_counts_turns_it_red(self):
        _, said = check_both()
        counted = sorted(line[2].lower() for line in lines_of(said, THE_REST))
        self.assertGreater(len(counted), 12, said)
        begin, end = short_table()
        hidden = SHORT[:begin] + re.sub(r"[^\n]", " ", SHORT[begin:end]) + SHORT[end:]
        for hide in (r"(?s)```.*?```|<!--.*?-->", r"`[^`\n]*`|\]\([^)]*\)|(?m:^\d+\. )|\b\d+ December(?: \d{4})?"):
            hidden = re.sub(hide, lambda found: " " * len(found[0]), hidden)
        places = [found.span() for found in re.finditer(rf"\b(?:{'|'.join(sorted(set(counted), key=len, reverse=True))})\b", hidden, re.I)]
        turned = []
        for place, (_, said) in side_by_side(lambda one: check_both({SHORT_FILE: with_other(SHORT, one)}), places):
            found = [line for line in red(said, THE_REST)]
            if len(found) == 1 and found[0][2] == other(SHORT[slice(*place)]):
                turned.append(SHORT[slice(*place)].lower())
        self.assertEqual(sorted(turned), counted)

    def test_the_raw_output_at_the_top_is_the_one_of_the_newest_kill_run(self):
        saves = re.search(r"(?m)^    ok  after going back: each of (\d+) answered saves is there once.*\n", SHORT)
        later = re.search(r"(?m)^    ok  after going forward: each of (\d+) answered saves is there once.*\n", SHORT)
        sums = re.search(r"(?m)^\d+ checks, 0 failed\n", SHORT)
        link = re.search(r"From \[the raw output\]\((evidence/kill-switch/results/[^)]+)\)", SHORT)
        for name, (old, new) in {
            "another number": (saves[0], saves[0].replace(saves[1], str(int(saves[1]) + 1))), "another number after the second kill": (later[0], later[0].replace(later[1], str(int(later[1]) + 1))), "another sum": (sums[0], "49 checks, 0 failed\n"),
            "a line that nobody printed": (saves[0], f"{saves[0]}    ok  nothing was lost\n"), "words cut from a line": (saves[0], saves[0].replace(": wanted and got '0'", "")),
            "another order": (sums[0], f"{sums[0]}{saves[0]}"), "an older run": (link[1], "evidence/kill-switch/results/kill-switch-2026-12-25-051828.txt"),
        }.items():
            with self.subTest(name):
                self.assertIn(old, SHORT)
                code, said = check_both({SHORT_FILE: SHORT.replace(old, new, 1)})
                self.assertEqual((code, parts(said)), (1, [THE_REST]), said)
                self.assertIn("the raw output at the top", said)

    def test_who_has_which_version_comes_from_the_kill_runs(self):
        name = "evidence/kill-switch/results/kill-switch-2026-12-25-043751.txt"
        self.assertIn("|put-away", read(name))
        code, said = check_both({name: read(name).replace("|put-away", "|main")})
        self.assertEqual((code, parts(said)), (1, [THE_REST]), said)
        self.assertIn("other versions in one kill run than in another", said)

    def test_the_part_of_the_tests_is_worked_out(self):
        """Its two numbers may each be five percent away, and so may this one."""
        _, said = check_both()
        self.assertRegex(said, r"(?m)^    ok  2/3  0\.6\d  the part of tests and fakes")
        for words in ("one third", "three thirds", "most"):
            with self.subTest(words):
                code, said = check_both({RESULTS_FILE: replaced("of them, two thirds, tests", f"of them, {words}, tests", LONG)})
                self.assertEqual((code, parts(said)), (1, ["Written by AI agents"]), said)

    def test_what_it_says_of_the_kills_comes_from_all_stored_runs(self):
        """The first screen says it in place of a row of the short table, so it has to turn red whenever that row did."""
        older = "evidence/kill-switch/results/kill-switch-2026-12-25-043751"
        other_people = {f"{name}.txt": read(f"{name}.txt").replace("\npupil-6|main", "") for name in (older, older.replace("043751", "051828"), IN_THE_PAUSE)}
        its_commit = re.search(r"(?m)^commit: .*", read(f"{older}.txt"))[0]
        for name, change, about in (
            ("one more run", {f"{older[:-6]}060000{end}": read(f"{older}{end}") for end in (".txt", "-saves.txt")}, "  4  stored runs in which the real server was killed"),
            ("a run less", {f"{older}.txt": None, f"{older}-saves.txt": None}, "  2  stored runs in which the real server was killed"),
            ("a run that did not pass", once(f"{older}.txt", "\nended with: 0\n", "\nended with: 1\n"), "did not pass"),
            ("an answered save that is missing", once(f"{IN_THE_PAUSE}.txt", "    ok  after going back: each of", "FAILED  after going back: each of"), "has 48 and 1"),
            ("a save less in the newest run", a_save_less_at_the_end(IN_THE_PAUSE), "the raw output at the top"),
            ("nine people", other_people, "  9  people in the stored list"),
            ("a person less who saves", {f"{IN_THE_PAUSE}-saves.txt": read(f"{IN_THE_PAUSE}-saves.txt").replace(" save-pupil-6-", " save-pupil-5-")}, "  5  people who sent a save"),
            ("another release", once(f"{older}.txt", "after going forward: the release, the gate and the columns: wanted and got 'release-2 ", "after going forward: the release, the gate and the columns: wanted and got 'release-1 "), "did not have the releases of"),
            ("a commit that nobody has", once(f"{older}.txt", its_commit, f"commit:   {'0' * 40}"), "git show"),
        ):
            with self.subTest(name):
                code, said = check_both(change)
                self.assertEqual(code, 1, said)
                self.assertIn(about, "\n".join(line[0] for line in red(said, THE_REST)), said)

    def test_who_came_along_comes_from_the_ledgers_of_the_kills(self):
        newest, last = f"{IN_THE_PAUSE}-killed-after.ledger", "WHERE state = 'switching'"
        for name, command, about in (
            ("one more came along", f"""UPDATE updates SET rest = json_set(rest, '$.versions.put-away.tries.last', json('{{"built": {{"how": "carried_over"}}}}')) {last}""", "  1/2  versions that git alone carried over"),
            ("an old version isn't safe", f"UPDATE updates SET rest = json_set(rest, '$.versions.put-away.old_version.safety', 'not_safe') {last}", "  2/3  versions that didn't come along"),
            ("a version less", f"UPDATE updates SET rest = json_remove(rest, '$.versions.put-away') {last}", "  3/4  versions in the update"),
            ("an AI wrote one", f"UPDATE updates SET rest = json_set(rest, '$.versions.handed-in.tries.last.built.how', 'written') {last}", "an AI wrote (written)"),
            ("no update was under way", f"UPDATE updates SET state = 'stopped' {last}", "an update that was switching"),
        ):
            with self.subTest(name):
                code, said = check_both(in_a_ledger(newest, command))
                self.assertEqual((code, parts(said)), (1, [THE_REST]), said)
                self.assertIn(about, "\n".join(line[0] for line in red(said, THE_REST)), said)

    def test_the_other_new_sentences_come_from_the_raw_files(self):
        release, step = "releases/release-2/release.json", "crates/updates/src/compare/step.rs"
        merged = "evidence/first-test-2/run/wish-08/move/result.json"
        a_wish = "evidence/first-test-2/run/wish-01/build-1/change.txt"
        two_fields = with_json(release, lambda its: its["operation_renames"][0]["renamed_fields"].update(id="number"))
        for name, change, about in (
            ("a merge more had a conflict", with_json(merged, lambda its: its.update(conflicts=["public/app.css"])), "  3  wishes that git merged without a conflict"),
            ("two renamed fields", two_fields, "  2  renamed fields"),
            ("no field was renamed", with_json(release, lambda its: its["operation_renames"][0].pop("renamed_fields")), "reads none of the fields"),
            ("one of the three reads another field", {a_wish: read(a_wish).replace("['deadline']", "['title']")}, "reads none of the fields"),
            ("a sixth world", once(step, "five: [&RecordedStep; 5]", "five: [&RecordedStep; 6]"), "  6  set, the worlds"),
            ("a fault less was noticed", with_json(faults(), forget("F01")), "  18  faults that some test notices"),
            ("the rule finds one less", with_json(faults(), forget("F13")), "  1  faults that no test noticed in"),
            ("a faulty version is not stopped", with_json(faults(), now_says("F14", "asks")), "  17  faulty versions that at least one test stops"),
        ):
            with self.subTest(name):
                code, said = check_both(change)
                self.assertEqual(code, 1, said)
                self.assertIn(about, "\n".join(line[0] for line in red(said, THE_REST)), said)

    def test_one_line_for_each_thing_to_do_is_counted_in_the_plan(self):
        code, said = check_both(once("evidence/plans/wishes.md", "**Done when**\n\n- ", "**Done when**\n\n- One thing more.\n- "))
        # The judges of the runs on virtax have no answer for it either, so that row is red in both texts. The row of the round in containers
        # left the README on 1 January 2027, and the long row holds its count since.
        on_virtax = [title for title in parts(said) if "Ten wishes on virtax" in title]
        self.assertEqual((code, len(on_virtax), [title for title in parts(said) if title not in on_virtax]), (1, 2, ["Ten wishes through our own builder"]), said)
        self.assertIn("40/41 lines judged for each line", said)

    def test_a_sentence_that_is_gone_is_red(self):
        for old, new in (("git merged 4 of our 10 wishes into", "git merged some of our wishes into"), ("of the newest of [three runs]", "of the newest of [our runs]"),
                         ("the kill runs all had the same four wishes", "the kill runs all had the same wishes"), ("two only by a rule", "some only by a rule"),
                         ("In three runs we killed our server", "In our runs we killed our server"), ("still there, exactly once", "still there"), ("all by one renamed field", "all by a renamed field"), ("only one of the four versions]", "only some of the versions]"), ("While six of the ten (test programs) save", "While some of them (test programs) save"),
                         ("three of the four wishes came along", "most of the wishes came along"), ("Two attacks still work: two", "Attacks still work: two"),
                         ("one page was an error page", "there was an error page"), ("Our comparison still stops some harmless changes", "Our comparison stops harmless changes"),
                         ("Other update runs [did not pass]", "Update runs [did not pass]"), ("an AI got ten wishes, one run each", "an AI got wishes"), ("A wish that was kept isn't always right in every detail", "A wish that was kept is right"),
                         ("That ran once, with the machines", "That ran, with the machines"), ("3 were stopped or not tried", "Some were stopped or not tried")):
            with self.subTest(new):
                code, said = check_both({SHORT_FILE: replaced(old, new)})
                self.assertEqual((code, parts(said)), (1, [THE_REST]), said)

    def test_the_line_about_the_update_points_to_the_newest_run_in_these_words_only(self):
        words = "The newest run, counted apart, [passed too](docs/RESULTS.md#what-doesnt-work)."
        for others in ("", "The newest run passed too.", f"{words} It passed a seventh time.", words.replace("docs/RESULTS.md", "")):
            with self.subTest(others):
                code, said = check_both({SHORT_FILE: replaced(words, others)})
                self.assertEqual((code, parts(said)), (1, [THE_REST]), said)

    def test_one_more_run_that_did_not_pass_turns_its_count_red(self):
        normal = did_not_pass(newest=True)
        code, said = check_both({"evidence/golden-2/results/golden-2-2099-01-01-000000.txt": read(normal)})
        self.assertEqual(code, 1, said)
        self.assertIn(THE_REST, parts(said))
        code, said = check_both({"evidence/golden-2/results/golden-2-2099-01-01-000000.txt": replaced(NOT_PLANTED, f"{PLANTED}missed-deadlines", read(normal))})
        self.assertNotIn(THE_REST, parts(said), "a planted run is none of them")


def lines_of(said, part):
    _, _, below = said.partition(f"== {part}\n")
    return [LINE.fullmatch(line) for line in re.split(r"(?m)^== |^\d+ numbers, ", below)[0].splitlines()]


if __name__ == "__main__":
    unittest.main()
