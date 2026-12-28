"""python3 -m unittest evidence/team-app-many/test_count.py"""
import contextlib
import importlib.util
import io
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("count_many", Path(__file__).with_name("count.py"))
count = importlib.util.module_from_spec(spec)
spec.loader.exec_module(count)


def save(row, status, round=1):
    return {"round": round, "rows": [row], "status": status}


class Wrong(unittest.TestCase):
    def test_lost_too_many_and_unknown(self):
        saves = [save("comment|a", 200), save("comment|a", 200), save("move|b", 409), save("task|c", 500), save("tick|d", 200), save("tick|d", 200, 2)]
        right = ["comment|a", "tick|d"]
        self.assertEqual(count.wrong(saves, right), ([], [], []))
        self.assertEqual(count.wrong(saves, [*right, "task|c"]), ([], [], []))
        self.assertEqual(count.wrong(saves, ["tick|d"]), (["comment|a"], [], []))
        self.assertEqual(count.wrong(saves, [*right, "comment|a"]), ([], ["comment|a"], []))
        self.assertEqual(count.wrong(saves, [*right, "move|b"]), ([], ["move|b"], []))
        self.assertEqual(count.wrong(saves, [*right, "task|e"]), ([], [], ["task|e"]))

    def test_the_same_move_in_two_rounds_is_two_rows(self):
        saves = [save("move|a", 200, 1), save("move|a", 200, 5)]
        self.assertEqual(count.wrong(saves, ["move|a"] * 2), ([], [], []))
        self.assertEqual(count.wrong(saves, ["move|a"]), (["move|a"], [], []))

    def test_without_a_file_it_counts_the_runs_and_not_what_else_is_in_results(self):
        with contextlib.redirect_stdout(io.StringIO()) as said:
            self.assertEqual(count.main([]), 0)
        self.assertEqual([line.split(":")[0] for line in said.getvalue().splitlines() if line.startswith("run-")],
                         ["run-1.jsonl", "run-3.jsonl", "run-4.jsonl", "run-5.jsonl", "run-8.jsonl"])


if __name__ == "__main__":
    unittest.main()
