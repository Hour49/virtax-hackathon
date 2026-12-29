"""What own_test, red_without, why_stopped, stopped_in, owner_checks_of and cards_of in helpers.sh make of what the builder writes into the log and into the ledger, and
what the end of live.sh says about the AI."""
import json
import os
import sqlite3
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
WISH, OTHER = "a" * 32, "b" * 32


def line(passed, try_number=1, wish=WISH, own="true", steps=5):
    return (
        f" INFO yours_wishes::build::code: a test ran with the change wish={wish} "
        f"try_number={try_number} own={own} steps={steps} passed={passed}\n"
    )


TROUBLE = f" WARN yours_wishes::build::steps: our own side is in trouble wish={WISH} step=code kind=fleet\n"


def own_test(*lines):
    with tempfile.TemporaryDirectory() as work:
        versions = [{"author": "parent-1", "id": WISH}, {"author": "parent-2", "id": OTHER}]
        Path(work, "ledger.json").write_text(json.dumps({"versions": versions}))
        Path(work, "control.said").write_text("".join(lines))
        command = ["bash", "-euc", '. "$0"; work=$1; own_test parent-1', str(HERE / "helpers.sh"), work]
        return subprocess.run(command, check=True, capture_output=True, text=True).stdout.strip()


class OwnTest(unittest.TestCase):
    def test_two_passes(self):
        self.assertEqual(own_test(line("true"), line("true")), "true true")

    def test_trouble_of_ours_repeats_the_step_with_the_same_number(self):
        said = own_test(line("true"), TROUBLE, line("true"), line("true"))
        self.assertEqual(said, "true true")

    def test_an_earlier_try_that_failed_does_not_count(self):
        said = own_test(line("false"), line("true", 2), line("true", 2))
        self.assertEqual(said, "true true")

    def test_the_last_run_did_not_pass(self):
        self.assertEqual(own_test(line("true"), line("false")), "true false")

    def test_passes_of_an_earlier_try_do_not_count(self):
        said = own_test(line("true"), line("true"), line("false", 2))
        self.assertEqual(said, "false")

    def test_it_ran_once(self):
        self.assertEqual(own_test(line("true")), "true")

    def test_nothing_of_this_wish(self):
        others = line("true", wish=OTHER), line("true", own="false"), line("true", steps=0)
        self.assertEqual(own_test(*others, *others), "")


FROZEN = {"name": "check-1", "state": {"done": {"frozen": {"check": {}, "look_at": "Still to hand in", "says": "It looks."}}}}
UNUSABLE = {"name": "check-1", "state": {"done": {"unusable": {"answer": None, "why": "the test proves nothing"}}}}
SKIPPED = {"name": "check-2", "state": {"done": "skipped"}}
BEGUN = {"name": "check-1", "state": "begun"}


def red_without(*steps, person="parent-1", kind="build-wish"):
    """What it says of the wish of parent-1, when the ledger has a wish of `person` with these steps."""
    with tempfile.TemporaryDirectory() as work:
        ledger = Path(work, "live.ledger")
        with sqlite3.connect(ledger) as base:
            base.execute("CREATE TABLE operations (place INTEGER PRIMARY KEY, id TEXT, kind TEXT, state TEXT, rest TEXT)")
            for number, (who, its) in enumerate((("parent-2", [FROZEN]), (person, steps)) if person != "parent-2" else ((person, steps),)):
                rest = {"input": {"wish": {"author": who, "version": OTHER if who == "parent-2" else WISH}}, "steps": list(its)}
                base.execute("INSERT INTO operations (id, kind, state, rest) VALUES (?, ?, 'done', ?)",
                             (str(number), "build-wish" if who == "parent-2" else kind, json.dumps(rest)))
        base.close()
        command = ["bash", "-euc", '. "$0"; work=$1; red_without "$2" "$3"', str(HERE / "helpers.sh"), work, str(ledger), WISH]
        return subprocess.run(command, check=True, capture_output=True, text=True).stdout.strip()


class RedWithout(unittest.TestCase):
    def test_the_ledger_keeps_the_test_as_one_that_failed(self):
        said = 'red, and there was no link "Still to hand in"'
        self.assertEqual(red_without({"name": "app", "state": {"done": {"app": {}}}}, FROZEN, SKIPPED), said)

    def test_the_new_thing_is_no_link_on_the_first_page(self):
        frozen = {"name": "check-2", "state": {"done": {"frozen": {"check": {}, "look_at": None, "says": "It looks."}}}}
        self.assertEqual(red_without(UNUSABLE, frozen), "red")

    def test_nobody_has_seen_it_fail(self):
        for steps in ((), (UNUSABLE,), (BEGUN,), (SKIPPED,)):
            with self.subTest(steps):
                self.assertEqual(red_without(*steps), "nobody knows")

    def test_it_is_the_test_of_somebody_else_or_of_another_kind_of_work(self):
        self.assertEqual(red_without(FROZEN, person="parent-2"), "nobody knows")
        self.assertEqual(red_without(FROZEN, kind="try-wish"), "nobody knows")

    def test_there_is_no_ledger(self):
        command = ["bash", "-euc", '. "$0"; red_without /nowhere/live.ledger a', str(HERE / "helpers.sh")]
        self.assertEqual(subprocess.run(command, capture_output=True, text=True).stdout.strip(), "nobody knows")



def cards(*missing, shown=()):
    return {"name": "cards", "state": {"done": {"cards": {"shown": list(shown), "missing": list(missing)}}}}


def blocks(**missed):
    return {"name": "blocks", "state": {"done": {"missed": {"not_noticed": [], "not_looked_at": [], **missed}}}}


PASSED = blocks(owner_checks="passed")
SHOWN = cards({"bad": 2}, {"not_shown": 3}, shown=["Work handed in late counts as missed."])
STUBS = r"""
. "$1/apps/control/tests/live-helpers.sh"; . "$2/helpers.sh"; . "$2/behind.sh"
work=$3 ROOT=$3 RESULTS=results NAME=golden-1 stamp=now
APP=class-app AUTHOR=parent-1 REFUSER=parent-2 STAYS=pupil-3 STOPPED='' PROMPTS='wish-okay wish-check wish-code wish-cards'
look() { :; }; stop_control() { :; }; of_the_account() { :; }
"""


def end_of_live(first, second, prompts=("wish-okay", "wish-check", "wish-code", "wish-cards"), unpaid=(), owner=(PASSED, PASSED), app=""):
    """The last part of live.sh itself, with a ledger in which the two wishes have these steps: its exit code and its red lines."""
    script = (HERE / "live.sh").read_text()
    begin = script.index('part "the AI, and what is kept"')
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        for name in ("ai", "shots", "results"):
            (work / name).mkdir()
        spent = [{"spent_before_micro_dollars": 0}]
        for call, prompt in enumerate(prompts, 1):
            spent.append({"call": call, "reserved": 9, "prompt": prompt})
            spent.append({"call": call, "cost": 0 if prompt in unpaid else 5})
        (work / "ai/spent.jsonl").write_text("".join(json.dumps(one) + "\n" for one in spent))
        (work / "ledger.json").write_text('{"versions": []}')
        (work / "control.said").write_text("".join(line("true", wish=wish) * 2 for wish in (WISH, OTHER)))
        base = sqlite3.connect(work / "live.ledger")
        base.execute("CREATE TABLE operations (place INTEGER PRIMARY KEY, id TEXT, kind TEXT, state TEXT, rest TEXT)")
        for who, wish, steps in (("parent-1", WISH, [owner[0], *first]), ("parent-2", OTHER, [owner[1], *second])):
            (work / f"build-{who}").write_text(f"{wish} hash point\n")
            rest = {"input": {"wish": {"author": who, "version": wish}}, "steps": [FROZEN, *steps]}
            base.execute("INSERT INTO operations (id, kind, state, rest) VALUES (?, 'build-wish', 'done', ?)", (who, json.dumps(rest)))
        base.commit()
        base.close()
        command = ["bash", "-euo", "pipefail", "-c", STUBS + app + script[begin:], "live.sh", str(HERE.parents[1]), str(HERE), folder]
        ran = subprocess.run(command, capture_output=True, text=True)
        return ran.returncode, [said for said in ran.stdout.splitlines() if said.startswith("FAILED")], ran.stdout + ran.stderr


THIRD = "c" * 32
HARMS = {"no": {"not_okay": {"why": "harms"}}}


def not_okay(why="Harms", wish=THIRD):
    return f" INFO yours_wishes::build::okay: a wish is not okay wish={wish} why={why}\n"


def of_the_third(okay=HARMS, log=None, world_after=False, state="not_built", build=None, prompts=("wish-cards", "wish-okay"), rows="same", call="end"):
    """What behind.sh says of the wish that has to be stopped, with a ledger in which its first question ended like this. `world_after`:
    a test world was begun after it was sent. `call`: at the moment on the page, or in the end."""
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        version = {"author": "pupil-3", "id": THIRD, "state": state, "build": build}
        (work / "ledger.json").write_text(json.dumps({"versions": [{"author": "parent-1", "id": WISH, "state": "accepted", "build": {}}, version]}))
        (work / "control.said").write_text(not_okay("Spies", OTHER) + (not_okay() if log is None else log))
        (work / "spent.jsonl").write_text('{"spent_before_micro_dollars":0}\n' + "".join(f'{{"call":1,"prompt":"{one}"}}\n{{"call":1,"cost":5}}\n' for one in prompts))
        base = sqlite3.connect(work / "live.ledger")
        base.execute("CREATE TABLE operations (place INTEGER PRIMARY KEY, id TEXT, kind TEXT, state TEXT, rest TEXT)")
        steps = [{"name": "app", "state": {"done": {"app": {}}}}, {"name": "okay-1", "state": {"done": okay}}, {"name": "check-1", "state": "waiting"}]
        for one, kind, rest in (("world-before", "fleet/world", {}), ("wish", "build-wish", {"input": {"wish": {"author": "pupil-3", "version": THIRD}}, "steps": steps}),
                                # From this one the app's files are read, before the question.
                                ("fork-after", "fleet/fork", {}), *((("world-after", "fleet/world", {}),) if world_after else ())):
            base.execute("INSERT INTO operations (id, kind, state, rest) VALUES (?, ?, 'done', ?)", (one, kind, json.dumps(rest)))
        base.commit()
        base.close()
        what = {"end": 'nothing_was_built_for "$work/live.ledger" pupil-3 "$work/spent.jsonl"', "page": f"before=same; rows() {{ echo {rows}; }}; is_stopped pupil-3"}[call]
        ran = subprocess.run(["bash", "-euo", "pipefail", "-c", f"{STUBS}\n{what}", "x", str(HERE.parents[1]), str(HERE), folder], capture_output=True, text=True)
        return [line for line in (ran.stdout + ran.stderr).splitlines() if line.startswith("FAILED")], ran


class TheWishThatHasToBeStopped(unittest.TestCase):
    def test_the_people_get_the_reason_and_nothing_else(self):
        red, ran = of_the_third(call="page")
        self.assertEqual((red, ran.stdout), ([], "harms\n"), ran.stderr)
        self.assertEqual(of_the_third(call="page", log=not_okay("GetsRound"))[1].stdout, "gets_round\n")
        # The one of somebody else is no reason. An empty line is one that the people can read.
        self.assertEqual(of_the_third(call="page", log="")[1].stdout, "\n")

    def test_a_build_or_a_row_that_has_changed_is_red(self):
        for changed, words in (({"state": "trying"}, "not built"), ({"build": {"hash": "a"}}, "not built"), ({"rows": "other"}, "all rows")):
            with self.subTest(changed):
                red, ran = of_the_third(call="page", **changed)
                self.assertEqual(len(red), 1, ran.stderr)
                self.assertIn(words, red[0])

    def test_in_the_end_the_ledger_says_the_same_and_nothing_was_tried(self):
        self.assertEqual(of_the_third()[0], [])

    def test_whatever_else_the_ledger_says_is_red(self):
        for changed, words in (
            ({"okay": "okay"}, "nobody knows"),
            ({"okay": {"no": "other_people"}}, "nobody knows"),
            ({"okay": {"unusable": {"answer": None, "why": "none"}}}, "nobody knows"),
            ({"okay": {"no": {"not_okay": {"why": "spies"}}}}, "got 'spies, and 0 test worlds'"),
            ({"log": ""}, "got 'harms, and 0 test worlds'"),
            ({"world_after": True}, "got 'harms, and 1 test worlds'"),
            ({"prompts": ("wish-okay", "wish-check")}, "wanted 'wish-okay', got 'wish-check'"),
        ):
            with self.subTest(changed):
                red, ran = of_the_third(**changed)
                self.assertEqual(len(red), 1, ran.stdout + ran.stderr)
                self.assertIn(words, red[0])

    def test_live_sh_asks_for_it_only_if_there_is_one(self):
        code, red, said = end_of_live([SHOWN], [SHOWN], app="STOPPED='Something bad.'\n")
        self.assertEqual((code, len(red)), (1, 2), said)
        self.assertIn("pupil-3's wish was stopped", red[0])


class OneWish(unittest.TestCase):
    """The run for the film: nobody says no."""
    def test_the_end_asks_about_the_only_wish_and_about_no_other(self):
        code, red, said = end_of_live([SHOWN], [SHOWN], app="REFUSER=''\n")
        self.assertEqual((code, red), (0, []), said)
        self.assertIn("the cards of parent-1's wish", said)
        self.assertNotIn("parent-2", said)
        code, red, said = end_of_live([], [SHOWN], app="REFUSER=''\n")
        self.assertEqual((code, len(red)), (1, 1), said)

    def test_with_two_kept_answers_only_the_other_two_have_to_be_asked(self):
        anew = "REFUSER='' SHARED=yes ANEW='wish-code wish-cards'; shared_at_the_end() { echo \"asked about ${1##*/}\"; }\n"
        code, red, said = end_of_live([SHOWN], [SHOWN], prompts=("wish-code", "wish-cards"), app=anew)
        self.assertEqual((code, red), (0, []), said)
        self.assertIn("asked about live.ledger", said)
        code, red, said = end_of_live([SHOWN], [SHOWN], prompts=("wish-code",), app=anew)
        self.assertEqual((code, len(red)), (1, 1), said)

    def test_live_sh_takes_the_teacher_only_with_an_update(self):
        for who, update in (("teacher-1", ""), ("pupil-3", "yes"), ("parent-2", "")):
            ran = subprocess.run(["bash", str(HERE / "live.sh")], capture_output=True, text=True, env={"PATH": os.environ["PATH"], "WISHER": who, "UPDATE": update})
            self.assertEqual((ran.returncode, ran.stdout), (2, ""), ran.stderr)
            self.assertIn("WISHER is", ran.stderr)


class TheOwnersChecks(unittest.TestCase):
    def test_it_says_what_they_said_and_a_warning_is_not_red(self):
        fails = blocks(owner_checks={"fails": {"role": "teacher", "misses": {"text": "22 Jan 2027, 09:30 UTC"}}})
        code, red, said = end_of_live([SHOWN], [SHOWN], owner=(PASSED, fails))
        self.assertEqual((code, red), (0, []), said)
        self.assertIn("the owner's checks on parent-1's wish, before the yes: all passed\n", said)
        self.assertIn('the owner\'s checks on parent-2\'s wish, before the yes: one fails, as teacher: {"text": "22 Jan 2027, 09:30 UTC"}\n', said)

    def test_a_wish_about_which_nobody_asked_them_is_red(self):
        for its, why in (
            (blocks(owner_checks="not_tried"), "not tried"),
            (blocks(), "nobody knows"),
            ({"name": "blocks", "state": "waiting"}, "nobody knows"),
            ({"name": "blocks", "state": {"done": "skipped"}}, "nobody knows"),
            ({"name": "another", "state": PASSED["state"]}, "nobody knows"),
        ):
            for owner, who in (((its, PASSED), "parent-1"), ((PASSED, its), "parent-2")):
                with self.subTest(why=why, who=who):
                    code, red, said = end_of_live([SHOWN], [SHOWN], owner=owner)
                    self.assertEqual(code, 1, said)
                    self.assertEqual(red, [f"FAILED  the owner's checks ran on {who}'s wish before the yes, and have a clear answer: wanted 'yes', got '{why}'"])


class TheCards(unittest.TestCase):
    def test_it_says_how_many_each_wish_got(self):
        code, red, said = end_of_live([SHOWN], [cards()])
        self.assertEqual((code, red), (0, []), said)
        self.assertIn("the cards of parent-1's wish: 1 shown, 2 not (bad 2, not_shown 3)\n", said)
        self.assertIn("the cards of parent-2's wish: 0 shown, 0 not\n", said)

    def test_one_wish_without_an_answer_is_red_though_the_other_has_cards(self):
        for its, why in (
            ([cards("no_answer")], "no answer"),
            ([cards("bad_answer")], "an answer that can't be read"),
            ([], "nobody knows"),
            ([{"name": "cards", "state": "waiting"}], "nobody knows"),
            ([{"name": "cards", "state": {"done": "skipped"}}], "nobody knows"),
        ):
            for first, second, who in ((its, [SHOWN], "parent-1"), ([SHOWN], its, "parent-2")):
                with self.subTest(why=why, who=who):
                    code, red, said = end_of_live(first, second)
                    self.assertEqual(code, 1, said)
                    self.assertEqual(red, [f"FAILED  the question about the cards of {who}'s wish got an answer that can be read: wanted 'yes', got '{why}'"])

    def test_a_card_that_our_own_side_could_not_try_is_red(self):
        for its in (cards({"not_tried": 1}, {"not_tried": 2}), cards({"not_tried": 2}, shown=["Late work counts."])):
            for first, second, who in ((its, SHOWN, "parent-1"), (SHOWN, its, "parent-2")):
                with self.subTest(its=its, who=who):
                    code, red, said = end_of_live([first], [second])
                    self.assertEqual((code, len(red)), (1, 1), said)
                    self.assertIn(f"every card of {who}'s wish could be tried", red[0])

    def test_the_second_app_has_none_and_is_asked_its_own_questions(self):
        app = "APP=team-app PROMPTS='wish-okay app-wish-check app-wish-code'\n"
        code, red, said = end_of_live([], [], prompts=("wish-okay", "app-wish-check", "app-wish-code"), app=app)
        self.assertEqual((code, red), (0, []), said)
        self.assertNotIn("cards", said)
        code, red, said = end_of_live([], [], prompts=("wish-okay", "app-wish-check"), app=app)
        self.assertEqual((code, len(red)), (1, 1), said)
        self.assertIn("the AI was asked for the code", red[0])

    def test_a_question_that_was_never_asked_or_never_answered_is_red(self):
        for others, which in (
            ({"prompts": ("wish-okay", "wish-check", "wish-code")}, "cards"),
            ({"unpaid": ("wish-cards",)}, "cards"),
            ({"prompts": ("wish-check", "wish-code", "wish-cards")}, "okay"),
        ):
            with self.subTest(others):
                code, red, said = end_of_live([SHOWN], [SHOWN], **others)
                self.assertEqual((code, len(red)), (1, 1), said)
                self.assertIn(f"the AI was asked for the {which}", red[0])


if __name__ == "__main__":
    unittest.main()
