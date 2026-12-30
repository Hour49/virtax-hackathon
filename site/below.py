#!/usr/bin/env python3
"""Makes src/below.json: what the sections below the first screen show. No number in it is typed by hand.

    site/below.py            writes src/below.json
    site/below.py --check    says whether the file is what the stored results give, and writes nothing

The attacks are read by the program that made the page "Try to break it" (evidence/break-it/page), so both say the same.
Exit code: 0 written or the same, 1 not the same, 2 something that a rule needs is missing."""
import importlib.machinery
import importlib.util
import json
import re
import sqlite3
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
from story import EVIDENCE, Missing, one  # noqa: E402
import story  # noqa: E402

OUT = HERE / "src/below.json"
GOLDEN = EVIDENCE / "golden-3/results/golden-3-2026-12-24-054254.txt"
ATTACKS = [EVIDENCE / "attacks/results/live-2026-12-24-0625.json", EVIDENCE / "attacks/results/offline-2026-12-24-2246.json"]
KILL = EVIDENCE / "kill-switch/results/kill-switch-2026-12-28-194438.txt"


def their_page():
    path = str(EVIDENCE / "break-it/page")
    loader = importlib.machinery.SourceFileLoader("break_it_page", path)
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader("break_it_page", loader))
    sys.modules["break_it_page"] = module
    loader.exec_module(module)
    return module


def scenes():
    page = their_page()
    listed = []
    for path, group in [(GOLDEN, page.golden(GOLDEN)), *((path, page.attacks(path)) for path in ATTACKS)]:
        if group.wrong:
            raise Missing(f"{path.name} says that something is not as expected: {group.wrong[0]}")
        for card in group.cards:
            if card.state not in (page.STOPPED, page.STILL_WORKS, page.NOT_SHOWN):
                raise Missing(f"{path.name}: {card.words} is {card.state}")
            held = card.held.replace("STILL WORKS: we", "Still works. We").replace("NOT TRIED: virtax", "Not tried: virtax")
            listed.append({"words": card.words, "state": card.state, "held": held, "without": card.without,
                           "virtax": "on virtax" in group.recorded[0], "file": str(path.relative_to(EVIDENCE.parent))})
    return listed


def steps_then():
    """The steps of the switch that was killed on virtax, from the ledgers of its three kills. A later switch can have others."""
    found = []
    for when in ("pause", "before", "after"):
        path = KILL.with_name(f"{KILL.stem}-killed-{when}.ledger")
        ledger = sqlite3.connect(f"file:{path}?mode=ro&immutable=1", uri=True)
        try:
            found += [[step["name"] for step in json.loads(rest)["steps"]] for rest, in ledger.execute("SELECT rest FROM operations WHERE kind = 'updates/switch'")]
        finally:
            ledger.close()
    if not found or any(steps != found[0] for steps in found):
        raise Missing(f"the ledgers of the kills have no switch, or switches with other steps: {found}")
    return found[0]


def the_kill():
    text = KILL.read_text(encoding="utf-8")
    story.head(text, KILL.name)
    steps = json.loads(story.OUT.read_text(encoding="utf-8"))["update"]["switch_steps"]
    if steps.count("switch") != 1:
        raise Missing("the switch has no step with this name, or two")
    # The first kill was no wait in the database, so the run says its step in a line of its own.
    killed = [one(text, r'^ +the ledger was at "(.+): started"$', "the step of the first kill"), *re.findall(r"^    ok  the ledger was at this step: wanted and got '(.+): started'$", text, re.M)]
    ways = ("the pause", "going back", "going forward")
    saves = [int(one(text, rf"^    ok  after {way}: each of (\d+) answered saves is there once: wanted and got '0'$", f"the saves after {way}")) for way in ways]
    releases = [one(text, rf"^    ok  after {way}: the release, the gate and the columns: wanted and got '(release-\d) ", f"the release after {way}") for way in ways]
    if len(killed) != len(ways):
        raise Missing(f"the run has {len(killed)} kills with a step, not {len(ways)}: {killed}")
    if releases != ["release-1", "release-1", "release-2"]:
        raise Missing(f"after the kills the releases were {releases}")
    then = steps_then()
    if steps != then:
        raise Missing(f"the switch that was killed had other steps than the one on the page, or in another order: {then}")
    return {"steps": steps, "mark": steps.index("switch"), "killed": [steps.index(step) for step in killed], "saves": saves,
            "file": str(KILL.relative_to(EVIDENCE.parent))}


def against():
    """The numbers against us, each from the file that says it: how many of how many, and how many between."""
    def said(file, pattern):
        return one((EVIDENCE.parent / file).read_text(encoding="utf-8"), pattern, file)
    survived, tests = map(int, said("evidence/first-test-2/RESULT.md", r"^# First test 2: (\d+) of (\d+) wishes survived the update$"))
    stops, of, asks = map(int, said("evidence/faults/README.md", r"^\*\*19 of 20 faults .* The comparison stops (\d+) of (\d+) harmless changes by mistake, and asks a person about (\d+) more\.\*\*"))
    least, most, wishes = map(int, said("evidence/ten-wishes/README.md", r"and (\d+) or (\d+) of (\d+) wishes in\nevery line\.\*\*"))
    on_virtax = list(map(int, said("evidence/ten-wishes/live/README.md", r"and (\d+) or (\d+) of (\d+)\nwishes in every line\.\*\*")))
    return {"survived": [survived, tests], "harmless": [stops, asks, of], "rightOnVirtax": on_virtax, "right": [least, most, wishes]}


def main():
    try:
        made = json.dumps({"scenes": scenes(), "kill": the_kill(), "against": against()}, ensure_ascii=False, separators=(",", ":")) + "\n"
    except (Missing, OSError, KeyError, IndexError, ValueError) as error:
        print(f"below.py: nothing is written. {error!r}", file=sys.stderr)
        return 2
    if "--check" in sys.argv[1:]:
        same = OUT.exists() and OUT.read_text(encoding="utf-8") == made
        print("src/below.json is what the results give" if same else "src/below.json is not what the results give: run site/below.py")
        return 0 if same else 1
    OUT.write_text(made, encoding="utf-8")
    print(f"{OUT.relative_to(HERE.parent)}: {len(made)} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
