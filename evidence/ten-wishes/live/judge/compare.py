#!/usr/bin/env python3
"""Both judges' answers beside each other, from first/answers.json and second/answers.json: the counts that ../EXPECTED.md asks for, and where the two differ."""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import stored  # noqa: E402

LINES = {1: 5, 2: 4, 3: 5, 4: 5, 5: 4, 6: 5, 7: 4, 8: 5, 9: 5, 10: 3}


def checked(judge, wishes, came_out):
    """{wish: [right or not, for each line]}, or an error if an answer is missing or can't be."""
    got = {int(wish): lines for wish, lines in wishes.items()}
    if {wish: [line["line"] for line in lines] for wish, lines in got.items()} != {wish: list(range(1, count + 1)) for wish, count in LINES.items()}:
        raise ValueError(f"{judge} has not answered each of the 45 lines once, in their order")
    if any(not isinstance(line["right"], bool) for lines in got.values() for line in lines):
        raise ValueError(f"{judge} has an answer that is neither true nor false")
    right = {wish: [line["right"] for line in lines] for wish, lines in got.items()}
    for wish, lines in right.items():
        if any(lines) and wish not in came_out:
            raise ValueError(f"{judge} has a right line for wish {wish}, which was not built")
    return right


def says(judge, right, came_out):
    def lines(wishes):
        return f"{sum(sum(right[wish]) for wish in wishes)} of {sum(LINES[wish] for wish in wishes)} lines"

    whole = [wish for wish in LINES if all(right[wish])]
    late = [wish for wish in LINES if wish >= 4]
    return (f"{judge}: {lines(LINES)} right, {lines(sorted(came_out))} of the {len(came_out)} wishes that came out. {len(whole)} of 10 wishes right in every line "
            f"({', '.join(map(str, whole)) or 'none'}). Wishes 4 to 10: {lines(late)}, {len(set(whole) & set(late))} of 7 wishes")


def differ(first, second):
    word = {True: "right", False: "wrong"}
    return [f"wish {wish}, line {n}: {word[one]} / {word[other]}" for wish in LINES for n, (one, other) in enumerate(zip(first[wish], second[wish]), 1) if one != other]


if __name__ == "__main__":
    built = {wish for wish in LINES if stored.came_out(wish)}
    both = [checked(judge, json.loads((HERE / judge / "answers.json").read_text(encoding="utf-8"))["wishes"], built) for judge in ("first", "second")]
    for judge, right in zip(("first", "second"), both):
        print(says(judge, right, built))
    print("each wish, first / second:", ", ".join(f"{wish}: {sum(both[0][wish])} / {sum(both[1][wish])} of {LINES[wish]}" for wish in LINES))
    lines = differ(*both)
    print(f"they differ in {len(lines)} lines:", *lines, sep="\n  ")
