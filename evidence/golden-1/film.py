#!/usr/bin/env python3
"""One film of the pictures that film.js has made, at their real times and uncut. It needs ffmpeg.

    film.py FOLDER OUTPUT.txt FILM.mp4
    film.py --missing FOLDER    says what a film of a wish and an update does not have, and nothing if it has all

OUTPUT.txt is what that run said (evidence/golden-1/results). A run that did not end with 0 gives no film, and neither does one
with a file `trouble` beside its pictures. A page that stands still sends no pictures, so each one stays until the next one comes.
It prints each moment that the people have marked, with its second in the film. Of a film-DATE-TIME.txt, a run with a wish and an update, it also says
what is missing."""
import subprocess
import sys
from pathlib import Path


# In a film of a wish and an update, in this order (people.js marks them). Between them there can be others, such as each state of the wish that the page
# has shown: "the page says: We are working on your wish". A wish that is built quickly can skip that one.
MOMENTS = ["Make a wish", "the first letter", "Send", "the wait begins", "the page says: Your wish is ready to try", "Try it",
           "the new page stands", "Keep it", "the own app stands", "the update starts", "the tab says what became of the version",
           "the page after the update stands"]


def read(folder):
    """The pictures with their times, the last one is "end", and the marks with theirs."""
    lines = [line.split(maxsplit=1) for line in (folder / "times").read_text(encoding="utf-8").splitlines()]
    marks = [rest.split(maxsplit=1) for name, rest in lines if name == "mark"]
    return [line for line in lines if line[0] != "mark"], marks


def seconds(folder):
    """A line for each mark: its second in the film, and its words."""
    pictures, marks = read(folder)
    return [f"{float(at) - float(pictures[0][1]):8.2f}  {words}" for at, words in marks]


def missing(folder):
    """What went wrong with it, that it has no end, and the first moment that is not there or not in its place."""
    pictures, marks = read(folder)
    trouble = folder / "trouble"
    found = trouble.read_text(encoding="utf-8").splitlines() if trouble.exists() else []
    if pictures[-1][0] != "end":
        found.append("it has no end")
    words = iter([words for _, words in marks])
    return found + [f"no moment {one!r} after the one before it" for one in MOMENTS if one not in words][:1]


def report(folder, output):
    """What is said of a film that is made: its moments. Only a run for the film (film-DATE-TIME.txt) has to have all of them."""
    gone = missing(folder) if output.name.startswith("film-") else []
    return [*seconds(folder), *(f"MISSING: {one}" for one in gone)]


def script(folder, output):
    """For ffmpeg: each picture and how long it stays."""
    if not output.read_text().endswith("\nended with: 0\n"):
        raise SystemExit(f"the run of {output} did not end with 0")
    if (folder / "trouble").exists():
        raise SystemExit(f"something went wrong with this film, look at it first: {(folder / 'trouble').read_text()}")
    rows, _ = read(folder)
    if rows[-1][0] != "end":
        raise SystemExit(f"{folder} has no end: that run was cut off")
    lines = ["ffconcat version 1.0"]
    for (name, at), (_, after) in zip(rows, rows[1:]):
        lines += [f"file {name}", f"duration {max(0.0, float(after) - float(at)):.6f}"]
    # ffmpeg forgets how long the last one stays, unless it is named again.
    return "\n".join([*lines, f"file {rows[-2][0]}", ""])


def main(folder, output, film):
    pictures = Path(folder).resolve()
    (pictures / "film.ffconcat").write_text(script(pictures, Path(output)))
    command = "ffmpeg -hide_banner -loglevel error -n -i film.ffconcat -vf fps=30 -c:v libx264 -crf 12 -pix_fmt yuv420p".split()
    subprocess.run([*command, str(Path(film).resolve())], check=True, cwd=pictures)
    print("\n".join(report(pictures, Path(output))))


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--missing":
        print("\n".join(missing(Path(sys.argv[2]))))
        sys.exit()
    if len(sys.argv) != 4:
        raise SystemExit(__doc__)
    main(*sys.argv[1:])
