"""The days of release 2 follow from the invented people and the pages, so nobody writes them by hand."""
from pathlib import Path
import subprocess
import sys
import unittest

MAKE = Path(__file__).resolve().parents[2] / 'team-app-v2/make_facts.py'


class FactsTests(unittest.TestCase):
    def test_the_file_is_the_one_that_the_data_and_the_pages_make(self):
        done = subprocess.run([sys.executable, '-B', MAKE, '--check'], capture_output=True, text=True)
        self.assertEqual((done.returncode, done.stderr), (0, ''))


if __name__ == '__main__':
    unittest.main()
