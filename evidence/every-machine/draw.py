#!/usr/bin/env python3
"""Draws wide.svg and narrow.svg: every machine of the run that count.py counts, one line each.

    evidence/every-machine/draw.py [FOLDER]      without a folder: beside this script

A line begins at the event that made the machine and ends at the one that removed it. From left to right stand the events in
their order, and no times. The lines of those that are left go on a little after the last event. It draws nothing if count.py
finds that something doesn't fit."""
import sys
from pathlib import Path

import count

SAYS = {"the database": "the database", "everyone": "the new main app", "person": "one person's version"}
STYLE = """<style>
text{font:14px system-ui,sans-serif;fill:#1c1b19}
.gone{stroke:#6b665c}.left{stroke:#1f6b3a;stroke-width:3}.begin{stroke:#5b4630;stroke-dasharray:3 3}.to{stroke:#6b665c;fill:none}
@media (prefers-color-scheme:dark){text{fill:#ece8de}.gone{stroke:#a39d90}.left{stroke:#7fd49a}.begin{stroke:#a58a6a}.to{stroke:#a39d90}}
</style>"""


def label(name):
    return SAYS["everyone" if name.startswith("the app of everyone") else "person" if name.startswith("the version of") else name]


def picture(found, width, height, words):
    """`words`: how much of the width the three names get."""
    top, end, machines = 24, width - words, found.lives["machine"]

    def x(line):
        return round(2 + (end - 26) * line / found.lines, 1)

    # One that is left gets the room of four, because its line is thicker.
    room = [4 if life.removed is None else 1 for life in machines.values()]
    step = (height - top - 6) / sum(room)
    begin, gone, names = x(found.begin), [], []
    for row, (name, life) in enumerate(machines.items()):
        y = round(top + (sum(room[:row]) + room[row] / 2) * step, 1)
        if life.removed is None:
            names.append((x(life.made), y, label(found.names[name])))
        else:
            gone.append(f"M{x(life.made)} {y}H{max(x(life.removed), round(x(life.made) + 1, 1))}")
    lines = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" role="img">',
        "<title>Every machine of one run, one line each, in the order of virtax's events</title>",
        STYLE,
        f'<path class="begin" d="M{begin} {top - 6}V{height}"/><text x="{begin + 6}" y="14">Begin</text>',
        f'<path class="gone" stroke-width="{min(1.4, round(step * 0.75, 2))}" d="{"".join(gone)}"/>',
    ]
    # Names that would stand on each other move up, the last one first.
    places, below = [], height + 13
    for _, y, _ in reversed(names):
        below = min(y + 5, below - 18, height - 5)
        places.insert(0, below)
    for (start, y, words_), place in zip(names, places, strict=True):
        lines.append(f'<path class="left" d="M{start} {y}H{end}"/><path class="to" d="M{end + 2} {y}L{end + 14} {round(place - 5, 1)}"/>')
        lines.append(f'<text x="{end + 18}" y="{round(place, 1)}">{words_}</text>')
    return "\n".join([*lines, "</svg>", ""])


def pictures(run=count.RUN):
    count.numbers(run)  # an error if anything doesn't fit
    found = count.count(run)
    return {"wide.svg": picture(found, 1240, 200, 165), "narrow.svg": picture(found, 350, 280, 164)}


if __name__ == "__main__":
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent
    for name, drawn in pictures().items():
        Path(folder, name).write_text(drawn, encoding="utf-8")
