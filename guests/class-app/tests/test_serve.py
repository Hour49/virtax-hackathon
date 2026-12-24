"""`test --serve` of both releases, with a docker that only writes down what it was asked for: does the person at the
terminal learn what the address is for, and is everything removed afterwards?"""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

GUESTS = Path(__file__).resolve().parents[2]
RELEASES = ('class-app', 'class-app-v2')
DOCKER = '''#!/bin/sh
echo "$*" >>"$ASKED"
[ "$1" = port ] && echo 127.0.0.1:45678
[ "$1" = exec ] && exit "$STUB_ANSWERS"
exit 0
'''


class Serve(unittest.TestCase):
    def serve(self, release, stub_answers=0):
        with tempfile.TemporaryDirectory() as place:
            docker, asked = Path(place, 'docker'), Path(place, 'asked')
            docker.write_text(DOCKER, encoding='utf-8')
            docker.chmod(0o755)
            surroundings = {**os.environ, 'PATH': place + os.pathsep + os.environ['PATH'], 'ASKED': str(asked), 'STUB_ANSWERS': str(stub_answers)}
            run = subprocess.run([sys.executable, '-B', str(GUESTS / release / 'test'), '--serve'], input='\n', text=True,
                                 capture_output=True, env=surroundings, timeout=60)
            return run, asked.read_text(encoding='utf-8').splitlines()

    def test_it_says_what_the_address_is_for(self):
        for release in RELEASES:
            with self.subTest(release):
                run, _ = self.serve(release)
                self.assertEqual(run.returncode, 0, run.stderr)
                self.assertIn('The school app alone, without our server. Open this address in a browser and choose one of ten invented people:\n'
                              'http://127.0.0.1:45678/__dev\n', run.stdout)
                self.assertNotIn('Development router', run.stdout)

    def test_it_names_no_address_that_does_not_answer_yet(self):
        for release in RELEASES:
            with self.subTest(release):
                run, _ = self.serve(release, stub_answers=1)
                self.assertNotEqual(run.returncode, 0)
                self.assertNotIn('http://', run.stdout)

    def test_enter_removes_what_it_made(self):
        for release in RELEASES:
            with self.subTest(release):
                _, asked = self.serve(release)
                made = [line.split()[-1] for line in asked if line.startswith('network create')]
                gone = [line.split()[-1] for line in asked if line.startswith('network rm')]
                self.assertEqual(len(made), 2)
                self.assertEqual(sorted(made), sorted(gone))
                self.assertEqual(len([line for line in asked if line.startswith('rm -f ')]), 2)


if __name__ == '__main__':
    unittest.main()
