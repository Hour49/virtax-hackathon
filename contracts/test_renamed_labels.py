"""What the schema says about one entry for a renamed label. The types in crates/core say the same."""

import unittest
from pathlib import Path

from rules import ContractError, load_json, validate

ROOT = Path(__file__).resolve().parent


class RenamedLabelTests(unittest.TestCase):
    def rejected(self, change, code):
        value = load_json(ROOT / "release/examples/valid-renamed-label.json")
        change(value["label_renames"])
        with self.assertRaises(ContractError) as error:
            validate("release", value)
        self.assertEqual(error.exception.code, code)

    def test_an_entry_has_its_four_fields_and_nothing_else(self):
        wrong = {"from": "Title ", "to": "Head\nline", "reviewed_by": "Owner 1", "reviewed_at": "2026-12-23 12:00:00Z"}
        for field, text in wrong.items():
            with self.subTest(field=field):
                self.rejected(lambda entries: entries[1].pop(field), "schema.required")
                self.rejected(lambda entries: entries[1].update({field: text}), "schema.pattern")
        self.rejected(lambda entries: entries[1].update(why="The same field."), "schema.additionalProperties")

    def test_a_list_has_at_most_100_entries(self):
        self.rejected(lambda entries: entries.extend(entries[:1] * 99), "schema.maxItems")


if __name__ == "__main__":
    unittest.main()
