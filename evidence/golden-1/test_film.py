"""How long each picture of a film stays, which runs give no film, and that a film has its end."""
import importlib.util
import subprocess
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location("film", Path(__file__).with_name("film.py"))
film = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(film)


TIMES = "00001.jpg 100.0\nend 101.0\n"
# In the place of a tab and its browser. The last picture is on its way when the film is stopped, and comes after that.
LATE = """
import { films } from "FILM";
let sends;
const picture = () => sends({ data: "", metadata: { timestamp: 1 }, sessionId: 1 });
const browser = {
  on: (_, listener) => (sends = listener),
  send: async (what) => { if (what === "Page.startScreencast") setTimeout(picture, 0); },
};
const tab = { on() {}, viewportSize: () => ({ width: 1, height: 1 }), context: () => ({ newCDPSession: async () => browser }) };
const film = await films(tab, "FOLDER");
console.log(await film.ends());
picture();
"""


def script(times, output="26 checks, 0 failed, 202 s\n\nended with: 0\n", trouble=None):
    with tempfile.TemporaryDirectory() as folder:
        Path(folder, "times").write_text(times)
        Path(folder, "output.txt").write_text(output)
        if trouble is not None:
            Path(folder, "trouble").write_text(trouble)
        return film.script(Path(folder), Path(folder, "output.txt"))


class Film(unittest.TestCase):
    def test_a_picture_stays_until_the_next_one_and_the_last_until_the_end(self):
        said = script("00001.jpg 100.0\n00002.jpg 100.25\n00003.jpg 110.25\nend 112.5\n")
        wanted = "file 00001.jpg\nduration 0.250000\nfile 00002.jpg\nduration 10.000000\nfile 00003.jpg\nduration 2.250000\nfile 00003.jpg\n"
        self.assertEqual(said, "ffconcat version 1.0\n" + wanted)

    def test_a_run_that_was_cut_off_gives_no_film(self):
        with self.assertRaisesRegex(SystemExit, "no end"):
            script("00001.jpg 100.0\n00002.jpg 100.25\n")

    def test_a_run_that_did_not_end_with_0_gives_no_film(self):
        for output in ("26 checks, 1 failed\n\nended with: 1\n", "ended with: 0\nand then more\n", "26 checks, 0 failed\n", ""):
            with self.subTest(output=output), self.assertRaisesRegex(SystemExit, "did not end with 0"):
                script(TIMES, output)

    def test_a_film_with_trouble_is_refused_and_says_which(self):
        with self.assertRaisesRegex(SystemExit, "no new picture in 3 seconds"):
            script(TIMES, trouble="no new picture in 3 seconds\n")

    def test_a_picture_that_comes_after_the_end_is_not_in_the_film(self):
        with tempfile.TemporaryDirectory() as folder:
            code = LATE.replace("FILM", Path(__file__).with_name("film.js").as_uri()).replace("FOLDER", folder)
            ran = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, text=True, timeout=60, check=True)
            times = Path(folder, "times").read_text().splitlines()
            self.assertEqual((ran.stdout.strip(), len(times), times[-1].split()[0]), (str(len(times) - 1), len(times), "end"))
            self.assertEqual(len(list(Path(folder).glob("*.jpg"))), len(times) - 1)


if __name__ == "__main__":
    unittest.main()
