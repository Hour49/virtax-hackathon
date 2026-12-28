"""Tests the option `owner` of src/one-diagram.js: `python3 site/test_one_diagram.py` (Node, no browser, no package).

A picture that stands still (docs/pictures/update.svg) shows an update at step 3, and the way of step 4, Decide, ends at
the person. The website names that person "the owner" only while step 4 is drawn. With `owner: true` the person of an
update is "the owner" at every step. Without the option nothing changes."""
import json
import subprocess
import unittest
from pathlib import Path

DIAGRAM = Path(__file__).resolve().parent / "src/one-diagram.js"
# For each state, width and step: is the drawing without the option the one with `owner: false`, what the person is
# called without and with the option, and whether the two drawings differ in anything but that name.
RUN = """
const { oneDiagram } = await import(process.argv[1])
const called = (drawn) => ['the owner', 'Mira'].filter((name) => drawn.includes('>' + name + '</text>'))
const out = []
for (const state of ['wish', 'update']) for (const narrow of [false, true]) for (let step = 0; step <= 12; step++) {
  const p = step / 2, plain = oneDiagram(state, p, { narrow, name: 'Mira' }), off = oneDiagram(state, p, { narrow, name: 'Mira', owner: false }), on = oneDiagram(state, p, { narrow, name: 'Mira', owner: true })
  out.push({ state, narrow, p, same: plain === off, plain: called(plain), on: called(on), only_the_name: on === plain.replace('>Mira</text>', '>the owner</text>') })
}
console.log(JSON.stringify(out))
"""


class TheOwner(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        ran = subprocess.run(["node", "--input-type=module", "-e", RUN, DIAGRAM.as_uri()], capture_output=True, text=True)
        assert ran.returncode == 0, ran.stderr
        cls.drawn = json.loads(ran.stdout)

    def test_without_the_option_the_drawing_is_the_one_with_it_off(self):
        self.assertEqual(len(self.drawn), 52)
        self.assertEqual([one for one in self.drawn if not one["same"]], [])

    def test_a_wish_never_has_an_owner(self):
        for one in self.drawn:
            if one["state"] == "wish":
                with self.subTest(**{key: one[key] for key in ("narrow", "p")}):
                    self.assertEqual((one["plain"], one["on"]), (["Mira"], ["Mira"]))

    def test_the_person_of_an_update_is_the_owner_at_every_step_only_with_the_option(self):
        for one in self.drawn:
            if one["state"] == "update":
                with self.subTest(**{key: one[key] for key in ("narrow", "p")}):
                    # without it: the owner only while step 4, Decide, is drawn
                    self.assertEqual(one["plain"], ["the owner"] if 3 < one["p"] <= 4 else ["Mira"])
                    self.assertEqual(one["on"], ["the owner"])
                    self.assertTrue(one["only_the_name"])


if __name__ == "__main__":
    unittest.main()
