#!/usr/bin/env python3
"""One film of the pictures that film.js has made, at their real times and uncut. It needs ffmpeg.

    film.py FOLDER OUTPUT.txt FILM.mp4

OUTPUT.txt is what that run said (evidence/golden-1/results). A run that did not end with 0 gives no film, and neither does one
with a file `trouble` beside its pictures. A page that stands still sends no pictures, so each one stays until the next one comes."""
import subprocess
import sys
from pathlib import Path


def script(folder, output):
    """For ffmpeg: each picture and how long it stays."""
    if not output.read_text().endswith("\nended with: 0\n"):
        raise SystemExit(f"the run of {output} did not end with 0")
    if (folder / "trouble").exists():
        raise SystemExit(f"something went wrong with this film, look at it first: {(folder / 'trouble').read_text()}")
    rows = [line.split() for line in (folder / "times").read_text().splitlines()]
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


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit(__doc__)
    main(*sys.argv[1:])
