#!/usr/bin/env python3
"""The program in the place of `claude` answers the three questions that it has answers for, and no other one."""
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROMPTS = HERE.parents[3] / "crates/wishes/src/build/prompts"
WISH = "Show me one page with everything for this week."
CODE = (HERE.parents[3] / "evidence/ten-wishes/run/wish-03/wish-code-try-1.txt").read_text(encoding="utf-8")


def question(wish=WISH, who="parent", code=CODE, **more):
    """Only the one about the cards has THE CHANGE. The others don't look at it."""
    parts = {"THE APP: pages/home.php": "<?php", "WHO ASKS": who, "THE WISH": wish, "THE CHANGE": code, **more}
    return "".join(f"=== 0123456789abcdef {name} ===\n{text}\n" for name, text in parts.items())


class StoredAnswers(unittest.TestCase):
    def asks(self, prompt, text, model="claude-opus-5-6", more=b"", wrong=False):
        """Its exit code, what it printed, and what it wrote down."""
        with tempfile.TemporaryDirectory() as folder:
            if wrong:
                Path(folder, "wrong").touch()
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

    def test_the_wrong_code_differs_only_in_its_link(self):
        for prompt, differs in (("wish-check-2.md", False), ("wish-code-3.md", True), ("wish-cards-1.md", False)):
            right, wrong = (json.loads(self.asks(prompt, question(), wrong=wrong)[1])["result"] for wrong in (False, True))
            self.assertEqual(right != wrong, differs)
            self.assertEqual(right, wrong.replace("'That week'", "'This week'"))

    def test_a_changed_prompt_gets_no_old_answer(self):
        for prompt in ("wish-check-2.md", "wish-code-3.md", "wish-cards-1.md"):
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

    def test_a_question_in_another_form_gets_none(self):
        self.refuses("another form", "wish-check-2.md", WISH)


if __name__ == "__main__":
    unittest.main()
