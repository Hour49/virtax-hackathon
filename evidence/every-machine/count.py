#!/usr/bin/env python3
"""How many machines did virtax make in one run, and are those that it left the ones in our ledger?

    evidence/every-machine/count.py [RUN]      RUN: the path of a stored run without .txt

It needs no virtax. It reads four stored files of the run: what `vx cluster events` said while it ran, our ledger at the end,
the run's own output, and when the owner pressed "Begin". What it can't tell is in README.md beside it.

Exit code: 0 if every count closes, 1 if one doesn't, 2 if a file is cut off or can't be read, so that nothing is counted."""
import json
import re
import sys
from datetime import datetime
from itertools import pairwise
from pathlib import Path
from typing import NamedTuple

RUN = Path(__file__).resolve().parents[1] / "golden-1/results/wish-update-2026-12-25-005217"
MADE = {"machine-created": "machine", "disk-created": "disk", "network-created": "network", "point-captured": "point"}
REMOVED = {"machine-removed": "machine", "disk-removed": "disk", "network-removed": "network", "point-removed": "point"}
READY = {"disk-ready": "disk", "point-ready": "point"}
KINDS = ("machine", "disk", "network", "point")
BEFORE = re.compile(r"has version \S+\. Machines, disks, networks, points: ([0-9]+) ([0-9]+) ([0-9]+) ([0-9]+)$", re.M)
AFTER = re.compile(r"^ +ok +rule 4: virtax has the machines, .*: wanted and got '([0-9]+) ([0-9]+) ([0-9]+) ([0-9]+)'$", re.M)
BEGIN = re.compile(r"^([0-9]+) \S+ POST /updates/begin: ", re.M)


class CantRead(Exception):
    """Nothing is counted then."""


class DoesNotFit(Exception):
    """The events, our ledger and the run's own lists don't agree."""


class Numbers(NamedTuple):
    made: int
    before_begin: int
    after_begin: int
    most_running: int
    removed: int
    left: int
    names: tuple  # what the ledger calls those that are left, in the order in which they were made
    points: int
    points_of_the_database: int


class Life(NamedTuple):
    """One thing. The numbers are lines of the file with the events, from 0."""
    made: int
    removed: int | None


class Count(NamedTuple):
    lines: int
    skipped: int
    begin: int  # the first line after "Begin"
    lives: dict  # of each kind, by id, in the order in which they were made
    point_of: dict  # the machine of each point
    names: dict  # what the ledger calls each machine that is left
    most: int  # running at once
    wrong: list


def text(path):
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as error:
        raise CantRead(f"{path.name}: {error}") from error


def one(pattern, path, what):
    found = pattern.findall(text(path))
    if len(found) != 1:
        raise CantRead(f"{path.name}: {what} is there {len(found)} times, not once")
    return found[0]


def events_of(path):
    said = text(path)
    if not said.endswith("\n"):
        raise CantRead(f"{path.name} is cut off: its last line has no end")
    events = []
    for number, line in enumerate(said.splitlines(), 1):
        try:
            event = json.loads(line)
            event["ms"] = int(datetime.fromisoformat(event["time"][:23] + "+00:00").timestamp() * 1000)
            known = event["what"] in {*MADE, *REMOVED, *READY, "machine-phase", "changed"}
            if not known or type(event["at"]) is not int:
                raise ValueError(f"an event that this script doesn't know: {event['what']}")
        except (ValueError, KeyError, TypeError) as error:
            raise CantRead(f"{path.name}, line {number}: {error!r}") from error
        events.append(event)
    return events


def left(lives, line=None):
    """The ids that are there before this line, or at the end."""
    end = float("inf") if line is None else line
    return {name for name, life in lives.items() if life.made < end and (life.removed is None or life.removed >= end)}


def name_of(machine):
    purpose = machine["purpose"]
    if purpose == "database":
        return "the database"
    app = purpose["app"]
    return f"the app of everyone, {app['release']}" if app["kind"] == "everyone" else f"the version of {app['person']}"


def count(run):
    run = Path(run)
    events = events_of(Path(run, "events.json"))
    try:
        machines = json.loads(text(Path(f"{run}-ledger.json")))["machines"]
        names = {machine["id"]: name_of(machine) for machine in machines}
        of_ledger = {"machine": set(names), "disk": {m["disk"] for m in machines}, "network": {m["network"] for m in machines}}
    except (ValueError, KeyError, TypeError) as error:
        raise CantRead(f"{run.name}-ledger.json: {error!r}") from error
    output = Path(f"{run}.txt")
    listed = {"at \"Begin\"": one(BEFORE, output, "the count before the update"), "at the end": one(AFTER, output, "the count at the end")}
    pressed = int(one(BEGIN, Path(run, "owner.said"), '"Begin"'))
    begin = next((line for line, event in enumerate(events) if event["ms"] >= pressed), len(events))

    lives, point_of, wrong = {kind: {} for kind in KINDS}, {}, []
    running, most, phases, with_point, last = set(), 0, {}, {}, None
    for line, event in enumerate(events):
        what, at = event["what"], event["at"]
        if last is not None and at < last:
            wrong.append(f"line {line + 1}: number {at} comes after {last}")
        last = at
        if what in MADE:
            kind, name = MADE[what], event[MADE[what]]
            if name in lives[kind]:
                wrong.append(f"line {line + 1}: {name} is made a second time")
            lives[kind][name] = Life(line, None)
            if kind == "point":
                point_of[name] = event["of"]
            # virtax makes the disk of a point in the same step, so both have one number.
            with_point.setdefault(at, {}).setdefault(kind, []).append(name)
        elif what in REMOVED or what in READY or what == "machine-phase":
            kind = "machine" if what == "machine-phase" else (REMOVED.get(what) or READY[what])
            name = event[kind]
            life = lives[kind].get(name)
            if life is None or life.removed is not None:
                wrong.append(f"line {line + 1}: {what} of {name}, which isn't there")
            elif what in REMOVED:
                lives[kind][name] = life._replace(removed=line)
        if what == "machine-phase":
            before = phases.get(event["machine"], "stopped")
            if event["from"] != before:
                wrong.append(f"line {line + 1}: {event['machine']} was {before}, and now it comes from {event['from']}")
            phases[event["machine"]] = event["to"]
            (running.add if event["to"] == "running" else running.discard)(event["machine"])
            most = max(most, len(running))
        if what == "machine-removed" and event["machine"] in running:
            wrong.append(f"line {line + 1}: {event['machine']} is removed while it runs")

    pairs = {}
    for at, made in with_point.items():
        points, disks = made.get("point", []), made.get("disk", [])
        if points and max(len(points), len(disks)) > 1:
            raise CantRead(f"events.json: number {at} has {len(points)} points and {len(disks)} disks, so nobody can say which disk is a point's")
        pairs |= {point: disks[0] if disks else None for point in points}
    of_points = set(pairs.values())
    for point, disk in pairs.items():
        if disk is None or (point in left(lives["point"])) != (disk in left(lives["disk"])):
            wrong.append(f"{point} and its disk {disk} weren't made and removed together")
    disks = len(set(lives["disk"]) - of_points)
    if disks != len(lives["machine"]):
        wrong.append(f"{len(lives['machine'])} machines were made and {disks} disks for them. Each machine of ours has one")
    for name in sorted(set(lives["machine"]) - set(phases)):
        wrong.append(f"{name} was made, and nothing says that it ever ran")
    if left(lives["machine"]) != running:
        wrong.append(f"at the end {len(left(lives['machine']))} machines are there, and {len(running)} run")
    for kind, ours in of_ledger.items():
        there = left(lives[kind]) - of_points
        wrong += [f"{name}: virtax still has this {kind}, and our ledger doesn't" for name in sorted(there - ours)]
        wrong += [f"{name}: our ledger has this {kind}, and virtax made none or removed it" for name in sorted(ours - there)]
    # An update begins with a point of the live database, and no machine is made between the click and that point. This needs
    # no clock, and the click has the time of another one than the events.
    first = min((lives["point"][point].made for point, of in point_of.items() if names.get(of) == "the database"), default=None)
    if first is None:
        wrong.append("there is no point of the live database, so no update began")
    elif sum(life.made < first for life in lives["machine"].values()) != sum(life.made < begin for life in lives["machine"].values()):
        wrong.append(f"machines were made between \"Begin\", line {begin + 1}, and the first point of the live database, line {first + 1}")
    # virtax's own lists, which the run asked for at these two moments. They don't come from the events.
    for when, line in (("at \"Begin\"", begin), ("at the end", None)):
        there = tuple(len(left(lives[kind], line) - of_points) for kind in KINDS)
        if there != tuple(map(int, listed[when])):
            wrong.append(f"{when} the events leave {there} machines, disks, networks and points, and virtax's lists had {' '.join(listed[when])}")
    skipped = sum(after["at"] - before["at"] > 1 for before, after in pairwise(events))
    return Count(len(events), skipped, begin, lives, point_of, names, most, wrong)


def in_numbers(found):
    machines, there = found.lives["machine"], left(found.lives["machine"])
    before = sum(life.made < found.begin for life in machines.values())
    names = tuple(found.names.get(name, name) for name in machines if name in there)
    of_database = sum(found.names.get(machine) == "the database" for machine in found.point_of.values())
    return Numbers(len(machines), before, len(machines) - before, found.most, len(machines) - len(there), len(there), names,
                   len(found.point_of), of_database)


def numbers(run=RUN):
    """For a page that shows them. An error if anything doesn't fit, so that nobody shows them then."""
    found = count(run)
    if found.wrong:
        raise DoesNotFit("; ".join(found.wrong))
    return in_numbers(found)


def main(arguments):
    run = Path(arguments[0]) if arguments else RUN
    try:
        found = count(run)
    except CantRead as error:
        print(f"nothing is counted. {error}")
        return 2
    n = in_numbers(found)
    print(f"{run.name}: {found.lines} lines of virtax's events")
    print(f"made      {n.made} machines, {n.before_begin} before \"Begin\" and {n.after_begin} after it, at most {n.most_running} running at once")
    print(f"removed   {n.removed}")
    print(f"left      {n.left}: {'; '.join(n.names)}")
    for kind in KINDS[1:]:
        lives = found.lives[kind]
        print(f"{kind + 's':9} {len(lives)} made, {len(lives) - len(left(lives))} removed, {len(left(lives))} left")
    print(f"          {n.points_of_the_database} of the points are of the live database")
    print(f"numbers   skipped in {found.skipped} places, see README.md")
    for line in found.wrong:
        print(f"WRONG {line}")
    print("every count closes" if not found.wrong else f"{len(found.wrong)} things don't fit")
    return 1 if found.wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
