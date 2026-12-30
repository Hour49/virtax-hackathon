#!/usr/bin/env python3
"""Cuts wish.gif, one wish in about 15 seconds, from the stored take of the run on virtax:

    python3 docs/pictures/wish.py            writes wish.gif beside this script. It needs ffmpeg
    python3 docs/pictures/wish.py FILE       writes it to FILE instead

Every picture in it is from that take, at its real speed. What is left out is waiting: for the AI, for a page to load, and
while the pointer stands still. The view moves closer to the panel, so that its words can be read on a phone. Nothing is
drawn into it. The pointer was drawn by the script of that run."""
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
TAKE = HERE.parents[1] / "evidence/golden-1/results/film-2026-12-28-203254.mp4"
SIZE = (960, 540)
# 8 hundredths of a second for each picture: a GIF can't say every number.
FPS = 12.5
WIDE_IN_TAKE = 1920

# What is seen: left, top and width in the take. The height follows from the width.
ALL = (0, 0, 1920)
FORM = (1096, 396, 824)
PANEL = (1040, 574, 880)
TRIAL = (920, 504, 1000)
PAGE = (40, 42, 1420)

# Each piece of the take: from, to (its seconds), what is seen, and what the view moves to, from when and for how long.
SHOTS = (
    (0.12, 4.96, ALL, (FORM, 1.0, 0.5)),  # the button, the panel, the sentence, "Send"
    (5.04, 6.24, PANEL, None),  # "We are on it"
    (74.0, 74.9, PANEL, None),  # "Building"
    (75.3, 76.1, PANEL, None),  # "Ready: try it"
    (76.9, 77.62, PANEL, None),  # "Try it"
    (78.12, 80.12, ALL, None),  # the trial: the new link, and the new page
    (83.2, 83.94, TRIAL, None),  # "Keep it"
    (84.44, 87.8, ALL, (PAGE, 1.3, 0.6)),  # "It is yours now", and the new page in their own app
)


def pictures(shot):
    """How many pictures of the GIF a piece of the take gives."""
    return round((shot[1] - shot[0]) * FPS)


def way(first, last, begins, takes):
    """A number that goes from `first` to `last`, slowly at both ends. `on` is ffmpeg's number of the picture."""
    if first == last:
        return str(first)
    part = f"clip((on/{FPS}-{begins})/{takes},0,1)"
    return f"({first}+({last}-{first})*{part}*{part}*(3-2*{part}))"


def view(seen, move):
    to, begins, takes = move or (seen, 0, 1)
    left, top, wide = (way(a, b, begins, takes) for a, b in zip(seen, to))
    # The take is made twice as large first, because zoompan can only begin at a whole pixel.
    return f"scale=iw*2:-1,zoompan=z='{WIDE_IN_TAKE}/{wide}':x='2*{left}':y='2*{top}':d=1:s={SIZE[0]}x{SIZE[1]}:fps={FPS}"


def filters():
    parts, names = [], ""
    for number, shot in enumerate(SHOTS):
        begins, ends, seen, move = shot
        parts.append(
            f"[0:v]trim={begins}:{ends + 0.2},setpts=PTS-STARTPTS,fps={FPS},trim=end_frame={pictures(shot)},{view(seen, move)},setsar=1[s{number}]"
        )
        names += f"[s{number}]"
    parts.append(f"{names}concat=n={len(SHOTS)}:v=1,split[a][b]")
    parts.append("[a]palettegen=stats_mode=full[colours]")
    parts.append("[b][colours]paletteuse=dither=none:diff_mode=rectangle")
    return ";".join(parts)


def main(argv):
    if len(argv) > 2 or argv[1:2] in (["-h"], ["--help"]):
        sys.exit(__doc__)
    to = pathlib.Path(argv[1]) if len(argv) == 2 else HERE / "wish.gif"
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", TAKE, "-filter_complex", filters(), "-loop", "0", to], check=True)
    print(f"{to}: {to.stat().st_size / 1e6:.1f} MB, {sum(map(pictures, SHOTS)) / FPS:.1f} s")


if __name__ == "__main__":
    main(sys.argv)
