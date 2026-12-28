"""Do the people who save in golden-2-live.sh last as long as the update? `python3 apps/control/tests/test_savers_last.py`.

The data service allows each person 50 messages a day, so a group that saves too fast has nobody left in a long update,
and the run ends there (24 December 2026, 15:59). This reads the script's own calls and works out how long each group
lasts at least, as if a save took no time. It starts nothing and says nothing about virtax.
"""
import pathlib
import re
import unittest

HERE = pathlib.Path(__file__).resolve().parent
SCRIPT = (HERE / "golden-2-live.sh").read_text()
ALLOWED = int(re.search(r"MOST_SENT: usize = (\d+);",
                        (HERE / "../../../crates/core/src/formats/class_app_v1.rs").read_text())[1])
# The invented school has a few messages of theirs already.
SPARE = 2


def groups():
    """(pause in ms, first number, last number, how many at once, people) of each group."""
    longest = int(re.search(r"^LONGEST=(\d+) ", SCRIPT, re.M)[1])
    found = []
    for line in re.findall(r"^\s*(save_(?:with|for) .+)$", SCRIPT, re.M):
        kind, *words = line.replace('"$LONGEST"', str(longest)).split()
        if kind == "save_for":
            minutes, first, last, *people = words
            pause, at_once = int(minutes) * 60_000 // ((int(last) - int(first) + 1) * len(people)) + 1, 1
        else:
            pause, first, last, at_once, *people = words
        found.append((int(pause), int(first), int(last), int(at_once), people))
    return longest * 60_000, found


def lasts(pause, first, last, at_once, people):
    """Until somebody ends and nobody can take over."""
    turn = (last - first + 1) * pause
    return turn * (len(people) // at_once)


class SaversLast(unittest.TestCase):
    def test_while_the_versions_are_tested_somebody_can_save_until_the_script_gives_up(self):
        longest, found = groups()
        self.assertGreaterEqual(max(lasts(*group) for group in found), longest)
        # The longest update so far took 35 minutes.
        self.assertGreaterEqual(longest, 3 * 35 * 60_000)

    def test_the_quick_groups_last_far_longer_than_what_they_are_there_for(self):
        # The copy took 3 s, the switch 13 s and the clearing up after it 10 s.
        _, (copy, switch, after, _) = groups()  # in the order of the script
        self.assertGreaterEqual(lasts(*copy), 60_000)
        self.assertGreaterEqual(lasts(*switch), 3 * 13_000 * 0.8)
        self.assertGreaterEqual(lasts(*after), 10 * 60_000)

    def test_the_people_of_the_switch_with_its_kills_last_twice_as_long_as_it_takes(self):
        # copy-switch-live.sh switch, 24 December 2026, 19:56: they had nobody left after 98 s.
        rust = (HERE / "copy_switch/live/savers.rs").read_text()
        people = re.findall(r'^    "((?:pupil|teacher)-\d)",$', rust, re.M)
        at_once = int(re.search(r"^const AT_ONCE: usize = (\d+);", rust, re.M)[1])
        most = ALLOWED - int(re.search(r"^const MOST_SAVES: usize = MOST_SENT - (\d+);", rust, re.M)[1])
        script = (HERE / "copy_switch/switch.sh").read_text()
        pause = int(re.search(r"^start_savers (\d+) ", script, re.M)[1])
        # The script itself waits for so many saves. Each `stands` waits for some.
        in_stands = int(re.search(r"^    some_saves (\d+)$", script, re.M)[1])
        waits_for = sum(map(int, re.findall(r"^some_saves (\d+)$", script, re.M))) + in_stands * len(re.findall(r'^stands "', script, re.M))
        self.assertEqual(waits_for, 60)
        # Everything else takes about 100 s in a quiet run: 90 s, and `control` starts twice more to clear up.
        takes = 100_000 + waits_for * pause // at_once
        self.assertGreaterEqual(lasts(pause, 1, most, at_once, people), 2 * takes)

    def test_the_people_of_the_three_kills_last_longer_than_the_script_waits(self):
        script, kill = (HERE / "kill-switch-live.sh").read_text(), (HERE / "kill_switch/kill.sh").read_text()
        # Without a film, and with one.
        lists = [people.split() for people in re.findall(r'^(?:! is_filmed \|\| )?PEOPLE="(.*)"$', script, re.M)]
        self.assertEqual(len(lists), 2)
        found = [[int(one) for one in group] for group in re.findall(r"^save_with (\d+) (\d+) (\d+) (\d+) \$PEOPLE$", script, re.M)]
        self.assertEqual(len(found), 3)
        # One time for all waits from "Begin" to the kill. The start of `control` and the last saves come after it.
        longest = int(re.search(r"^LONGEST=\$\{LONGEST:-(\d+)\} ", kill, re.M)[1])
        self.assertEqual(re.findall(r'soon "?\$\(?(\w+)\)?"? ', kill), ["left", "left", "left"])
        for group in found:
            for people in lists:
                self.assertGreaterEqual(lasts(*group, people), (longest + 180) * 1000)
        numbers = [number for _, first, last, _ in found for number in range(first, last + 1)]
        self.assertEqual(len(numbers), len(set(numbers)))
        self.assertLessEqual(len(numbers), ALLOWED - SPARE)

    def test_nobody_uses_a_number_twice_or_sends_too_much(self):
        numbers = {}
        for _, first, last, _, people in groups()[1]:
            for person in people:
                numbers.setdefault(person, []).extend(range(first, last + 1))
        for person, used in numbers.items():
            self.assertEqual(len(used), len(set(used)), person)
            self.assertLessEqual(len(used), ALLOWED - SPARE, person)


if __name__ == "__main__":
    unittest.main()
