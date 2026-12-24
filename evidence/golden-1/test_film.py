"""How long each picture of a film stays."""
import importlib.util
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location("film", Path(__file__).with_name("film.py"))
film = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(film)


def script(times):
    with tempfile.TemporaryDirectory() as folder:
        Path(folder, "times").write_text(times)
        return film.script(Path(folder))


class Film(unittest.TestCase):
    def test_a_picture_stays_until_the_next_one_and_the_last_until_the_end(self):
        said = script("00001.jpg 100.0\n00002.jpg 100.25\n00003.jpg 110.25\nend 112.5\n")
        wanted = "file 00001.jpg\nduration 0.250000\nfile 00002.jpg\nduration 10.000000\nfile 00003.jpg\nduration 2.250000\nfile 00003.jpg\n"
        self.assertEqual(said, "ffconcat version 1.0\n" + wanted)

    def test_a_run_that_was_cut_off_gives_no_film(self):
        with self.assertRaisesRegex(SystemExit, "no end"):
            script("00001.jpg 100.0\n00002.jpg 100.25\n")


if __name__ == "__main__":
    unittest.main()
