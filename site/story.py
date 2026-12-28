#!/usr/bin/env python3
"""Makes src/story.json: what the page plays, taken from two stored runs on virtax. No number in it is typed by hand.

    site/story.py            writes src/story.json
    site/story.py --check    says whether the file is what the runs give, and writes nothing

The wish comes from one run and the update from another one, because these are the runs whose ledger says what each machine was for.
A place in the story is a line of the ledger's list of operations: an order, not a time. The runs' own files say that their times
are not for publishing. Exit code: 0 written or the same, 1 not the same, 2 a line that a rule needs is missing."""
import json
import re
import sqlite3
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
EVIDENCE = HERE.parent / "evidence"
WISH = EVIDENCE / "golden-1/results/golden-1-2026-12-25-065015"
UPDATE = EVIDENCE / "golden-2/results/golden-2-2026-12-25-072530"
OUT = HERE / "src/story.json"
# The names that our colours have in tokens.json, by the id of the person in the test school.
WHO = {"teacher-1": "mira", "parent-1": "iona", "parent-2": "cai", "pupil-3": "elia"}
# The five apps that are played side by side, in the order in which the update makes their worlds (docs/specs/05-update-tester.md).
FIVE = ("old", "old", "old+wish", "new", "new+wish")


class Missing(Exception):
    """A rule didn't find what it needs, so nothing is written."""


def one(text, pattern, what):
    found = re.findall(pattern, text, re.M)
    if len(found) != 1:
        raise Missing(f"{what}: wanted one line like /{pattern}/, found {len(found)}")
    return found[0]


def rows(path, query):
    base = sqlite3.connect(f"file:{path}?mode=ro&immutable=1", uri=True)
    try:
        return base.execute(query).fetchall()
    finally:
        base.close()


def head(text, what):
    """The run's own words about itself."""
    if one(text, r"^ended with: (\d+)$", f"{what}: its end") != "0":
        raise Missing(f"{what} has not passed")
    return {"date": one(text, r"^date:\s+(\S+)$", f"{what}: its date"), "virtax": one(text, r"^virtax:\s+vx (\d+\.\d+\.\d+)\b", f"{what}: virtax")}


def operations(ledger):
    """Each operation with the machines that it made and those that it removed."""
    machines, made = {}, {}
    for place, name, state, operation, rest in rows(ledger, "select place, id, state, operation, rest from machines order by place"):
        machines[name] = {"place": place, "state": state, **json.loads(rest)}
        made.setdefault(operation, []).append(name)
    listed = []
    for place, name, kind, state, rest in rows(ledger, "select place, id, kind, state, rest from operations order by place"):
        said = json.dumps(json.loads(rest).get("input"))
        removed = [] if kind != "fleet/remove" else [m for m in re.findall(r"mch_\w+", said) if m in machines]
        listed.append({"at": place, "kind": kind, "made": made.get(name, []), "removed": sorted(set(removed), key=lambda m: machines[m]["place"]),
                       "points": re.findall(r"pnt_\w+", said), "version": (re.findall(r'\{"Version": "([^"]+)"\}', said) or [None])[0], "steps": json.loads(rest).get("steps", [])})
    there = {m for op in listed for m in op["made"]}
    if there != set(machines):
        raise Missing(f"{len(set(machines) - there)} machines of the ledger were made by no operation")
    gone = {m for op in listed for m in op["removed"]}
    if gone != {m for m, machine in machines.items() if machine["state"] == "gone"} and ledger.name != "live.ledger":
        raise Missing("the machines that are gone aren't those that an operation removed")
    return machines, listed


def world_of(machine):
    return "live" if machine["world"] == "live" else machine["world"]["test"]


def app_of(machine):
    purpose = machine["purpose"]
    return None if purpose == "database" or "workspace" in purpose else purpose["app"]


def lives(machines, listed, whose, role):
    """One line for each machine: when it comes and goes, what it is, and for whom it works."""
    came = {m: op["at"] for op in listed for m in op["made"]}
    went = {m: op["at"] for op in listed for m in op["removed"]}
    worlds, lines = {}, []
    for name, machine in machines.items():
        world = world_of(machine)
        number = 0 if world == "live" else worlds.setdefault(world, len(worlds) + 1)
        purpose = machine["purpose"]
        what = "database" if purpose == "database" else "workspace" if "workspace" in purpose else "app"
        lines.append({"n": machine["place"], "what": what, "whose": whose[name], "role": role(name), "world": number,
                      "from": came[name], "to": went.get(name)})
    return lines


def the_wish():
    text = Path(f"{WISH}.txt").read_text(encoding="utf-8")
    wishes = json.loads(Path(f"{WISH}-wishes.json").read_text(encoding="utf-8"))
    kept = next((w for w in wishes if w["state"] == "accepted"), None)
    if kept is None or WHO.get(kept["author"]) is None:
        raise Missing("the run has no wish that somebody kept")
    machines, listed = operations(WISH / "live.ledger")
    ours = [op for op in listed if op["kind"] in ("build-wish", "try-wish")]
    if [op["kind"] for op in ours] != ["build-wish", "try-wish"] * 2:
        raise Missing("the run isn't two wishes that were each built and tried")
    build, trial, after = ours[0]["at"], ours[1]["at"], ours[2]["at"]
    colour = WHO[kept["author"]]
    whose = {name: "database" if m["world"] == "live" and m["purpose"] == "database" else
             "everyone" if (app_of(m) or {}).get("kind") == "everyone" else colour for name, m in machines.items()}
    inside = [op for op in listed if build < op["at"] < trial]
    worlds = [op["at"] for op in inside if op["kind"] == "fleet/world"]
    control = (WISH / "control.said").read_text(encoding="utf-8")
    runs = re.findall(rf"a test ran with the change wish={kept['id']} .*own=true steps=(\d+) passed=(\w+)", control)
    if len(runs) != 2 or {passed for _, passed in runs} != {"true"} or len({steps for steps, _ in runs}) != 1:
        raise Missing("the wish's own test didn't run twice with the change, or didn't pass both times")
    red = one(text, rf"^\s+the own test of {kept['author']}'s wish, without the change: red, and (.*)\. With it: true true$", "the test without the change")
    cards = next(json.loads(json.dumps(s["state"]["done"]["cards"]["shown"])) for s in ours[0]["steps"] if s["name"] == "cards")
    return {"run": WISH.name, **head(text, WISH.name), "who": colour, "sentence": kept["words"],
            "check_steps": int(runs[0][0]), "without": red, "link": kept["build"]["check"]["names"]["links"][0],
            "files": [change["file"] for change in kept["build"]["change"]], "cards": cards,
            "views": sum(map(int, one(text, rf"^\s+ok  while it is built: \S+ has the normal app, (\d+) times in the tab that is still open, and in (\d+) new ones\n    ok  {kept['author']} ", "who looked meanwhile"))),
            # Each of these lines is two pages: one in a new tab, and one in the tab that is still open.
            "views_before": 2 * len(re.findall(r"^    ok  before: \S+ has the normal app, in a new tab and in the one that is still open$", text, re.M)),
            "checks": int(one(text, r"^(\d+) checks, 0 failed, \d+ s$", "the checks of the script")),
            "places": {"asked": build, "without": worlds[:2], "with": worlds[2:4], "tried": trial, "end": after},
            "lines": [[op["at"], op["kind"].split("/")[-1], len(op["made"]) or len(op["removed"])] for op in listed
                      if op["at"] < after and (op["made"] or op["removed"] or op["kind"] == "fleet/publish")],
            # The second person's wish is another story. Its machines are left out here and counted below.
            "machines": [line for line in lives(machines, listed, whose, lambda name: None) if line["from"] < after],
            "machines_in_the_run": len(machines)}


def point_of(copy):
    return next(s["state"]["done"] for s in copy["steps"] if s["name"] == "take the point")


def tests_of(worlds, apps, published, five, live):
    """What each test world is for. The order of a round is in docs/specs/05-update-tester.md, "One round of tests"."""
    named, inside = [], {at for spans in five.values() for a, b in spans for at in range(a, b + 1)}
    done, last = 0, None
    for op in worlds:
        at, sides, on_live = op["at"], apps[op["at"]], live in op["points"]
        build = max((p for p in published if p < at), default=None)
        if build != last:
            done, last = 0, build
        if at in inside:
            name = "five"
        elif len(sides) == 2:
            name = "old version"
        elif sides == ("new",):
            name = "plain" if on_live else "without the wish" if done else "plain"
        elif sides == ("old+wish",) or (sides == ("new+wish",) and named and named[-1][1] == "records" and named[-1][0] == at - 1 and apps[at - 1] == ("old+wish",)):
            name = "records"
        elif sides == ("new+wish",):
            name = "owner, live copy" if on_live else ("own", "owner", "own again")[min(done, 2)]
            done += not on_live
        else:
            raise Missing(f"the world of line {at} is for no test that this script knows: {sides}")
        named.append([at, name])
    return named


def views_of(listed, begin, switch, versions, author, record):
    """Each page that a person of the page opened in the run, as [place, who, the release it was of]. The files say when, and our ledger
    only in which order, so both are tied together where a version's try begins, and a view stands between these places by its time."""
    files = {name: Path(f"{UPDATE}{name}").read_text(encoding="utf-8") for name in (".txt", "-owner.txt", "-steps.txt", "-pages.txt")}
    pressed = int(one(files["-owner.txt"], r"^(\d+) \S+ POST /updates/begin: ", "when the update began"))
    steps = [(int(line.split(" ", 2)[0]), line.split(" ", 2)[1], json.loads(line.split(" ", 2)[2])) for line in files["-steps.txt"].splitlines()]
    asks = int(one(files[".txt"], r"^ *(\d+) ms  Migrated asks-the-owner ", "when the owner was asked"))
    unanswered = [at for at, _, row in steps if not ((row["tries"]["last"].get("built") or {}).get("owner") if isinstance(row["tries"]["last"], dict) else None)]
    answered = min(at for at, _, row in steps if isinstance(row["tries"]["last"], dict) and (row["tries"]["last"].get("built") or {}).get("owner"))
    ready = pressed + asks - max(at for at in unanswered if at < answered)
    ties = [(pressed, begin)]
    for old in record["versions"]:
        starts = [at for at, name, row in steps if name == old and row["tries"]["last"] == "running"]
        builds = [op["at"] for op in listed if op["kind"] == "fleet/publish" and op["version"] in versions and author[op["version"]] == author[old] and op["at"] > begin]
        ties += [(ready + at, max(op["at"] for op in listed if op["at"] <= build and op["kind"] == "fleet/remove" and op["version"] is not None))
                 for at, build in zip(starts, builds, strict=True)]
    views = [(int(a), who, what) for a, _, who, _, what in (line.split(" ") for line in files["-pages.txt"].splitlines() if " page " in line)]
    first_new = min(at for at, _, what in views if what.startswith("new-"))
    ties = sorted([*ties, (first_new, switch + 1), (max(at for at, _, _ in views) + 1, listed[-1]["at"] + 0.99), (min(at for at, _, _ in views), begin - 2)])
    if [place for _, place in ties] != sorted(place for _, place in ties):
        raise Missing("the times of the run and the order of the ledger don't agree")
    placed = []
    for at, who, what in views:
        a, b = next((a, b) for a, b in zip(ties, ties[1:]) if a[0] <= at < b[0])
        placed.append([round(a[1] + (b[1] - a[1]) * (at - a[0]) / (b[0] - a[0]), 2), WHO.get(who, "everyone"), 2 if what.startswith("new-") else 1])
    return placed


def the_update():
    text = Path(f"{UPDATE}.txt").read_text(encoding="utf-8")
    machines, listed = operations(Path(f"{UPDATE}.ledger"))
    versions = {name: json.loads(rest) for name, rest in rows(Path(f"{UPDATE}.ledger"), "select id, rest from versions")}
    record = json.loads(rows(Path(f"{UPDATE}.ledger"), "select rest from updates")[0][0])
    if record["from"] != "release-1" or record["to"] != "release-2" or record["why_stopped"]:
        raise Missing("the update is not from release 1 to release 2, or it was stopped")
    author = {name: WHO[v["author"]] for name, v in versions.items()}
    # Which wish is being worked on: the version of the next one that is published, until the next one begins.
    working, current = {}, None
    published = [(op["at"], op["version"]) for op in listed if op["kind"] == "fleet/publish" and op["version"] in versions]
    for op in listed:
        coming = next((v for at, v in published if at >= op["at"]), None)
        if op["kind"] == "fleet/fork" and op["made"] and "workspace" in machines[op["made"][0]]["purpose"]:
            current = author[coming]
        working[op["at"]] = current
    operation = {m: op for op in listed for m in op["made"]}

    def side(name):
        app = app_of(machines[name])
        if app is None:
            return None
        if app["kind"] == "everyone":
            return "old" if app["release"] == "release-1" else "new"
        return "old+wish" if app["version"] in record["versions"] else "new+wish"

    whose = {}
    for name, machine in machines.items():
        app = app_of(machine)
        beside = [app_of(machines[m]) for m in operation[name]["made"]]
        named = [author[a["version"]] for a in beside if a and "version" in a]
        if machine["world"] == "live":
            whose[name] = "database" if app is None else author[app["version"]] if "version" in app else "everyone"
        else:
            whose[name] = named[0] if named else working[operation[name]["at"]] or "everyone"

    ops = {op["at"]: op for op in listed}
    worlds = [op for op in listed if op["kind"] == "fleet/world"]
    apps = [tuple(side(m) for m in op["made"] if side(m)) for op in worlds]
    five = {}
    for at in range(len(worlds) - 4):
        if tuple(a[0] for a in apps[at:at + 5]) == FIVE and all(len(a) == 1 for a in apps[at:at + 5]) \
                and worlds[at + 4]["at"] - worlds[at]["at"] == 4:
            five.setdefault(whose[worlds[at]["made"][0]], []).append([worlds[at]["at"], worlds[at + 4]["at"]])
    copy = next(op for op in listed if op["kind"] == "updates/copy")
    tests = tests_of(worlds, {op["at"]: a for op, a in zip(worlds, apps)}, [at for at, _ in published], five, point_of(copy))
    switch = next(op for op in listed if op["kind"] == "updates/switch")
    people = {}
    for old, was in record["versions"].items():
        last = was["tries"]["last"]["built"]
        came = "yes" == one(text, rf"^\s+ok  {old}: did it come along: wanted and got '(\w+)'$", f"{old}: did it come along")
        begins = [op["at"] for op in listed if op["kind"] == "fleet/publish" and op["version"] in versions
                  and author[op["version"]] == author[old] and op["at"] > copy["at"]]
        people[author[old]] = {
            "sentence": versions[old]["words"], "came": came, "how": last["how"] if came else "kept the old one",
            "tries": was["tries"]["number"], "failures": [f["check_failed"]["observed"]["status"] for f in was["failures"].values()],
            "stopped_at": [f["check_failed"]["observed"]["path"] for f in was["failures"].values()],
            "old_is": (was["old_version"] or {}).get("safety"), "asked_the_owner": last["found"].get("comparison") == "looks_different",
            "published": begins, "five": five.get(author[old], [])}
        # The owner's question, if this wish needed one, with who answered it and what they were shown.
        if last["found"].get("comparison") == "looks_different":
            yes = last["owner"]
            if not yes or not yes["is_fine"]:
                raise Missing(f"{old} looks different, came along, and nobody said yes")
            title, pairs = one(text, rf'^\s+{old}: asked "([^"]+)", (\d+) pairs of pages with content, said yes', f"the question about {old}")
            people[author[old]]["question"] = {"title": title, "pairs": int(pairs), "by": yes["by"], "also_unseen": yes["also_unseen"]}
    if set(people) != set(WHO.values()):
        raise Missing("the update isn't about the four people of the page")
    views = views_of(listed, copy["at"] - 1, switch["at"], versions, author, record)
    forks = [op for op in worlds if point_of(copy) in op["points"]]
    saves = one(text, r"^\s+ok  at the end: each of (\d+) answered saves is there once: wanted and got '0'$", "the saves")
    return {"run": UPDATE.name, **head(text, UPDATE.name), "people": people, "saves": int(saves),
            "checks": int(one(text, r"^(\d+) checks, 0 failed, \d+ s$", "the checks")),
            "views": views, "worlds": len(worlds), "worlds_of_the_live_data": len(forks),
            "saves_in_the_copy": int(one(text, r"^\s+a save during the copy waited \d+ ms at most, saved (\d+), given back 0, refused 0, unknown 0$", "the saves during the copy")),
            "saves_in_the_switch": int(one(text, r"^\s+a save during the switch waited \d+ ms at most, saved (\d+), given back 0, refused 0, unknown 0$", "the saves during the switch")),
            "places": {"begin": copy["at"] - 1, "copy": copy["at"], "new_app": [op["at"] for op in worlds[:4]], "switch": switch["at"],
                       "end": listed[-1]["at"]},
            "tests": tests, "copy_steps": [s["name"] for s in copy["steps"]], "switch_steps": [s["name"] for s in switch["steps"]],
            "lines": [[op["at"], op["kind"].split("/")[-1], len(op["made"]) or len(op["removed"])] for op in listed
                      if op["made"] or op["removed"] or op["kind"] in ("updates/copy", "updates/switch", "fleet/publish")],
            "machines": lives(machines, listed, whose, side), "removed": sum(len(op["removed"]) for op in ops.values())}


def main():
    try:
        made = json.dumps({"wish": the_wish(), "update": the_update()}, ensure_ascii=False, separators=(",", ":")) + "\n"
    except (Missing, OSError, KeyError, IndexError, StopIteration, sqlite3.Error) as error:
        print(f"story.py: nothing is written. {error!r}", file=sys.stderr)
        return 2
    if "--check" in sys.argv[1:]:
        same = OUT.exists() and OUT.read_text(encoding="utf-8") == made
        print("src/story.json is what the runs give" if same else "src/story.json is not what the runs give: run site/story.py")
        return 0 if same else 1
    OUT.write_text(made, encoding="utf-8")
    print(f"{OUT.relative_to(HERE.parent)}: {len(made)} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
