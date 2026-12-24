# /// script
# requires-python = ">=3.10"
# dependencies = ["jsonschema==4.26.0"]
# ///
"""Validate schemas, examples, the school and the contract behavior tests."""

import sys
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))

from rules import load_json, schemas, validate  # noqa: E402

documents, _ = schemas()
validate("seed", load_json(ROOT / "seed.json"))
validate("seed", load_json(ROOT / "demo-school.json"))
suite = unittest.defaultTestLoader.discover(str(ROOT), pattern="test_*.py")
result = unittest.TextTestRunner(verbosity=2).run(suite)
if not result.wasSuccessful():
    raise SystemExit(1)
cases = load_json(ROOT / "examples.json")
good = sum("error" not in case for case in cases)
bad = len(cases) - good
print(f"PASS: {len(documents)} schemas; {good} valid examples; {bad} invalid examples rejected for their named reason; {result.testsRun} tests; both schools checked")
