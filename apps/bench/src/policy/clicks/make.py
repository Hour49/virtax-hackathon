#!/usr/bin/env python3
"""Writes the three invented click files next to it. Nobody clicked like this: every number is made up.

The same files come out every time. `make.py check` fails if a file is not what this program writes.
They were written before the rule was built, and they are not changed to make a rule look better.
"""

import json
import pathlib
import sys

HOUR, MINUTE = 3600, 60


def name(number):
    return f"p{number:02}"


def lonely():
    """One person: a look before school, one at noon, homework in the evening."""
    for begins, gaps in [
        (7 * HOUR + 50 * MINUTE, [25, 40]),
        (13 * HOUR + 10 * MINUTE, [30, 55, 20]),
        (19 * HOUR + 30 * MINUTE, [35, 90, 240, 700, 60]),
    ]:
        at = begins
        yield at, None, name(1)
        for gap in gaps:
            at += gap
            # Before the longest gap, a text is being written for ten minutes.
            yield at, at + 600 if gap == 240 else None, name(1)


def school_day():
    """24 pupils. Three of four lessons with a click every one to four minutes, and homework in the evening."""
    lessons = [8 * HOUR, 9 * HOUR, 10 * HOUR + 15 * MINUTE, 11 * HOUR + 15 * MINUTE]
    for pupil in range(1, 25):
        for number, begins in enumerate(lessons):
            if (pupil + number) % 4 == 0:
                continue
            at, step = begins + pupil * 7 % 90, 0
            while at < begins + 45 * MINUTE:
                yield at, None, name(pupil)
                step += 1
                at += 60 + (pupil * 37 + number * 53 + step * 71) % 180
        at = 16 * HOUR + pupil * 11 % 24 * 10 * MINUTE
        for step in range(5 + pupil % 4):
            writes = step == 2 and pupil % 3 == 0
            yield at, at + 8 * MINUTE if writes else None, name(pupil)
            at += (8 * MINUTE if writes else 0) + 90 + (pupil * 41 + step * 97) % 600


def rush():
    """40 people come within three minutes, click three times and leave."""
    for person in range(1, 41):
        at = 8 * HOUR + person * 47 % 180
        for step in range(3):
            yield at + step * 20, None, name(person)


FILES = {
    "lonely-user": (lonely, 24 * HOUR),
    "school-day": (school_day, 24 * HOUR),
    "rush": (rush, 10 * HOUR),
}


def text(make, ends):
    head = {"format": 1, "origin": "invented", "about": make.__doc__, "ends": ends}
    lines = [json.dumps(head)]
    for at, until, who in sorted(make(), key=lambda visit: (visit[0], visit[2])):
        held = {} if until is None else {"until": until}
        lines.append(json.dumps({"at": at, "who": who, **held}))
    return "\n".join(lines) + "\n"


def main():
    here = pathlib.Path(__file__).resolve().parent
    wrong = []
    for file, (make, ends) in FILES.items():
        path = here / f"{file}.jsonl"
        if sys.argv[1:] == ["check"]:
            if not path.exists() or path.read_text() != text(make, ends):
                wrong.append(path.name)
        else:
            path.write_text(text(make, ends))
    if wrong:
        sys.exit("not what make.py writes: " + ", ".join(wrong))


main()
