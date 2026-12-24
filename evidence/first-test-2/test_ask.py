"""Self-checks of the clean call and of the search for personal data. No model call: python -m unittest test_ask"""
import json
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import ask
import personal

ADDRESS = "jane.doe" "@mail.invalid"  # in pieces, so that a search of this folder doesn't find it


class CleanCall(unittest.TestCase):
    def setUp(self):
        """ask.py refuses to work below somebody's home folder, and this checkout can lie in one. So it believes to be in another place."""
        places = (tempfile.gettempdir(), str(Path(__file__).resolve().parents[3]))
        place = tempfile.TemporaryDirectory(dir=next(one for one in places if not personal.kinds(one)))
        self.addCleanup(place.cleanup)
        elsewhere = mock.patch.object(ask, "__file__", str(Path(place.name, "repo/evidence/first-test-2/ask.py")))
        elsewhere.start()
        self.addCleanup(elsewhere.stop)

    @unittest.skipUnless(shutil.which("claude"), "needs the claude program")
    def test_the_request_holds_our_two_texts_and_only_the_two_known_additions(self):
        body = ask.request("OUR QUESTION", "OUR SYSTEM PROMPT")
        self.assertEqual((body["model"], body["tools"], body["output_config"]), (ask.MODEL, [], {"effort": ask.EFFORT}))
        header, agent, system, address, question, computer = ask.seen(body)
        self.assertEqual((system, question), ("OUR SYSTEM PROMPT", "OUR QUESTION"))
        self.assertTrue(header.startswith("x-anthropic-billing-header: ") and "\n" not in header)
        self.assertEqual(agent, "You are a Claude agent, built on Anthropic's Claude Agent SDK.")
        self.assertEqual(re.findall(r"^# (\w+)", address, re.M), ["userEmail"])  # no claudeMd, no memory
        self.assertTrue(computer.startswith("# Environment\n") and "Is a git repository: false" in computer)
        self.assertEqual(personal.kinds(computer), [])

    def answered(self, folder, **changes):
        report = {"subtype": "success", "is_error": False, "result": "text\n", "stop_reason": "end_turn", "session_id": "secret-session",
                  "credential_expires_at": "secret-date", "modelUsage": {ask.MODEL: {}}} | changes
        with mock.patch("ask.subprocess") as fake:  # only in ask: personal.py asks git for names through the same module
            fake.TimeoutExpired = subprocess.TimeoutExpired
            fake.run.return_value = mock.Mock(stdout=json.dumps(report), returncode=0)
            return ask.ask("Q", folder), fake.run

    def test_only_listed_fields_are_stored_and_a_stored_answer_is_not_asked_again(self):
        with tempfile.TemporaryDirectory() as folder:
            (answer, call), run = self.answered(folder)
            self.assertEqual((answer, call["cut_off"], run.call_count), ("text\n", False, 1))
            self.assertNotIn("secret", "".join(f.read_text(encoding="utf-8") for f in Path(folder).iterdir()))
            _, run = self.answered(folder)
            self.assertEqual(run.call_count, 0)
            with self.assertRaises(ValueError):
                ask.ask("another question", folder)

    def test_a_failed_call_is_no_answer_and_leaves_nothing(self):
        for change in ({"is_error": True, "result": "limit reached for secret-account"}, {"modelUsage": {"another-model": {}}}):
            with tempfile.TemporaryDirectory() as folder, self.assertRaises(ask.NoAnswer) as raised:
                self.answered(folder, **change)
            self.assertNotIn("secret", str(raised.exception))
        with tempfile.TemporaryDirectory() as folder:
            self.assertTrue(self.answered(folder, stop_reason="max_tokens")[0][1]["cut_off"])

    def test_an_answer_with_the_address_in_it_is_not_stored(self):
        with tempfile.TemporaryDirectory() as folder:
            with self.assertRaises(ask.Personal) as raised:
                self.answered(folder, result=f"<!-- by {ADDRESS} -->")
            self.assertEqual((list(Path(folder).iterdir()), "jane" in str(raised.exception)), ([], False))

    def test_a_working_folder_with_a_name_in_its_path_is_refused(self):
        with mock.patch.object(ask, "__file__", "/ho" "me/jdoe/repo/wt/evidence/first-test-2/ask.py"), self.assertRaises(ask.Personal):
            ask.empty_folder()


class PersonalData(unittest.TestCase):
    PLANTED = {"e-mail address": "write to " + ADDRESS, "folder of a user": r'{"cwd": "C:\\Us' r'ers\\jdoe\\Temp"}',
               "key or token": "sk-ant" "-oat01-abcdefgh", "ID of a session, request or account": "1b4e28ba" "-2fa1-11d2-883f-0016d3cca427",
               "name, address or ID of somebody here": "Thanks, Janedoe!"}

    def test_every_planted_kind_is_found_and_not_repeated(self):
        for kind, text in self.PLANTED.items():
            with self.subTest(kind), tempfile.TemporaryDirectory() as folder:
                Path(folder, "deep").mkdir()
                Path(folder, "deep", "answer.txt").write_text("fine\n" + text, encoding="utf-8")
                finds, _ = personal.search([folder], {"janedoe"})
                self.assertIn((2, kind), [(line, k) for _, line, k in finds])
                self.assertFalse(re.search("jane|jdoe|abcdefgh|2fa1", str([f[1:] for f in finds]), re.I))
        for path in ("/ho" "me/jdoe/x", "/c/Us" "ers/jdoe", "/Us" "ers/jdoe/x", "/mnt/c/Us" "ers/jdoe"):
            self.assertEqual(personal.kinds(path, {"janedoe"}), ["folder of a user"], path)

    def test_the_schools_invented_data_and_the_app_pass(self):
        root = Path(__file__).resolve().parents[2]
        self.assertEqual(personal.search([root / "contracts/seed.json", root / "guests/class-app/pages", root / "guests/class-app/lib"])[0], [])

    def test_it_knows_who_runs_it(self):
        with tempfile.TemporaryDirectory() as folder:
            for n, word in enumerate(personal.owned()):
                Path(folder, f"{n}.txt").write_text(f"by {word}.", encoding="utf-8")
            finds, count = personal.search([folder])
            self.assertEqual(len({file for file, _, _ in finds}), count)
            self.assertGreaterEqual(count, 3)


if __name__ == "__main__":
    unittest.main()
