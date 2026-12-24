# /// script
# requires-python = ">=3.11"
# dependencies = ["jsonschema==4.26.0", "beautifulsoup4==4.14.3", "html5lib==1.1", "requests==2.32.5"]
# ///
"""The runs of the counted result again, with the product's own check runner. No model call.

  uv run product.py run --again build-1 | build-2 | cross | move --release2 <checkout> --runner <program>
  uv run product.py run                    compares what is stored, step by step. It needs no Docker

`runner/` has the program. The counted result stays as it is: this writes only to run/product-runner/.
Without --runner it is `stand_in.py` again, and --out keeps that apart: a control of this script itself.
"""
import argparse
import os
import sys
import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import ft2
import rules
import world

PARTS = ("build-1", "build-2", "cross", "move")


def stored(run):
    """Every folder of the counted result with two runs of a check. Wish 6 has no check, so its runs are empty."""
    return [path.parent for path in sorted(run.glob("wish-*/**/run-1.json")) if ft2.load(path)]


def part_of(name):
    return next(part for part in PARTS if Path(name).parts[1].startswith(part))


def what_ran(run, place, old, new):
    """(release, files of the app, check) of the runs in this folder. The files are None for the app without a wish."""
    wish, *kind = place.relative_to(run).parts
    build = "build-1" if kind[0] == "move" else kind[0].removeprefix("cross-")  # the first build is the one that was moved
    check = ft2.load(run / wish / build / "check.json")
    code = lambda path, release: ft2.applied(path.read_bytes().decode("utf-8"), release.files)
    match kind:
        case [_, "check", _]:
            return old, None, check
        case [_, "change", _]:
            return old, code(place / "answer.txt", old), check
        case [_]:
            return old, code(run / wish / ("build-2" if build == "build-1" else "build-1") / "change.txt", old), check
        case ["move", "without"]:
            return new, None, check
        case ["move", "merge"]:
            return new, ft2.merged(old.files, code(run / wish / "build-1/change.txt", old), new.files)[0], check
        case ["move", _]:
            return new, code(place / "answer.txt", new), check
    raise ValueError(f"no idea what ran in {place}")


def again(run, out, part, old, new):
    """Two runs for each stored pair. A check that the runner refuses gets a refused.json instead."""
    def one(place):
        release, files, check = what_ran(run, place, old, new)
        try:
            return len(ft2.two_runs(release, files, check, out / place.relative_to(run)))
        except ft2.Unusable as no:
            ft2.store(out / place.relative_to(run) / "refused.json", no.record)
            return 0
    places, started = [place for place in stored(run) if part_of(place.relative_to(run)) == part], time.monotonic()
    try:
        with ThreadPoolExecutor(2) as pool:
            steps = list(pool.map(one, places))
    finally:
        world.sweep(f"ft2={world.RUN}")
    print(f"{part}: {len(places)} repeated, twice each, {2 * sum(steps)} steps, {time.monotonic() - started:.0f} s")


def said(step):
    result, reason = ft2.verdict(step)
    return reason or result


def differences(then, now):
    """([(step, operation, what the first runner said, what the second one said)], [(step, operation, what their pages differ in)]).
    The second list has the steps that failed alike, but with another page in the failure document."""
    place = lambda step: (step["scene"], step["step"], step["operation"])
    if list(map(place, then)) != list(map(place, now)):
        raise ValueError("these are runs of two different checks")
    verdicts, pages = [], []
    for a, b in zip(then, now):
        name = f"{a['scene']}.{a['step']}"
        if said(a) != said(b):
            verdicts.append((name, a["operation"], said(a), said(b)))
        elif a["result"] == "failed" and (seen := [key for key, value in a["failure"]["observed"].items() if value != b["failure"]["observed"][key]]):
            pages.append((name, a["operation"], sorted(seen)))
    return verdicts, pages


def compare(run, out):
    pairs, steps, failed, missing, other, pages, refused = Counter(), 0, 0, 0, [], [], []
    for place in stored(run):
        name = place.relative_to(run).as_posix()
        mine = out / name
        if (mine / "refused.json").exists():
            refused.append((name, ft2.load(mine / "refused.json")["text"]))
            continue
        if not (mine / "run-1.json").exists():
            missing += 1
            continue
        then, now = ft2.load(place / "run-1.json"), ft2.load(mine / "run-1.json")
        for step in now:
            if step["result"] == "failed":
                rules.validate("failure", step["failure"])
        verdicts, shown = differences(then, now)
        pairs[part_of(name)] += 1
        steps, failed = steps + len(now), failed + sum(a["result"] == b["result"] == "failed" for a, b in zip(then, now))
        other += [(name, *found) for found in verdicts]
        pages += [(name, *found) for found in shown]
    parts = f" ({', '.join(f'{part}: {n}' for part, n in pairs.items())})" * bool(pairs)
    print(f"{sum(pairs.values())} pairs of runs with both runners{parts}, {steps} steps. Each pair agrees with itself.")
    print(f"Not repeated: {missing}")
    print(f"The check was refused: {len(refused)}", *(f"  {name}: {why}" for name, why in refused), sep="\n")
    print(f"Another result, or another reason: {len(other)} steps", *(f"  {name} {step}, {operation}: {a} -> {b}" for name, step, operation, a, b in other), sep="\n")
    print(f"Failed alike in {failed} steps. The page in the failure document differs in {len(pages)}: "
          + (", ".join(f"{'+'.join(keys)} {n}" for keys, n in Counter(tuple(keys) for *_, keys in pages).items()) or "none"))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("run", type=Path)
    parser.add_argument("--again", choices=PARTS)
    parser.add_argument("--release2", type=Path)
    parser.add_argument("--runner", help="the program, without spaces in its path")
    parser.add_argument("--out", type=Path, help="run/product-runner if not given")
    given = parser.parse_args()
    folder = given.out or given.run / "product-runner"
    if not given.again:
        sys.stdout.reconfigure(encoding="utf-8")
        sys.exit(compare(given.run, folder))
    if not given.release2 or not (given.runner or given.out):
        parser.error("--again needs --release2, and --runner or --out")
    if given.runner:
        os.environ["CHECK_RUNNER"] = given.runner
    again(given.run, folder, given.again, world.Release(ft2.ROOT), world.Release(given.release2))
