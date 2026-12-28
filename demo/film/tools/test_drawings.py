#!/usr/bin/env python3
"""Tests of tools/drawings.py: the website's two modules as plain scripts for the film."""

import pathlib
import shutil
import subprocess
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import drawings  # noqa: E402

MODULE = """// a drawing
export const BOX = [800, 680]
const C = { line: '#1b2340' }
export function layers(p) { return [C.line, String(p)] }
export const oneTree = (p) => layers(p).join(' ')
"""


class AsAPlainScript(unittest.TestCase):
    def test_what_the_module_exports_is_one_object_and_no_export_is_left(self):
        script = drawings.plain(MODULE, "ONE_TREE", "one-tree.js")
        self.assertNotRegex(script, r"(?m)^\s*export\b")
        self.assertIn("window.ONE_TREE = (() => {", script)
        self.assertIn("return { BOX, layers, oneTree };", script)
        # its own names stay inside: two files may both call something C
        self.assertNotRegex(script, r"(?m)^window\.C\b")

    @unittest.skipUnless(shutil.which("node"), "node is not installed")
    def test_the_script_draws_what_the_module_draws(self):
        script = drawings.plain(MODULE, "ONE_TREE", "one-tree.js")
        ran = subprocess.run(
            ["node", "-e", "const window = {};\n" + script + "\nconsole.log(window.ONE_TREE.oneTree(2.5), window.ONE_TREE.BOX.join('x'))"],
            capture_output=True,
            text=True,
        )
        self.assertEqual(ran.stdout.strip(), "#1b2340 2.5 800x680", ran.stderr)

    def test_it_names_the_file_that_it_was_made_from(self):
        first = drawings.plain(MODULE, "ONE_TREE", "one-tree.js").splitlines()[0]
        self.assertIn("one-tree.js", first)
        self.assertNotEqual(first, drawings.plain(MODULE + "\n// changed\n", "ONE_TREE", "one-tree.js").splitlines()[0])

    def test_a_module_that_needs_another_file_is_refused(self):
        with self.assertRaises(drawings.Refused):
            drawings.plain("import { C } from './colours.js'\n" + MODULE, "ONE_TREE", "one-tree.js")

    def test_an_export_that_would_be_lost_is_refused(self):
        for more in ("export default oneTree\n", "export { C }\n"):
            with self.subTest(more=more), self.assertRaises(drawings.Refused):
                drawings.plain(MODULE + more, "ONE_TREE", "one-tree.js")

    def test_a_file_that_exports_nothing_is_refused(self):
        with self.assertRaises(drawings.Refused):
            drawings.plain("const C = 1\n", "ONE_TREE", "one-tree.js")


if __name__ == "__main__":
    unittest.main()
