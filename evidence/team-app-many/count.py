#!/usr/bin/env -S python3 -I
"""Counts the raw files of the runs with 60 people again, without the program that made them:

evidence/team-app-many/count.py [FILE.jsonl ...]     # without a file: results/run-*.jsonl

For each run: the presses and their answers, how long they took, and from a file with the rows of the database also what
is lost, there more often than it should be, or typed by nobody. Exit code 1 if there is any."""
import json
import sys
from collections import Counter
from pathlib import Path
from statistics import median


def wrong(saves, there):
    """Three lists: lost, too many, unknown. 200 promises the row, 409 that it was not saved, anything else nothing."""
    told = {}
    for save in saves:
        for row in save["rows"]:
            # A tick of the same task is one record in all rounds. Two presses of a comment are one save, and one yes is enough.
            key = (0 if row.startswith("tick|") else save["round"], row)
            told[key] = max(told.get(key, 0), {200: 2, 409: 0}.get(save["status"], 1))
    promised, possible, found = Counter(), Counter(), Counter(there)
    for (_, row), what in told.items():
        promised[row] += what == 2
        possible[row] += what > 0
    lost = [row for row, count in promised.items() if found[row] < count]
    known = {row for _, row in told}
    return lost, [row for row in found if row in known and found[row] > possible[row]], [row for row in found if row not in known]


def main(names):
    bad = False
    for name in names or sorted((Path(__file__).parent / "results").glob("run-*.jsonl")):
        lines = [json.loads(line) for line in Path(name).read_text().splitlines()]
        saves = [line for line in lines if "status" in line]
        whole = lines[-1]
        print(f"{Path(name).name}: {whole['people']} people, {whole['versions']} versions, {whole['rounds']} rounds, {whole['pages_looked_at']} pages, "
              f"\"The app is starting\" {whole['app_is_starting']} times, {len(saves)} presses")
        for kind in sorted({save["kind"] for save in saves}):
            own = [save for save in saves if save["kind"] == kind]
            answers = ", ".join(f"{count} x {status}" for status, count in sorted(Counter(save["status"] for save in own).items()))
            print(f"  {kind}: {answers}; median {median(save['ms'] for save in own):.0f} ms, longest {max(save['ms'] for save in own)} ms")
        there = [line["rows_in_the_database"] for line in lines if "rows_in_the_database" in line]
        if not there:
            print("  the rows of the database are not in this file")
            continue
        lost, many, unknown = wrong(saves, there[0])
        bad = bad or bool(lost or many or unknown)
        print(f"  {len(there[0])} rows in the database: {len(lost)} lost, {len(many)} too many, {len(unknown)} that nobody typed")
    return int(bad)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
