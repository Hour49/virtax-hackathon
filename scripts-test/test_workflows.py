"""Can GitHub read our workflows? uv run --quiet --no-project --with pyyaml==6.0.3 scripts-test/test_workflows.py

A file that is no YAML starts no job at all, and the failed run looks like any other one. This happened on 24 December."""
import unittest
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parent.parent / ".github/workflows"


class Workflows(unittest.TestCase):
    def test_each_can_be_read_and_has_jobs_with_steps(self):
        files = sorted(WORKFLOWS.glob("*.y*ml"))
        self.assertTrue(files)
        for file in files:
            with self.subTest(file.name):
                jobs = yaml.safe_load(file.read_text(encoding="utf-8"))["jobs"]
                self.assertTrue(jobs)
                for name, job in jobs.items():
                    self.assertTrue(job["steps"], name)


if __name__ == "__main__":
    unittest.main()
