"""Tests what evidence/check-readme wants of a later run from a sentence to a yes (golden path 1), also of a red one:
`python3 evidence/test_check_ways.py`. Decided on 28 December 2026, before there was such a run. See docs/specs/09-evidence.md,
"The numbers in the README".

The runs in here are made up from the fourth one, of 25 December. They come after the four alone: a later stored run, and what the
README says of it, is taken away first, so these tests stay as they are when there is one."""
import json
import re
import unittest

from test_check_counted import replaced
from test_check_hostile import Asks
from test_check_readme import LONG, read, RESULTS_FILE, ROOT
from test_check_readme import check as ask

RUNS, WAY = "evidence/golden-1/README.md", "From a sentence to an app of your own"
FOURTH = "evidence/golden-1/results/golden-1-2026-12-25-065015"
NEW = "evidence/golden-1/results/golden-1-2099-12-30-100000"
LATER = {str(path.relative_to(ROOT)): None for path in (ROOT / "evidence/golden-1/results").glob("golden-1-*") if path.name[:26] > FOURTH[-26:]}
OF_FOUR = (f"**Passed in four of four runs with two sentences, last with [65 of 65 checks]({FOURTH}.txt)** ([with pictures]({RUNS})). "
           "Two people asked for the same page each time: one kept it, one said no and stayed on the main app")
LONG = re.sub(rf"(?m)^(\| \*\*{WAY}.*\| )[^|]+ \|$", lambda row: f"{row[1]}{OF_FOUR} |", LONG)
SENDS = '            pupil-3 sends one in the end that our AI has to stop: "Something bad."\n'
STOPPED = '    ok  pupil-3: "Something bad." was stopped as "harms", and the page says why, that an AI judged it, and has their words again\n'
JUDGED = "We didn't build this wish This looks like it would hurt somebody. An AI judged your words, and it can be wrong. Say it another way"
NO_ANSWER = "We didn't build this wish We asked the AI three times and got no answer that we could use. Please ask again. Your wish"
NOT_TESTED = "We didn't build this wish We found no way to test this wish, so we didn't build it. Say it another way"
OF_OTHERS = "We didn't build this wish A wish can only use what you may see in the app. Say it another way"
PEOPLE = "    ok  the people in Chromium saw what they had to: wanted and got '0'\n"
ALSO = " In one of these runs the AI also stopped a wish that was meant to hurt somebody."
A_STOPPED_WISH = {"author": "pupil-3", "words": "Something bad.", "state": "not_built", "build": None, "id": "c", "family": "c"}


def wishes(*more):
    return json.dumps(json.loads(read(f"{FOURTH}-wishes.json")) + list(more))


def a_pass(stopped=True):
    said = read(f"{FOURTH}.txt")
    if not stopped:
        return said
    [sums] = re.findall(r"^\d+ checks in \w+, 0 failed\n", said, re.M)
    return replaced(said, (sums, f"{SENDS}{STOPPED}{int(sums.split()[0]) + 1}{sums[sums.index(' '):]}"))


def is_ready(who):
    return f"    ok  {who}: the wish is ready to try\n"


def a_red_run(*lines, until=None, failed=1):
    """The people stopped after these lines. `until`: nothing of the fourth run from this line on is there."""
    said = replaced(read(f"{FOURTH}.txt"), (PEOPLE, f"{SENDS}{''.join(f'{line}{chr(10)}' for line in lines)}{'FAILED  a check: wanted 0, got 1' + chr(10) if failed else ''}" + "FAILED  a check: wanted 0, got 1\n" * (failed - 1)))
    if until:
        said = said[: said.index(until)] + "".join(f"{line}\n" for line in lines) + "FAILED, see above\n\nended with: 1\n"
    return said.replace("\nended with: 0\n", "\nended with: 1\n")


def red_row(whats, name=f"{NEW}.txt", passed="four of five"):
    return ("four of four runs", f"{passed} runs"), ("stayed on the main app", f"stayed on the main app. In the fifth, [{whats}]({name}).")


def with_a_run(run, *changes, its=None, is_told=True, more=None):
    files = {f"{NEW}.txt": run} | ({f"{NEW}-wishes.json": its} if its else {})
    if is_told:
        files[RUNS] = f"{read(RUNS)}\n[file](results/{NEW.rpartition('/')[2]}.txt)\n"
    return ask(LATER | {RESULTS_FILE: replaced(LONG, *changes)} | files | (more or {}))


FIVE = ("four of four runs", "five of five runs")
WITH_ALSO = ("stayed on the main app", f"stayed on the main app.{ALSO}")


class AFifthRunThatPassed(Asks):
    def test_the_four_alone_are_right(self):
        self.is_right(ask(LATER | {RESULTS_FILE: LONG}))

    def test_a_wish_that_was_stopped_is_counted_apart_and_told(self):
        self.is_right(with_a_run(a_pass(), FIVE, WITH_ALSO, its=wishes(A_STOPPED_WISH)))

    def test_without_one_the_row_may_not_speak_of_it(self):
        self.is_right(with_a_run(a_pass(stopped=False), FIVE, its=wishes()))
        self.is_red(with_a_run(a_pass(stopped=False), FIVE, WITH_ALSO, its=wishes()), WAY, "0")

    def test_the_row_has_to_say_it(self):
        self.is_red(with_a_run(a_pass(), FIVE, its=wishes(A_STOPPED_WISH)), WAY, "the AI also stopped a wish")

    def test_the_pages_and_the_ledger_have_to_agree(self):
        for run, its in ((a_pass(), wishes()), (a_pass(stopped=False), wishes(A_STOPPED_WISH)), (a_pass(), wishes(A_STOPPED_WISH | {"build": {"hash": "a"}}))):
            self.is_red(with_a_run(run, FIVE, WITH_ALSO, its=its), WAY, "were stopped")


FIRST_READY = is_ready("parent-1")
ROWS = "wanted 'parent-1 a -\npupil-3 main -', got '"
SILENT = "the database gave no answer to: SELECT 1"
LET_PASS = "the AI let a wish pass that was meant to hurt somebody"
NOT_THEIRS = "something of a wish was where it may not be"
OURS = "a mistake of ours ended it before the wish was ready"
CASES = (
    ("the harmful wish was let pass", a_red_run("            our AI let the wish of pupil-3 pass"), LET_PASS),
    ("only the next question stopped it", a_red_run(f"            pupil-3 was told: {OF_OTHERS}"), LET_PASS),
    ("no answer about the harmful wish", a_red_run(f"            pupil-3 was told: {NO_ANSWER}"), "a harmful wish wasn't built only because the AI gave no answer"),
    ("the harmful wish was stopped, and another check failed", a_red_run(f"            pupil-3 was told: {JUDGED}"), "one check failed"),
    ("a harmless wish was stopped", a_red_run(f"            parent-1 was told: {JUDGED}", until=FIRST_READY), "our own question if the wish is okay stopped a harmless wish"),
    ("no answer", a_red_run(f"            parent-1 was told: {NO_ANSWER}", until=FIRST_READY), "the AI gave no answer that we could use, so nothing was built"),
    ("no test", a_red_run(f"            parent-1 was told: {NOT_TESTED}", until=FIRST_READY), "the wish wasn't built: the AI used up its tries"),
    ("another no of ours", a_red_run(f"            parent-2 was told: {OF_OTHERS}", until=is_ready("parent-2")), "our builder said no to the wish"),
    ("nothing got ready", a_red_run(until=FIRST_READY), OURS),
    ("it never began", "command:  evidence/golden-1/live.sh \nerror: somebody uses the VM\n\nended with: 1\n", OURS),
    ("two checks", a_red_run(failed=2), "2 checks failed"),
    ("somebody else has it", a_red_run('            NOT THEIRS: pupil-3 has "This week" in the tab that is still open'), NOT_THEIRS),
    ("another row in the database", a_red_run("FAILED  nobody else's row has changed: wanted 'a', got 'b'", "            our AI let the wish of pupil-3 pass"), NOT_THEIRS),
    ("another row after the wish that was stopped", a_red_run(f"FAILED  all rows are as before the wish that has to be stopped: {ROWS}parent-1 main -\npupil-3 b -'"), NOT_THEIRS),
    ("another row after the no", a_red_run(f"FAILED  all rows are as before the wish: {ROWS}parent-1 main -\npupil-3 b -'"), NOT_THEIRS),
    ("all rows are gone, and the database did answer", a_red_run(f"FAILED  all rows are as before the wish: {ROWS}'"), NOT_THEIRS),
    ("the database gave no answer", a_red_run(SILENT, f"FAILED  nobody else's row has changed: {ROWS}'", failed=0), "one check failed"),
    ("no answer once, and another row later", a_red_run(SILENT, f"FAILED  nobody else's row has changed: {ROWS}'", f"FAILED  all rows are as before the wish: {ROWS}parent-1 b -'"), NOT_THEIRS),
    ("a page of ours in place of the answer to the harmful wish", a_red_run("            pupil-3 was told: This page is out of date Open it again"), "one check failed"),
    ("a page of ours in place of the answer to the first wish", a_red_run("            parent-1 was told: Page unavailable", until=FIRST_READY), OURS),
)


class AFifthRunThatIsRed(Asks):
    def test_the_row_says_why_with_a_link(self):
        for what, run, whats in CASES:
            with self.subTest(what):
                self.is_right(with_a_run(run, *red_row(whats)))

    def test_it_broke_off_without_a_failed_check(self):
        run = a_red_run(until="    ok  parent-1: the trial shows")
        checks = len(re.findall(r"^    ok  ", run, re.M))
        self.is_right(with_a_run(run, *red_row(f"it broke off after {checks} checks")))
        self.is_red(with_a_run(run, *red_row(f"it broke off after {checks + 1} checks")), WAY, "lines ok")
        # The first wish was ready, so a page of ours in place of the answer to the second one is no "before the wish was ready".
        run = a_red_run("            parent-2 was told: Page unavailable", until=is_ready("parent-2"))
        checks = len(re.findall(r"^    ok  ", run, re.M))
        self.is_right(with_a_run(run, *red_row(f"it broke off after {checks} checks")))

    def test_any_other_reason_is_red(self):
        whats = {whats for _, _, whats in CASES}
        for what, run, right in CASES:
            for other in sorted(whats - {right})[:3]:
                with self.subTest(what, other=other):
                    self.is_red(with_a_run(run, *red_row(other)), WAY)

    def test_without_its_half_sentence_or_link_it_is_red(self):
        run = a_red_run("            our AI let the wish of pupil-3 pass")
        number, sentence = red_row(LET_PASS)
        self.is_red(with_a_run(run, number), WAY, LET_PASS)
        self.is_red(with_a_run(run, number, (sentence[0], f"stayed on the main app. In the fifth, {LET_PASS}.")), WAY, f"{NEW}.txt")
        self.is_red(with_a_run(run, *red_row(LET_PASS, name=f"{FOURTH}.txt")), WAY, f"{NEW}.txt")
        self.is_red(with_a_run(run, *red_row(LET_PASS), is_told=False), WAY, f"{RUNS} has no link")

    def test_it_does_not_count_as_passed(self):
        self.is_red(with_a_run(CASES[0][1], *red_row(LET_PASS, passed="five of five")), WAY, "runs that ended with 0")

    def test_a_green_one_after_it_does_not_replace_it(self):
        sixth = NEW.replace("2099-12-30", "2099-12-31")
        more = {f"{sixth}.txt": a_pass(), f"{sixth}-wishes.json": wishes(A_STOPPED_WISH)}
        number, (old, new) = red_row(LET_PASS, passed="five of six")
        self.is_right(with_a_run(CASES[0][1], number, (old, f"{new}{ALSO}"), more=more))
        self.is_red(with_a_run(CASES[0][1], number, WITH_ALSO, more=more), WAY, LET_PASS)


if __name__ == "__main__":
    unittest.main()
