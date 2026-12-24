"""cut.sh cuts by the number of a picture, so it may only ever cut the film that these numbers were read from."""
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).parent
FILM = HERE / "results/golden-1-2026-12-24-185024.mp4"


def cut(film, take):
    return subprocess.run([HERE / "cut.sh", film, take], capture_output=True, text=True)


class Cut(unittest.TestCase):
    def test_another_film_is_refused_and_leaves_no_take(self):
        with tempfile.TemporaryDirectory() as folder:
            other, take = Path(folder, "other.mp4"), Path(folder, "take.mp4")
            other.write_bytes(FILM.read_bytes() + b"\0")
            said = cut(other, take)
            self.assertEqual(said.returncode, 2, said.stderr)
            self.assertIn("is another film", said.stderr)
            self.assertFalse(take.exists())

    def test_the_stored_film_is_the_one_that_the_numbers_are_for(self):
        with tempfile.TemporaryDirectory() as folder:
            # A stand-in for ffmpeg: cut.sh comes to it only after it has taken the film.
            path = Path(folder, "bin")
            path.mkdir()
            fake = path / "ffmpeg"
            fake.write_text("#!/bin/sh\necho the film was taken >&2\nexit 9\n")
            fake.chmod(0o755)
            said = subprocess.run([HERE / "cut.sh", FILM, Path(folder, "take.mp4")], capture_output=True, text=True, env={"PATH": f"{path}:/usr/bin:/bin"})
            self.assertEqual((said.returncode, said.stderr), (9, "the film was taken\n"))


if __name__ == "__main__":
    unittest.main()
