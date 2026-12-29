"""Judges the bar of EXPECTED-PAIRS.md: python3 evidence/faults/pairs.py FILE

FILE is a result file of run.sh with all forty lines. It ends with 1 if one of the three conditions does not hold, or if the file can't show it.
"""
import json
import re
import sys

MOST_PAIRS = 20
WITH = "comparison_with_the_owners_journeys"
SHARED = ("nav", "style", "head", "footer")


def step_of(place):
    """The step that a place of the owner's page is about, as the raw file names it: ("check", 3)."""
    if found := re.match(r"journey (\S+), step (\d+)(,|$)", place):
        return found[1], int(found[2])
    if found := re.match(r"page (\d+) of the check ", place):
        return "check-pages", int(found[1])
    raise SystemExit(f"nobody knows this place: {place}")


def where(step):
    """As in the count before the change: the page without its query and the node, or only the shared part and its node."""
    place = step["verdict"]["place"]
    return place if place.startswith(SHARED) else f"{step['address'].split('?')[0]} {place}"


def is_asked(line):
    """The owner is asked only if nothing else has stopped the version."""
    checks = line["check_of_the_wish"] + line["checks_of_the_app"]
    return line[WITH]["overall"]["says"] == "asks" and all(run["passes"] for run in checks)


def groups(line):
    kept = line[WITH]["kept"]
    return {frozenset(map(step_of, [pair["place"], *pair["same_on"]])) for pair in kept["pairs"]}


def unseen(line):
    """The places that ask and are on no pair."""
    asks = {}
    for step in line[WITH]["not_the_same"]:
        journey, number, _ = step["step"].split(" ")
        asks[journey, int(number)] = where(step)
    shown = {asks[step_of(pair["place"])] for pair in line[WITH]["kept"]["pairs"]}
    return sorted(set(asks.values()) - shown)


def judge(result):
    lines = {line["id"]: line for line in result["lines"]}
    if len([name for name in lines if name[0] in "FH"]) != 40:
        raise SystemExit("this file has not all forty lines")
    asked = {name: line for name, line in lines.items() if is_asked(line)}
    hidden = {name: places for name, line in asked.items() if (places := unseen(line))}
    harmless = {name: len(line[WITH]["kept"]["pairs"]) for name, line in asked.items() if name[0] == "H"}
    if not {"F13", "W08"} <= asked.keys():
        raise SystemExit("F13 or the right version of its wish is not asked about, so the second condition can't be judged")
    if len(harmless) != 8:
        raise SystemExit(f"{len(harmless)} harmless changes are asked about and not 8, so the numbers can't be compared")
    return {
        f"no question has a place that is on no pair {hidden or ''}".strip(): not hidden,
        "the names of others (F13) don't fall into the groups of the right version": groups(lines["F13"]) != groups(lines["W08"]),
        f"the 8 harmless changes need at most {MOST_PAIRS} pairs together: {sum(harmless.values())} {harmless}": sum(harmless.values()) <= MOST_PAIRS,
    }


def main(file):
    with open(file, encoding="utf-8") as opened:
        said = judge(json.load(opened))
    for what, holds in said.items():
        print(f"{'holds' if holds else 'DOES NOT HOLD'}: {what}")
    return 0 if all(said.values()) else 1


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    sys.exit(main(sys.argv[1]))
