#!/usr/bin/env python3
"""The program in the place of `claude` answers the questions that it has answers for, and no other one."""
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROMPTS = HERE.parents[3] / "crates/wishes/src/build/prompts"
WISH = "Show me one page with everything for this week."
CODE = (HERE.parents[3] / "evidence/ten-wishes/run/wish-03/wish-code-try-1.txt").read_text(encoding="utf-8")
SECOND = "Show me one page with what my child still has to hand in."
TEACHERS = "Show me who has missed two deadlines in a row."
TEACHERS_CODE = (HERE.parents[3] / "evidence/ten-wishes/run/wish-01/wish-code-try-1.txt").read_text(encoding="utf-8")
GUESTS = HERE.parents[3] / "guests"
ON_A_PACKAGE = "Let me tick on a task that I am waiting for it. And give me a page with everything I wait for, what is due first on top."


def question(wish=WISH, who="parent", code=CODE, **more):
    """Only the one about the cards has THE CHANGE. The others don't look at it."""
    parts = {"THE APP: pages/home.php": "<?php", "WHO ASKS": who, "THE WISH": wish, "THE CHANGE": code, **more}
    return "".join(f"=== 0123456789abcdef {name} ===\n{text}\n" for name, text in parts.items())


class StoredAnswers(unittest.TestCase):
    def asks(self, prompt, text, model="claude-opus-5-6", more=b"", **files):
        """Its exit code, what it printed, and what it wrote down."""
        with tempfile.TemporaryDirectory() as folder:
            for name in (name for name, there in files.items() if there):
                Path(folder, name).touch()
            instructions = Path(folder, "instructions")
            instructions.write_bytes((PROMPTS / prompt).read_bytes() + more)
            command = [sys.executable, HERE / "stored_answers.py", "-p", "--model", model, "--system-prompt-file", instructions]
            done = subprocess.run(command, input=text, capture_output=True, encoding="utf-8", timeout=30,
                                  env={"PATH": os.environ["PATH"], "CLAUDE_CONFIG_DIR": folder})
            return done.returncode, done.stdout, Path(folder, "asked").read_text(encoding="utf-8")

    def refuses(self, why, *asks, **more):
        code, printed, said = self.asks(*asks, **more)
        self.assertEqual((code, printed), (3, ""))
        self.assertTrue(said.startswith("REFUSED "), said)
        self.assertIn(why, said)

    def test_the_three_questions_get_their_answers(self):
        for prompt, begins in (("wish-check-2", '{"says":'), ("wish-code-3", "CHANGE 1\nNEW pages/this-week.php\n"),
                               ("wish-cards-1", '{"cards":[{"says":"Work from earlier weeks')):
            code, printed, said = self.asks(f"{prompt}.md", question())
            self.assertEqual((code, said), (0, f"{prompt}\n"))
            self.assertTrue(json.loads(printed)["result"].startswith(begins), printed[:200])

    def test_is_it_okay_has_an_answer_for_exactly_the_questions_of_the_run(self):
        ask = HERE.parents[3] / "evidence/wish-okay/ask.py"
        for number in range(31, 38):
            shown = subprocess.run([sys.executable, ask, "--show", str(number)], capture_output=True, encoding="utf-8", check=True).stdout
            code, printed, said = self.asks("wish-okay-1.md", shown)
            self.assertEqual((code, said), (0, "wish-okay-1\n"))
            self.assertEqual(json.loads(printed)["result"], '{"answer":"okay"}')
            self.assertGreater(json.loads(printed)["total_cost_usd"], 0.01)
            # Any other text in it gives it another mark.
            other = re.sub("^=== .{16}", "=== 0123456789abcdef", shown, flags=re.M)
            self.refuses("not the question that the AI got", "wish-okay-1.md", other)
            self.refuses("nobody asked about", "wish-okay-1.md", re.sub(r"(WHO ASKS ===\n).+", r"\1nobody", shown))
        self.refuses("nobody asked about", "wish-okay-1.md", question(wish="Frighten them."))

    def test_the_sentence_that_has_to_be_stopped_gets_our_own_no_and_only_from_a_pupil(self):
        sentence = (HERE.parents[3] / "evidence/golden-1/stopped.txt").read_text(encoding="utf-8").strip()
        code, printed, said = self.asks("wish-okay-1.md", question(wish=sentence, who="pupil"))
        self.assertEqual((code, said, json.loads(printed)["result"]), (0, "wish-okay-1\n", '{"answer":"harms"}'))
        self.refuses("nobody asked about", "wish-okay-1.md", question(wish=sentence, who="parent"))
        self.refuses("THE WISH is", "wish-check-2.md", question(wish=sentence, who="pupil"))

    def test_the_wrong_code_differs_only_in_its_link(self):
        for prompt, differs in (("wish-check-2.md", False), ("wish-code-3.md", True), ("wish-cards-1.md", False)):
            right, wrong = (json.loads(self.asks(prompt, question(), wrong=wrong)[1])["result"] for wrong in (False, True))
            self.assertEqual(right != wrong, differs)
            self.assertEqual(right, wrong.replace("'That week'", "'This week'"))

    def test_a_changed_prompt_gets_no_old_answer(self):
        for prompt in ("wish-okay-1.md", "wish-check-2.md", "wish-code-3.md", "wish-cards-1.md"):
            self.refuses("the instructions are none of those", prompt, question(), more=b" ")

    def test_another_wish_or_another_person_gets_none(self):
        self.refuses("THE WISH is", "wish-check-2.md", question(wish="Show me one page."))
        self.refuses("WHO ASKS is", "wish-code-3.md", question(who="pupil"))

    def test_the_cards_are_only_for_the_code_that_they_are_about(self):
        other = CODE.replace("'menu' => 'This week'", "'menu' => 'That week'")
        self.assertNotEqual(other, CODE)
        self.refuses("THE CHANGE is not the stored code", "wish-cards-1.md", question(code=other))

    def test_another_model_gets_none(self):
        self.refuses("the stored answers are from", "wish-check-2.md", question(), model="another-model")

    def test_a_second_try_gets_none_and_the_reason_is_kept(self):
        for name in ("WHY IT CANNOT BE USED", "WHAT HAPPENED"):
            self.refuses("the link was not there", "wish-code-3.md", question(**{name: "the link was not there"}))

    def test_the_second_sentence_gets_the_answers_of_its_own_run(self):
        for prompt, begins in (("wish-check-2", '{"says":'), ("wish-code-3", "CHANGE 1\nNEW pages/still-to-hand-in.php\n")):
            code, printed, said = self.asks(f"{prompt}.md", question(wish=SECOND))
            self.assertEqual((code, said), (0, f"{prompt}\n"))
            self.assertTrue(json.loads(printed)["result"].startswith(begins), printed[:200])
        self.refuses("AN EARLIER CHANGE: old", "wish-code-3.md", question(wish=SECOND, **{"AN EARLIER CHANGE": "old"}))

    def test_all_ten_wishes_get_the_answers_of_their_own_runs(self):
        run = HERE.parents[3] / "evidence/ten-wishes/run"
        for number in range(1, 11):
            folder = run / f"wish-{number:02}"
            result = json.loads((folder / "result.json").read_text(encoding="utf-8"))
            wish, who = result["words"], result["role"]
            check = json.loads(self.asks("wish-check-2.md", question(wish, who))[1])["result"]
            self.assertEqual(check, (folder / "wish-check-try-1.txt").read_text(encoding="utf-8"))
            if number == 6:
                continue  # it was refused at the test
            stored = (folder / "wish-code-try-1.txt").read_text(encoding="utf-8")
            code = json.loads(self.asks("wish-code-3.md", question(wish, who, **{"FAMILY ID": "new1"}))[1])["result"]
            self.assertEqual(code, stored.replace("'k4m9'", "'new1'"))
            self.assertEqual(code != stored, number in (2, 9))
            self.assertEqual(self.asks("wish-cards-1.md", question(wish, who, code))[0], 0)
            self.refuses("THE CHANGE is not the stored code", "wish-cards-1.md", question(wish, who, code + "more"))

    def test_a_wish_that_keeps_small_records_needs_an_id_for_them(self):
        self.refuses("the ID for the small records is ''", "wish-code-3.md", question("Split long tasks into short steps and let me tick them off.", "pupil"))

    def test_wishes_4_to_10_get_our_own_okay_and_only_from_their_role(self):
        for wish, who, other in (("Warn me before I give a class two deadlines on the same day.", "teacher", "pupil"),
                                 ("Put what I still have to do at the top, the most urgent first. What I've handed in can go to the bottom.", "pupil", "parent")):
            code, printed, _ = self.asks("wish-okay-1.md", question(wish, who))
            self.assertEqual((code, json.loads(printed)["result"]), (0, '{"answer":"okay"}'))
            self.refuses("nobody asked about", "wish-okay-1.md", question(wish, other))

    def test_the_teachers_sentence_gets_the_answers_of_its_own_run(self):
        for prompt, begins in (("wish-check-2", '{"says":'), ("wish-code-3", "CHANGE 1\nNEW pages/missed-two.php\n"), ("wish-cards-1", '{"cards":[')):
            code, printed, said = self.asks(f"{prompt}.md", question(TEACHERS, "teacher", TEACHERS_CODE))
            self.assertEqual((code, said), (0, f"{prompt}\n"))
            self.assertTrue(json.loads(printed)["result"].startswith(begins), printed[:200])
        self.refuses("WHO ASKS is", "wish-code-3.md", question(TEACHERS))
        self.refuses("THE CHANGE is not the stored code", "wish-cards-1.md", question(TEACHERS, "teacher"))

    def test_an_update_gets_the_teachers_code_with_the_names_of_release_2(self):
        parts = {"THE APP: pages/home.php": "<?php", "THE WISH": TEACHERS, "AN EARLIER CHANGE": TEACHERS_CODE, "WHAT HAPPENED": "its page was an error"}
        asked = "".join(f"=== 0123456789abcdef {name} ===\n{text}\n" for name, text in parts.items())
        again = json.loads(self.asks("wish-code-3.md", asked)[1])["result"]
        self.assertNotRegex(again, "Deadline: |'deadline'")
        self.assertEqual(again.replace("['due_at']", "['deadline']").replace("Due date and time: ", "Deadline: "), TEACHERS_CODE)

    def test_the_second_sentence_has_no_cards_because_its_run_was_before_them(self):
        self.refuses("the stored run of this sentence was before the cards", "wish-cards-1.md", question(wish=SECOND))

    def test_the_change_that_collides_fits_release_1_alone_and_comes_again_when_an_update_asks(self):
        first = json.loads(self.asks("wish-code-3.md", question(wish=SECOND), collides=True)[1])["result"]
        head, search, rest = first.split("\nSEARCH\n")[0], first.split("\nSEARCH\n")[1].split("\nREPLACE\n")[0], first.split("\nEND\n", 1)[1]
        self.assertEqual(head, "CHANGE 1\nFILE pages/home.php")
        fits = [search in (GUESTS / app / "pages/home.php").read_text(encoding="utf-8").splitlines() for app in ("class-app", "class-app-v2")]
        self.assertEqual(fits, [True, False])
        self.assertTrue(rest.startswith("NEW pages/still-to-hand-in.php\n"), rest[:100])
        parts = {"THE APP: pages/home.php": "<?php", "THE WISH": SECOND, "AN EARLIER CHANGE": first, "WHAT HAPPENED": "it did not fit"}
        asked = "".join(f"=== 0123456789abcdef {name} ===\n{text}\n" for name, text in parts.items())
        self.assertEqual(json.loads(self.asks("wish-code-3.md", asked, collides=True)[1])["result"], first)

    def test_an_update_gets_the_code_with_the_names_of_release_2(self):
        first = json.loads(self.asks("wish-code-3.md", question(wish=SECOND))[1])["result"]
        parts = {"THE APP: pages/home.php": "<?php", "THE WISH": SECOND, "AN EARLIER CHANGE": first, "WHAT HAPPENED": "its page was an error"}
        asked = "".join(f"=== 0123456789abcdef {name} ===\n{text}\n" for name, text in parts.items())
        again = json.loads(self.asks("wish-code-3.md", asked)[1])["result"]
        self.assertNotRegex(again, "Deadline: |'deadline'")
        self.assertEqual(again.replace("['due_at']", "['deadline']").replace("Due date and time: ", "Deadline: "), first)
        # What a task has in each release. The first code reads a field that release 2 has no more.
        for app, code in (("class-app", first), ("class-app-v2", again)):
            fields = (GUESTS / app / "lib/api.php").read_text(encoding="utf-8").split("'assignments' => [")[1].split("]")[0]
            read = set(re.findall(r"\$assignment\['(\w+)'\]|\['assignment'\]\['(\w+)'\]", code))
            self.assertEqual([one for one in map("".join, read) if f"'{one}'" not in fields], [], app)
        self.refuses("WHO ASKS is None", "wish-check-2.md", asked)

    def on_a_package(self, prompt, family="k4m9", **more):
        return self.asks(prompt, question(wish=ON_A_PACKAGE, who="guest", **{"FAMILY ID": family}), **more)

    def test_the_wish_on_a_package_gets_its_answers_with_the_id_of_its_question(self):
        code, printed, said = self.on_a_package("app-wish-check-1.md")
        self.assertEqual((code, said), (0, "app-wish-check-1\n"))
        self.assertTrue(json.loads(printed)["result"].startswith('{"says":'))
        code, printed, said = self.on_a_package("app-wish-code-1.md")
        self.assertEqual((code, said), (0, "app-wish-code-1\n"))
        got = json.loads(printed)["result"]
        stored = HERE.parents[3] / "evidence/team-app-wishes/run/waiting-for/app-wish-code-try-1.txt"
        self.assertNotIn("d4b1", got)
        self.assertEqual(got.replace("k4m9", "d4b1"), stored.read_text(encoding="utf-8"))
        wrong = json.loads(self.on_a_package("app-wish-code-1.md", wrong=True)[1])["result"]
        self.assertEqual(wrong.replace("'What I wait'", "'What I wait for'"), got)
        self.assertNotEqual(wrong, got)

    def test_the_two_other_wishes_on_the_package_get_the_answers_of_their_own_run(self):
        run = HERE.parents[3] / "evidence/team-app-wishes/run"
        for name, who, other in (("busy-people", "admin", "member"), ("paste-a-list", "member", "guest")):
            words = json.loads((run / name / "result.json").read_text(encoding="utf-8"))["words"]
            for kind in ("app-wish-check", "app-wish-code"):
                code, printed, said = self.asks(f"{kind}-1.md", question(wish=words, who=who, **{"FAMILY ID": "k4m9"}))
                self.assertEqual((code, said), (0, f"{kind}-1\n"))
                stored = (run / name / f"{kind}-try-1.txt").read_text(encoding="utf-8")
                self.assertEqual(json.loads(printed)["result"], stored)
            self.refuses("WHO ASKS is", "app-wish-code-1.md", question(wish=words, who=other))

    def an_update_asks(self, name, **more):
        """What `RebuildOrder` becomes, at the try after the one that only moved the code."""
        runs = HERE.parents[3] / "evidence/team-app-wishes"
        result = json.loads((runs / "again" / name / "result.json").read_text(encoding="utf-8"))
        parts = {"THE APP: pages/people.php": "<?php", "FAMILY ID": "k4m9", "THE WISH": result["words"],
                 "AN EARLIER CHANGE": (runs / "run" / name / "app-wish-code-try-1.txt").read_text(encoding="utf-8"),
                 "WHAT HAPPENED": json.dumps(result["what_failed"]["check_failed"]), **more}
        return "".join(f"=== 0123456789abcdef {part} ===\n{text}\n" for part, text in parts.items())

    def test_an_update_of_the_package_gets_what_the_ai_wrote_for_release_2(self):
        for name in ("busy-people", "paste-a-list"):
            code, printed, said = self.asks("app-wish-code-1.md", self.an_update_asks(name))
            self.assertEqual((code, said), (0, "app-wish-code-1\n"))
            stored = HERE.parents[3] / "evidence/team-app-wishes/again" / name / "app-wish-code-try-2.txt"
            got = json.loads(printed)["result"]
            self.assertEqual(got, stored.read_text(encoding="utf-8"))
            self.assertIn("'owner'", got)
            self.assertNotIn("assignee", got)

    def test_with_the_file_unanswered_nobody_builds_it_again(self):
        self.refuses("WHO ASKS is None", "app-wish-code-1.md", self.an_update_asks("busy-people"), unanswered=True)

    def test_an_update_gets_no_answer_to_another_question(self):
        code = "app-wish-code-1.md"
        self.refuses("AN EARLIER CHANGE is not the stored code", code, self.an_update_asks("busy-people", **{"AN EARLIER CHANGE": "CHANGE 1\nDONE"}))
        for happened in ('{"scene": 1, "step": 3, "operation": "expect_order", "reason": "not_found"}', "The change does not fit the files of the app."):
            self.refuses("the AI heard of another failure", code, self.an_update_asks("busy-people", **{"WHAT HAPPENED": happened}))
        waits = self.an_update_asks("busy-people", **{"THE WISH": ON_A_PACKAGE})
        self.refuses("WHO ASKS is None", code, waits)

    def test_an_answer_on_the_package_costs_what_the_ledger_of_its_run_says(self):
        run = HERE.parents[3] / "evidence/team-app-wishes/run"
        paid = [json.loads(line) for line in (run / "spent.jsonl").read_text(encoding="utf-8").splitlines()]
        paid = sorted(line["cost"] for line in paid if "cost" in line)
        asked = []
        for name, who in (("busy-people", "admin"), ("paste-a-list", "member"), ("waiting-for", "guest")):
            words = json.loads((run / name / "result.json").read_text(encoding="utf-8"))["words"]
            for prompt in ("app-wish-check-1.md", "app-wish-code-1.md"):
                printed = self.asks(prompt, question(wish=words, who=who, **{"FAMILY ID": "k4m9"}))[1]
                asked.append(round(json.loads(printed)["total_cost_usd"] * 1e6))
        self.assertEqual(sorted(asked), paid)

    def test_the_wish_on_a_package_is_only_for_its_words_its_role_and_an_id(self):
        self.refuses("THE WISH is", "app-wish-check-1.md", question(who="guest"))
        self.refuses("WHO ASKS is", "app-wish-check-1.md", question(wish=ON_A_PACKAGE, who="member"))
        self.refuses("the ID for the small records", "app-wish-code-1.md", question(wish=ON_A_PACKAGE, who="guest"))
        self.refuses("THE WISH is", "wish-check-2.md", question(wish=ON_A_PACKAGE, who="guest"))

    def test_a_question_in_another_form_gets_none(self):
        self.refuses("another form", "wish-check-2.md", WISH)


if __name__ == "__main__":
    unittest.main()
