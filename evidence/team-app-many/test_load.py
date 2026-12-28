"""python3 -m unittest evidence/team-app-many/test_load.py"""
import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("load_many", Path(__file__).with_name("load.py"))
load = importlib.util.module_from_spec(spec)
spec.loader.exec_module(load)


class Most(unittest.TestCase):
    def test_only_what_others_used_since_the_last_look_and_the_most_first(self):
        last = {1: ("python3.13", 10.0), 2: ("node", 5.0), 3: ("postgres", 0.0), 4: ("whole_wish-1a2b", 0.0), 5: ("bash", 7.0)}
        now = {1: ("python3.13", 11.0), 2: ("node", 8.0), 3: ("postgres", 2.0), 4: ("whole_wish-1a2b", 2.0), 5: ("bash", 7.1), 6: ("python3", 1.0)}
        # 3 is in our Docker, 4 is our run, 5 did next to nothing, and 6 is new.
        self.assertEqual(load.most(last, now, 2, lambda process: process == 3), {"node": 1.5, "python": 1.0})

    def test_the_name_of_a_program_that_is_not_on_the_list_is_not_written_down(self):
        now = {1: ("secret-project", 1.0), 2: ("secret-project-2", 1.0), 3: ("cargo", 0.5)}
        self.assertEqual(load.most({}, now, 1, lambda process: False), {"another program": 2.0, "cargo": 0.5})

    def test_three_names_are_enough(self):
        now = {number: (name, 9.0 - number) for number, name in enumerate(("node", "cargo", "rustc", "git"))}
        self.assertEqual(list(load.most({}, now, 1, lambda process: False)), ["node", "cargo", "rustc"])


if __name__ == "__main__":
    unittest.main()
