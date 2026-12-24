#!/usr/bin/env python3
"""The program in the place of `claude` answers the two questions that it has answers for, and no other one."""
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
SECOND = "Show me one page with what my child still has to hand in."
GUESTS = HERE.parents[3] / "guests"


def question(wish=WISH, who="parent", **more):
    parts = {"THE APP: pages/home.php": "<?php", "WHO ASKS": who, "THE WISH": wish, **more}
    return "".join(f"=== 0123456789abcdef {name} ===\n{text}\n" for name, text in parts.items())


class StoredAnswers(unittest.TestCase):
    def asks(self, prompt, text, model="claude-opus-5-6", more=b"", wrong=False, collides=False):
        """Its exit code, what it printed, and what it wrote down."""
        with tempfile.TemporaryDirectory() as folder:
            for name in ("wrong",) * wrong + ("collides",) * collides:
                Path(folder, name).touch()
            instructions = Path(folder, "instructions")
            instructions.write_bytes((PROMPTS / prompt).read_bytes() + more)
            command = [sys.executable, HERE / "stored_answers.py", "-p", "--model", model, "--system-prompt-file", instructions]
            done = subprocess.run(command, input=text, capture_output=True, text=True, timeout=30,
                                  env={"PATH": os.environ["PATH"], "CLAUDE_CONFIG_DIR": folder})
            return done.returncode, done.stdout, Path(folder, "asked").read_text(encoding="utf-8")

    def refuses(self, why, *asks, **more):
        code, printed, said = self.asks(*asks, **more)
        self.assertEqual((code, printed), (3, ""))
        self.assertTrue(said.startswith("REFUSED "), said)
        self.assertIn(why, said)

    def test_the_two_questions_get_their_answers(self):
        for prompt, begins in (("wish-check-2", '{"says":'), ("wish-code-3", "CHANGE 1\nNEW pages/this-week.php\n")):
            code, printed, said = self.asks(f"{prompt}.md", question())
            self.assertEqual((code, said), (0, f"{prompt}\n"))
            self.assertTrue(json.loads(printed)["result"].startswith(begins), printed[:200])

    def test_the_wrong_code_differs_only_in_its_link(self):
        for prompt, differs in (("wish-check-2.md", False), ("wish-code-3.md", True)):
            right, wrong = (json.loads(self.asks(prompt, question(), wrong=wrong)[1])["result"] for wrong in (False, True))
            self.assertEqual(right != wrong, differs)
            self.assertEqual(right, wrong.replace("'That week'", "'This week'"))

    def test_a_changed_prompt_gets_no_old_answer(self):
        for prompt in ("wish-check-2.md", "wish-code-3.md"):
            self.refuses("the instructions are none of those", prompt, question(), more=b" ")

    def test_another_wish_or_another_person_gets_none(self):
        self.refuses("THE WISH is", "wish-check-2.md", question(wish="Show me one page."))
        self.refuses("WHO ASKS is", "wish-code-3.md", question(who="pupil"))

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

    def test_a_question_in_another_form_gets_none(self):
        self.refuses("another form", "wish-check-2.md", WISH)


if __name__ == "__main__":
    unittest.main()
