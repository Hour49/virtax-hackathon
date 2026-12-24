"""How long each picture of a film stays, and which runs give no film."""
import importlib.util
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location("film", Path(__file__).with_name("film.py"))
film = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(film)


TIMES = "00001.jpg 100.0\nend 101.0\n"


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


if __name__ == "__main__":
    unittest.main()
