#!/usr/bin/env -S python3 -I
"""Where the pages of a run with 60 people wait (LOCK.md, "Where the rest of a press goes"):

evidence/team-app-many/pages.py RUN.jsonl POSTGRES.log --keep PAGES.jsonl   # reads the log, writes one line for each page
evidence/team-app-many/pages.py PAGES.jsonl [--saves WAITING.jsonl]        # counts those lines again, without the log

A press is one or two pages: the save, and the page that comes after it. `control` looks at the person before it lets a
page through to the app, and the first thing that a page asks for is who the person is. Between these two the page waits.
--saves is what waiting.py kept of the same run: it says how much of the time in which the pages ran they waited for the lock."""
import argparse
import json
import re
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median

LINE = re.compile(r"^(\d+\.\d+) (\d+) (LOG|DETAIL):  (.*)$")
DURATION = re.compile(r"duration: ([\d.]+) ms  (?:statement|execute [^:]*): (.*)$")
PERSON = re.compile(r"[Pp]arameters: \$1 = '([^']*)'")
LOOKS_AT_THE_PERSON = "SELECT person, version, epoch,"
SLACK = 3  # Milliseconds. Postgres logs whole ones, and two clocks are read.
TWICE = "comment, pressed twice"


def transactions(lines):
    """Those that looked at a person, by person: when they began and ended, and what they asked for."""
    open_, of, last = {}, defaultdict(list), {}
    for line in lines:
        found = LINE.match(line)
        if not found:
            continue
        at, process, level, said = float(found[1]) * 1000, found[2], found[3], found[4]
        now = open_.get(process)
        if level == "DETAIL":
            who = PERSON.search(said)
            if now and who and last.get(process, "").startswith(LOOKS_AT_THE_PERSON):
                now["person"] = who[1]
            continue
        one = DURATION.match(said)
        last[process] = one[2] if one else ""
        if not one:
            continue
        ms, sql = float(one[1]), one[2]
        if sql.startswith("BEGIN"):
            open_[process] = {"person": None, "begin": at - ms, "asks": []}
        elif now and sql.startswith(("COMMIT", "ROLLBACK")):
            now = open_.pop(process)
            if now["person"]:
                of[now["person"]].append(now | {"end": at})
        elif now:
            now["asks"].append(sql)
    for own in of.values():
        own.sort(key=lambda one: one["begin"])
    return of


def is_admission(one):
    return len(one["asks"]) == 1


def is_first(one):
    """me.get: the person's own row, before their teams."""
    tables = [found[1] for sql in one["asks"] if (found := re.search(r'FROM app\."(\w+)"', sql))]
    return tables[:1] == ["people"]


def pages(presses, of):
    """One line for each page of these presses. Of two presses at once nobody can say which question is whose, so they have no `last`."""
    all_, moments = [], defaultdict(list)
    for press in presses:
        moments[press["round"], press["kind"], press["person"], press["at"]].append(press)
    for number, ((round_, kind, person, at), own) in enumerate(sorted(moments.items())):
        until = at + max(press["ms"] for press in own) + SLACK
        inside = [one for one in of[person] if at - SLACK <= one["begin"] <= until]
        first = [one for one in inside if is_first(one)]
        admitted = [one for one in inside if is_admission(one)][:len(first)]
        if not first or len(admitted) != len(first):
            raise SystemExit(f"{person}, round {round_}, {kind}: {len(admitted)} admissions and {len(first)} pages")
        for i, (before, after) in enumerate(zip(admitted, first)):
            end = admitted[i + 1]["begin"] if i + 1 < len(first) else until
            asks = [one["end"] for one in inside if after["begin"] <= one["begin"] < end and not is_admission(one)]
            all_.append({"moment": number, "round": round_, "kind": kind, "app": own[0]["app"], "presses": len(own),
                         "ms": sum(press["ms"] for press in own) / len(own), "admitted": before["end"], "first": after["begin"],
                         "last": None if kind == TWICE else max(asks)})
    return all_


def most_at_once(all_):
    """How many pages of one app ran at the same time at most, by the round and kind of the moment."""
    of = defaultdict(list)
    for page in all_:
        if page["last"] is not None:
            of[page["round"], page["kind"]] += [(page["first"], 1), (page["last"], -1)]
    most = {}
    for moment, steps in of.items():
        now = most[moment] = 0
        for _, step in sorted(steps):
            now += step
            most[moment] = max(most[moment], now)
    return most


def table(all_):
    """For each kind and app: how many presses (two at once count as one), and the medians of the press, of its waits and of its pages."""
    of = defaultdict(lambda: defaultdict(list))
    for page in all_:
        of[page["kind"], page["app"]][page["moment"]].append(page)
    lines = []
    for (kind, app), moments in sorted(of.items()):
        ms = [own[0]["ms"] for own in moments.values()]
        waits = [sum(page["first"] - page["admitted"] for page in own) / own[0]["presses"] for own in moments.values()]
        runs = None if kind == TWICE else median(sum(page["last"] - page["first"] for page in own) for own in moments.values())
        lines.append((kind, app, len(moments), median(ms), median(waits), runs, sum(waits) / sum(ms)))
    return lines


def in_the_lock(all_, presses):
    """For each kind and app: how long its pages ran in all, and how much of that their saves waited for the lock."""
    ran, waited = defaultdict(float), defaultdict(float)
    for page in all_:
        if page["last"] is not None:
            ran[page["kind"], page["app"]] += page["last"] - page["first"]
    for press in presses:
        waited[press["kind"], press["app"]] += sum(save["waited"] for save in press["saves"])
    return {of: (ran[of], waited[of]) for of in sorted(ran)}


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("run")
    ask.add_argument("log", nargs="?")
    ask.add_argument("--keep")
    ask.add_argument("--saves")
    ask = ask.parse_args()
    all_ = [json.loads(line) for line in Path(ask.run).read_text(encoding="utf-8").splitlines()]
    if ask.log:
        with open(ask.log, encoding="utf-8", errors="replace") as log:
            all_ = pages([line for line in all_ if "status" in line], transactions(log))
    if ask.keep:
        Path(ask.keep).write_text("".join(json.dumps(page) + "\n" for page in all_), encoding="utf-8")
    print("medians                 app             presses    a press   before its pages   its pages run   part of the time before")
    for kind, app, count, ms, wait, runs, part in table(all_):
        print(f"{kind:23} {app:15} {count:7} {ms:7.0f} ms {wait:15.0f} ms {'-' if runs is None else f'{runs:.0f} ms':>15} {part:14.0%}")
    for app in sorted({page["app"] for page in all_}):
        own = [page for page in all_ if page["app"] == app]
        most = most_at_once(own)
        print(f"{app}: {len(own)} pages, {median(page['first'] - page['admitted'] for page in own):.0f} ms before one page, comments too; "
              f"at most {max(most.values())} ran at once in {len(most)} moments")
    if ask.saves:
        saves = [json.loads(line) for line in Path(ask.saves).read_text(encoding="utf-8").splitlines()]
        for (kind, app), (ran, waited) in in_the_lock(all_, saves).items():
            print(f"{kind}, {app}: its pages ran {ran:.0f} ms in all, and {waited:.0f} ms of that they waited for the lock ({waited / ran:.0%})")


if __name__ == "__main__":
    sys.exit(main())
