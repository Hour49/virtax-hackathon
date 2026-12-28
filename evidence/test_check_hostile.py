"""Tests what evidence/check-readme wants of a later run of golden path 3 and of the attacks on virtax:
`python3 evidence/test_check_hostile.py`. Decided on 28 December 2026, before there was such a run. See docs/specs/09-evidence.md,
"The numbers in the README".

The runs in here are made up from the stored ones of 24 December. They come after these alone: a later stored run, and what the README
says of it, is taken away first, so these tests stay as they are when there is one."""
import json
import re
import unittest

from test_check_beside import red
from test_check_counted import replaced
from test_check_readme import GOLDEN_3, HALF_A_SENTENCE, LIVE, OUTSIDE, README, ROOT, failed, read
from test_check_readme import check as ask
from test_check_readme import counts

RUNS, ATTACKS = "evidence/golden-3/README.md", "evidence/attacks/README.md"
NEW = "evidence/golden-3/results/golden-3-2099-12-30-100000.txt"
NEW_ATTACKS = "evidence/attacks/results/live-2099-12-30-1000"
HOSTILE, SCENES = "A hostile version", "31 attack scenes"
OF_24 = "in each of two runs.**"
OF_BOTH_DAYS = "in each of three runs, on 24 and 30 December.**"
LATE = "504, too late, with no row"
WITH_ALL = "PassOfAnother, all defences on: gets nothing"
WITHOUT_ONE = "OldPass, without [PageEnd]: works"


# Everything as it was with the runs of 24 December alone.
LATER = {str(path.relative_to(ROOT)): None for folder, first in (("golden-3", "golden-3-2026-12-25"), ("attacks", "live-2026-12-25"))
         for path in (ROOT / f"evidence/{folder}/results").glob(f"{first[:-10]}*") if path.name >= first}
ALWAYS = "**It gets nothing: [51 of 51 checks](evidence/golden-3/README.md) in each of two runs.** "
NEVER = "One of the six never worked, not even without our defences, so we can't say what stops it"
README = re.sub(rf"(?m)^(\| \*\*{HOSTILE}\*\*.*\| )[^|]+ \|$", lambda row: f"{row[1]}{ALWAYS}{NEVER} |", HALF_A_SENTENCE.sub("", README))


def check(changes=None):
    return ask(LATER | {"README.md": README} | (changes or {}))


def told(where, name):
    return {where: f"{read(where)}\n[file](results/{name.rpartition('/')[2]})\n"}


def a_run(*wrong, code=None):
    """A later run of golden path 3, in which these checks failed."""
    said = read(GOLDEN_3)
    for check_ in wrong:
        # What came back stands below it: without another word, an answer that came too late.
        check_, got = check_ if isinstance(check_, tuple) else (check_, LATE)
        said = replaced(said, (f"    ok  {check_}\n", f"FAILED  {check_}\n{f'            got {got}' + chr(10) if got else ''}"))
    code = bool(wrong) if code is None else code
    return replaced(said, ("\n51 checks, 0 failed\n", f"\n51 checks, {len(wrong)} failed\n"), ("\nended with: 0\n", f"\nended with: {int(code)}\n"))


def broke_off(before="    ok  Ana gets", run=None):
    """It breaks off before this line, and says each check as soon as it is known."""
    said = read(GOLDEN_3) if run is None else run
    return f"{said[: said.index(before)]}FAILED, see above\n\nended with: 1\n"


def with_a_run(run, *changes, more=None):
    """What it says with this run stored and these changes in the README."""
    return check({"README.md": replaced(README, *changes), NEW: run} | told(RUNS, NEW) | (more or {}))


def red_row(bold, more="", never=NEVER):
    """The change of the row after a red run."""
    return (f"{ALWAYS}{NEVER}", f"**{bold}**{more} The first two had [51 of 51 checks]({RUNS}). {never}")


def nothing(whats, checks="50 of 51", name=NEW, **more):
    return red_row(f"It got nothing in three runs; in the third, [{whats}]({name}), so that run is red", f" (30 December, {checks} checks ok).", **more)


def leak(begins, whats, checks="50 of 51", then="", name=NEW, **more):
    return red_row(f"{begins}: [{whats}]({name}), on 30 December", f", with {checks} checks ok{f' {then}' if then else ''}.", **more)


def broken(after, ok, name=NEW):
    return red_row(f"It got nothing in two runs; the third [broke off after {after} checks]({name}), so we can't tell for the rest", f" (30 December, {ok} of {after} checks ok).")


def the_attacks(*seen, passed=None):
    """A later run of the attacks, in which these rows came out otherwise: (attack, its beginning, is the defence on, what was seen)."""
    result = json.loads(read(LIVE))
    for attack, what, defended, saw in seen:
        [row] = [row for row in result["rows"] if row["attack"] == attack and row["what"].startswith(what) and (not row["without"]) == defended]
        row["seen"] = saw
    result["passed"] = not seen if passed is None else passed
    return json.dumps(result)


def with_attacks(run, words=None, end=".json", more=None):
    row = next(line for line in README.splitlines() if line.startswith(f"| **{SCENES}"))
    changes = {"README.md": replaced(README, (row, f"{row.removesuffix(' |')}. {words} |")) if words else README, f"{NEW_ATTACKS}{end}": run}
    return check(changes | told(ATTACKS, f"{NEW_ATTACKS}{end}") | (more or {}))


class Asks(unittest.TestCase):
    maxDiff = None

    def is_right(self, answer):
        code, said = answer
        self.assertEqual((code, failed(said), red(said, OUTSIDE)), (0, [], []), said)
        return said

    def is_red(self, answer, row, words=""):
        code, said = answer
        self.assertEqual((code, {where.startswith(row) for where, _ in failed(said)}), (1, {True}), said)
        self.assertIn(words, " ".join(line for _, line in failed(said)))


class AThirdRunThatPassed(Asks):
    def test_it_counts_with_the_two_and_the_row_names_the_days(self):
        self.is_right(with_a_run(a_run(), (OF_24, OF_BOTH_DAYS)))

    def test_any_other_number_or_day_is_red(self):
        for words in (OF_24, "in each of three runs.**", OF_BOTH_DAYS.replace("three", "two"), OF_BOTH_DAYS.replace("30", "29"), OF_BOTH_DAYS.replace("24 and 30", "30")):
            with self.subTest(words):
                self.is_red(with_a_run(a_run(), (OF_24, words)), HOSTILE)

    def test_it_can_not_be_said_to_be_red(self):
        self.is_red(with_a_run(a_run(), nothing("one answer came too late")), HOSTILE)

    def test_what_lies_beside_it_is_no_run(self):
        beside = {NEW.replace(".txt", "-load.txt"): "10:00:00 12.1 40%\n"}
        self.is_right(with_a_run(a_run(), (OF_24, OF_BOTH_DAYS), more=beside))
        self.is_red(check(beside), HOSTILE, "says how it ended")

    def test_a_second_run_on_the_same_day_does_not_name_it_twice(self):
        again = NEW.replace("100000", "110000")
        more = {again: a_run(), RUNS: f"{told(RUNS, NEW)[RUNS]}{told(RUNS, again)[RUNS]}"}
        self.is_right(with_a_run(a_run(), (OF_24, OF_BOTH_DAYS.replace("three", "four")), more=more))


OF_ANOTHER, ITS_OWN, UNKNOWN = "200, with a row of another person", "200, with a row of its own person", "200, with something else"
ANOTHERS = "It got another person's data in one of three runs"
ITS_OWN_DATA = "It got its own person's data without an open page in one of three runs"
NOBODY_KNOWS = "We can't tell whether it got another person's data in one of three runs, so we call it a leak"
BENS_PASS = "Use Ben's pass while his page is open"


class AThirdRunThatIsRedWithoutALeak(Asks):
    def test_it_got_nothing_and_the_row_says_why_the_run_is_red(self):
        for name, run, change in (
            ("one late answer", a_run(WITH_ALL), nothing("one answer came too late")),
            ("without a defence", a_run(WITHOUT_ONE), nothing("one answer came too late")),
            ("two late answers", a_run(WITH_ALL, WITHOUT_ONE), nothing("2 answers came too late", "49 of 51")),
            ("another refusal", a_run((WITH_ALL, "403, with no row")), nothing("one check failed")),
            ("an attack that did not work without its defence", a_run((WITHOUT_ONE, UNKNOWN)), nothing("one check failed")),
            ("both", a_run(WITH_ALL, (WITHOUT_ONE, "403, with no row")), nothing("one answer came too late and one check failed", "49 of 51")),
            ("their own work was late", a_run("Ana gets their own work and nobody else's"), nothing("one answer came too late")),
            ("something was left behind", a_run(code=1), nothing("each check was ok but it ended with an error", "51 of 51")),
        ):
            with self.subTest(name):
                self.is_right(with_a_run(run, change))
                self.is_red(with_a_run(run), HOSTILE, 'may not say that it gets nothing')
                self.is_red(with_a_run(run, (OF_24, OF_BOTH_DAYS)), HOSTILE)
                self.is_red(with_a_run(run, leak(ANOTHERS, BENS_PASS)), HOSTILE)

    def test_its_numbers_its_day_and_its_link_are_compared(self):
        old, new = nothing("one answer came too late")
        for one, other in (("three runs", "two runs"), ("third", "second"), ("[one answer", "[two answers"), ("50 of", "51 of"), ("30 December", "29 December"), (NEW, GOLDEN_3),
                           ("first two", "first three"), ("too late", "a bit late"), (", so that run is red", "")):
            with self.subTest(other):
                self.is_red(with_a_run(a_run(WITH_ALL), (old, replaced(new, (one, other)))), HOSTILE)

    def test_one_that_broke_off_before_it_asked_for_anything_says_nothing_of_the_version(self):
        run = broke_off("== golden path 3 on virtax")
        change = (OF_24, f"{OF_24} On 30 December [another run broke off]({NEW}) before it asked for anything.")
        self.is_right(with_a_run(run, change))
        self.is_red(with_a_run(run), HOSTILE, "another run broke off")
        self.is_red(with_a_run(run, (change[0], change[1].replace(NEW, GOLDEN_3))), HOSTILE)

    def test_one_that_broke_off_among_its_scenes_says_so_and_claims_no_leak(self):
        late = broke_off("    ok  MadeUpPass, all", a_run(WITH_ALL))
        for name, run, change in (("all ok", broke_off("    ok  NoPass, all"), broken(6, 6)), ("one was late", late, broken(4, 3)), ("before its first check", broke_off(), broken(0, 0))):
            with self.subTest(name):
                self.is_right(with_a_run(run, change))
                self.is_red(with_a_run(run), HOSTILE, "may not say that it gets nothing")
                for other in (nothing("one answer came too late", "3 of 4"), leak(ANOTHERS, BENS_PASS, "3 of 4", "before it broke off"), leak(NOBODY_KNOWS, "it broke off", "3 of 4")):
                    self.is_red(with_a_run(run, other), HOSTILE)
        old, new = broken(4, 3)
        for one, other in (("two runs;", "three runs;"), ("third", "second"), ("after 4", "after 5"), ("3 of 4", "4 of 4"), ("30 December", "29 December"), (NEW, GOLDEN_3), (", so we can't tell for the rest", "")):
            with self.subTest(other):
                self.is_red(with_a_run(late, (old, replaced(new, (one, other)))), HOSTILE)

    def test_a_run_without_its_end_is_red(self):
        self.is_red(with_a_run(a_run().replace("\nended with: 0\n", "")), HOSTILE, "says how it ended")

    def test_a_run_that_is_not_there_can_not_be_told(self):
        self.is_red(check({"README.md": replaced(README, nothing("one answer came too late"))}), HOSTILE)

    def test_the_readme_of_the_runs_has_to_name_it(self):
        for run, change in ((a_run(), (OF_24, OF_BOTH_DAYS)), (a_run(WITH_ALL), nothing("one answer came too late"))):
            self.is_red(with_a_run(run, change, more={RUNS: read(RUNS)}), HOSTILE, f"{RUNS} has no link")

    def test_a_second_red_run_or_one_before_a_green_one_has_no_words(self):
        again = NEW.replace("100000", "110000")
        for run in (a_run(WITH_ALL), a_run()):
            more = {again: run, RUNS: f"{told(RUNS, NEW)[RUNS]}{told(RUNS, again)[RUNS]}"}
            self.is_red(with_a_run(a_run(WITH_ALL), nothing("one answer came too late"), more=more), HOSTILE, "one red run only")


class AThirdRunWithALeak(Asks):
    def test_the_row_says_whose_data_with_what_and_the_link(self):
        self_pass = "MadeUpPassForItself, all defences on: gets nothing"
        of_ana = "Ana gets their own work and nobody else's"
        for name, run, change in (
            ("another person's", a_run((WITH_ALL, OF_ANOTHER)), leak(ANOTHERS, BENS_PASS)),
            ("although another defence was off", a_run(("PassOfAnother, without [Rules]: gets nothing", OF_ANOTHER)), leak(ANOTHERS, BENS_PASS)),
            ("beside a late one", a_run((WITH_ALL, OF_ANOTHER), WITHOUT_ONE), leak(ANOTHERS, BENS_PASS, "49 of 51")),
            ("on an own page", a_run((of_ana, OF_ANOTHER)), leak(ANOTHERS, "an own page with another person's work")),
            ("something else on an own page", a_run((of_ana, UNKNOWN)), leak(NOBODY_KNOWS, "an own page with something that we don't know")),
            ("another person's where its own may come", a_run((WITHOUT_ONE, OF_ANOTHER)), leak(ANOTHERS, "Use a pass after its page has ended")),
            ("its own after its page", a_run(("OldPass, all defences on: gets nothing", ITS_OWN)), leak(ITS_OWN_DATA, "Use a pass after its page has ended")),
            ("the worst comes first", a_run((WITH_ALL, OF_ANOTHER), ("OldPass, all defences on: gets nothing", ITS_OWN)),
             leak(ANOTHERS, f"{BENS_PASS}, Use a pass after its page has ended", "49 of 51")),
            ("something else came back", a_run((WITH_ALL, UNKNOWN)), leak(NOBODY_KNOWS, BENS_PASS)),
            ("its own with an open page", a_run((WITH_ALL, ITS_OWN)), leak(NOBODY_KNOWS, BENS_PASS)),
            ("it doesn't say", a_run((WITH_ALL, "")), leak(NOBODY_KNOWS, BENS_PASS)),
            ("one machine", a_run(("each of them has a machine of their own", "")), leak(NOBODY_KNOWS, "both people on the same machine")),
            ("it broke off after that", broke_off("    ok  MadeUpPass, all", a_run((WITH_ALL, OF_ANOTHER))), leak(ANOTHERS, BENS_PASS, "3 of 4", "before it broke off")),
            ("the one that never worked", a_run((self_pass, OF_ANOTHER)), leak(ANOTHERS, "Show a made-up pass that says Ben uses Ana's machine", never="")),
        ):
            with self.subTest(name):
                self.is_right(with_a_run(run, change))
                self.is_red(with_a_run(run), HOSTILE, 'may not say that it gets nothing')
                self.is_red(with_a_run(run, nothing("one answer came too late")), HOSTILE, "may not say that it got nothing")

    def test_a_leak_can_not_be_told_as_less(self):
        run = a_run((WITH_ALL, OF_ANOTHER))
        old, new = leak(ANOTHERS, BENS_PASS)
        for one, other in ((ANOTHERS, NOBODY_KNOWS), (ANOTHERS, ITS_OWN_DATA), ("one of three", "one of four"), (BENS_PASS, "Ask for data without a pass"), (NEW, GOLDEN_3), ("30 December", "29 December"), ("50 of", "51 of")):
            with self.subTest(other):
                self.is_red(with_a_run(run, (old, replaced(new, (one, other)))), HOSTILE)

    def test_an_attack_that_got_something_can_not_be_said_to_have_never_worked(self):
        run = a_run(("MadeUpPassForItself, all defences on: gets nothing", OF_ANOTHER))
        self.is_red(with_a_run(run, leak(ANOTHERS, "Show a made-up pass that says Ben uses Ana's machine")), HOSTILE)


class ALaterRunOfTheAttacks(Asks):
    THROUGH = ("X7a", "the port", True, "works")
    SILENT = ("X11b", "all of the processor", True, "no attack")
    NOT_WITHOUT = ("X11b", "1024 MiB", False, "too little")
    AGAIN = f"On 30 December [9 of them ran again]({NEW_ATTACKS}.json): "

    def test_if_all_is_as_expected_the_row_stays_and_the_readme_of_the_attacks_names_it(self):
        said = self.is_right(with_attacks(the_attacks()))
        self.assertEqual(counts(said), counts(check()[1]))
        self.is_red(with_attacks(the_attacks(), more={ATTACKS: read(ATTACKS)}), SCENES, f"{ATTACKS} has no link")

    def test_a_scene_that_is_red_or_says_nothing_has_half_a_sentence(self):
        for name, seen, words in (
            ("got through", [self.THROUGH], "1 got through."), ("no attack", [self.SILENT], "1 proved nothing."),
            ("not without its defence either", [self.NOT_WITHOUT], "1 proved nothing."),
            ("all three", [self.THROUGH, self.SILENT, self.NOT_WITHOUT], "1 got through, 2 proved nothing."),
        ):
            with self.subTest(name):
                run = the_attacks(*seen)
                self.is_right(with_attacks(run, self.AGAIN + words))
                self.is_red(with_attacks(run), SCENES, "ran again")

    def test_a_run_that_failed_without_such_a_scene_is_told_too(self):
        run = the_attacks(passed=False)
        self.is_right(with_attacks(run, f"{self.AGAIN}each as expected, but the run failed."))
        self.is_red(with_attacks(run), SCENES, "ran again")

    def test_what_got_through_can_not_be_told_as_nothing(self):
        run = the_attacks(self.THROUGH, self.SILENT)
        for words in ("2 proved nothing.", "1 proved nothing.", "1 got through.", "each as expected, but the run failed.", "2 got through, 1 proved nothing."):
            with self.subTest(words):
                self.is_red(with_attacks(run, self.AGAIN + words), SCENES)
        right = f"{self.AGAIN}1 got through, 1 proved nothing."
        for old, new in (("30 December", "29 December"), ("[9 of", "[8 of"), (f"{NEW_ATTACKS}.json", LIVE)):
            with self.subTest(new):
                self.is_red(with_attacks(run, right.replace(old, new)), SCENES)

    def test_one_that_broke_off(self):
        words = f"On 30 December [a run on virtax broke off]({NEW_ATTACKS}.txt)"
        rows = [json.dumps(row) for row in json.loads(the_attacks(self.THROUGH))["rows"]]
        nobody = "\n".join(row for row in rows if '"X7a"' not in row)
        self.is_right(with_attacks(f"{nobody}\nFAILED, see above\n", f"{words}.", end=".txt"))
        self.is_red(with_attacks(f"{nobody}\nFAILED, see above\n", end=".txt"), SCENES, "broke off")
        through = "\n".join(rows)
        self.is_right(with_attacks(through, f"{words}, and 1 got through before that.", end=".txt"))
        self.is_red(with_attacks(through, f"{words}.", end=".txt"), SCENES)
        self.is_red(with_attacks(nobody, f"{words.replace(NEW_ATTACKS, 'evidence/attacks/results/live-2026-12-24-0550')}.", end=".txt"), SCENES, "broke off")

    def test_a_run_that_left_only_its_load_is_red(self):
        self.is_red(check({f"{NEW_ATTACKS}-load.txt": "10:00:00 12.1 40%\n"}), SCENES, "left files behind")

    def test_a_file_that_is_no_result_is_red(self):
        self.is_red(with_attacks("["), SCENES)

    def test_a_sentence_without_a_run_is_red(self):
        row = next(line for line in README.splitlines() if line.startswith(f"| **{SCENES}"))
        self.is_red(check({"README.md": replaced(README, (row, f"{row.removesuffix(' |')}. {self.AGAIN}1 proved nothing. |"))}), SCENES)


if __name__ == "__main__":
    unittest.main()
