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

# The same, and somebody has to read the page. The wait after the mark is written down and not made.
STANDS = """
import { readFileSync } from "node:fs";
const [later, waits] = [setTimeout, []];
globalThis.setTimeout = (does, time) => {
  if (!readFileSync("FOLDER/times", { encoding: "utf8", flag: "a+" }).includes("mark")) return later(does, time);
  waits.push(time);
  return later(does, 0);
};
""" + LATE.replace("console.log(await film.ends());\npicture();", 'await new Promise((done) => later(done, 0)); // the first picture\nawait film.stands("the page");\nconsole.log(waits.join());')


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

    def runs(self, code, folder):
        code = code.replace("FILM", Path(__file__).with_name("film.js").as_uri()).replace("FOLDER", folder)
        return subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, text=True, timeout=60, check=True)

    def test_a_page_that_somebody_has_to_read_is_drawn_before_its_mark_and_stays_after_it(self):
        with tempfile.TemporaryDirectory() as folder:
            ran = self.runs(STANDS, folder)
            names = [line.split()[0] for line in Path(folder, "times").read_text().splitlines()]
            # Two starts, so the second picture is the one of the page that stands there.
            self.assertEqual(names.index("mark"), 2, names)
            self.assertGreaterEqual(int(ran.stdout.split(",")[0]), 2000)

    def test_a_picture_that_comes_after_the_end_is_not_in_the_film(self):
        with tempfile.TemporaryDirectory() as folder:
            ran = self.runs(LATE, folder)
            times = Path(folder, "times").read_text().splitlines()
            self.assertEqual((ran.stdout.strip(), len(times), times[-1].split()[0]), (str(len(times) - 1), len(times), "end"))
            self.assertEqual(len(list(Path(folder).glob("*.jpg"))), len(times) - 1)


def missing(times, trouble=None):
    with tempfile.TemporaryDirectory() as folder:
        Path(folder, "times").write_text(times)
        if trouble is not None:
            Path(folder, "trouble").write_text(trouble)
        return film.missing(Path(folder))


class Marks(unittest.TestCase):
    MARKS = [f"mark {110 + number} {words}\n" for number, words in enumerate(film.MOMENTS)]

    def test_a_mark_changes_no_picture_and_has_its_second_in_the_film(self):
        times = "00001.jpg 100.0\nmark 100.5 Make a wish\n00002.jpg 101.0\nmark 102.25 the first letter\nend 103.0\n"
        self.assertEqual(script(times), script("00001.jpg 100.0\n00002.jpg 101.0\nend 103.0\n"))
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, "times").write_text(times)
            self.assertEqual(film.seconds(Path(folder)), ["    0.50  Make a wish", "    2.25  the first letter"])

    def test_a_mark_after_the_last_picture_is_no_end(self):
        with self.assertRaisesRegex(SystemExit, "no end"):
            script("00001.jpg 100.0\nmark 100.5 Make a wish\n")

    def test_a_film_with_every_moment_misses_nothing(self):
        between = ["mark 111.5 the page says: Your wish is in line\n"]
        self.assertEqual(missing("".join(["00001.jpg 100.0\n", *self.MARKS[:2], *between, *self.MARKS[2:], "end 200.0\n"])), [])

    def test_a_wish_that_is_built_between_two_looks_of_the_panel_misses_nothing(self):
        """The rehearsal of 28 December 2026, 20:06. The panel asks every 10 seconds, so it went from "in line" to "ready" and never said that we work on it."""
        said = ["Make a wish", "the first letter", "Send", "the wait begins", "the page says: Your wish is in line", "the page says: Your wish is ready to try",
                "Try it", "the new page stands", "Keep it", "the own app stands", "the update starts", "the tab says what became of the version",
                "the page after the update stands"]
        self.assertEqual(missing("".join(["00001.jpg 100.0\n", *(f"mark {101 + at} {words}\n" for at, words in enumerate(said)), "end 200.0\n"])), [])

    def test_a_moment_that_is_gone_or_in_the_wrong_place_is_named(self):
        for number, words in enumerate(film.MOMENTS):
            without = [*self.MARKS[:number], *self.MARKS[number + 1:]]
            # At the end it is in its place only if it is the last one.
            for marks in (without, [*without, self.MARKS[number]])[:1 if number == len(self.MARKS) - 1 else 2]:
                with self.subTest(words=words, marks=len(marks)):
                    named = missing("".join(["00001.jpg 100.0\n", *marks, "end 200.0\n"]))
                    after = words if marks is without else film.MOMENTS[number + 1]
                    self.assertEqual(named, [f"no moment {after!r} after the one before it"])

    def test_trouble_and_no_end_are_named_too(self):
        self.assertEqual(missing("".join(["00001.jpg 100.0\n", *self.MARKS]), "no new picture in 3 seconds\n"), ["no new picture in 3 seconds", "it has no end"])

    def test_a_film_that_is_made_says_which_moment_it_does_not_have(self):
        """Only a run for the film has to have them all: a wish without an update has none after the yes."""
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, "times").write_text("".join(["00001.jpg 100.0\n", *self.MARKS[:-1], "end 200.0\n"]))
            said = {name: film.report(Path(folder), Path(f"{name}-2026-12-28-185502.txt")) for name in ("film", "golden-1")}
        self.assertEqual(said["film"], [*said["golden-1"], f"MISSING: no moment {film.MOMENTS[-1]!r} after the one before it"])
        self.assertEqual(len(said["golden-1"]), len(film.MOMENTS) - 1)


if __name__ == "__main__":
    unittest.main()
