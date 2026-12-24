#!/usr/bin/env python3
"""One film of the pictures that film.js has made, at their real times and uncut: film.py FOLDER FILM.mp4. It needs ffmpeg.

A page that stands still sends no pictures, so each one stays until the next one comes."""
import subprocess
import sys
from pathlib import Path


def script(folder):
    """For ffmpeg: each picture and how long it stays."""
    rows = [line.split() for line in (folder / "times").read_text().splitlines()]
    if rows[-1][0] != "end":
        raise SystemExit(f"{folder} has no end: that run was cut off")
    lines = ["ffconcat version 1.0"]
    for (name, at), (_, after) in zip(rows, rows[1:]):
        lines += [f"file {name}", f"duration {max(0.0, float(after) - float(at)):.6f}"]
    # ffmpeg forgets how long the last one stays, unless it is named again.
    return "\n".join([*lines, f"file {rows[-2][0]}", ""])


def main(folder, film):
    pictures = Path(folder).resolve()
    (pictures / "film.ffconcat").write_text(script(pictures))
    command = "ffmpeg -hide_banner -loglevel error -n -i film.ffconcat -vf fps=30 -c:v libx264 -crf 12 -pix_fmt yuv420p".split()
    subprocess.run([*command, str(Path(film).resolve())], check=True, cwd=pictures)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(*sys.argv[1:])
