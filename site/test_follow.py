"""Tests src/follow.ts, the spring that every picture follows: `python3 site/test_follow.py` (Node, no browser, no package)."""
import json
import subprocess
import unittest
from pathlib import Path

FOLLOW = Path(__file__).resolve().parent / "src/follow.ts"
# The test holds the clock and the frames. It gives how far the value went, and where it ended.
RUN = """
import { readFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
const [file, back] = process.argv.slice(1), code = stripTypeScriptTypes(readFileSync(file, 'utf8'), { mode: 'transform' })
const { Follow } = await import('data:text/javascript,' + encodeURIComponent(code))
const frames = []; let most = 0
globalThis.performance = { now: () => 5000 }; globalThis.requestAnimationFrame = (f) => frames.push(f)
const value = new Follow(0, () => { most = Math.max(most, Math.abs(value.value)) }, { matches: false }, 16)
value.to(1)
for (let i = 0; i < 1000 && frames.length; i++) frames.shift()(5000 - Number(back) + 16 * i)
console.log(JSON.stringify([most, value.value, frames.length]))
"""


class Spring(unittest.TestCase):
    def test_it_never_runs_ahead_of_its_target_when_a_frame_lies_in_the_past(self):
        """With a frame 500 ms back the tree showed the end of the wish beside "Ask"."""
        for back in (0, 16, 100, 500, 3000):
            with self.subTest(back=back):
                ran = subprocess.run(["node", "--input-type=module", "-e", RUN, str(FOLLOW), str(back)], capture_output=True, text=True)
                self.assertEqual(ran.returncode, 0, ran.stderr)
                most, end, waiting = json.loads(ran.stdout)
                self.assertLess(most, 1.01)
                self.assertEqual((end, waiting), (1, 0))


if __name__ == "__main__":
    unittest.main()
