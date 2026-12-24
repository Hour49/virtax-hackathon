# /// script
# requires-python = ">=3.11"
# dependencies = ["jsonschema==4.26.0", "beautifulsoup4==4.14.3", "html5lib==1.1", "requests==2.32.5"]
# ///
"""The fourth wish (wish 11) on both releases, with the files that the product's own `apply` wrote: prove4.py <wish-4 folder> <ft2-runner>

For each of the two builds and each release: are the product's files the same as those of the contract's Python (`contracts/rules.py`) and,
on release 2, as those of `git merge`? Does the frozen check pass in two fresh worlds with them, and fail without the wish? Each check
runs with the test's own stand_in.py and with the product's runner. Nobody is asked. vx-story, 24 December 2026, not part of the product."""
import json
import os
import sys
from pathlib import Path

import ft2
import world

W, RUNNER = Path(sys.argv[1]), sys.argv[2]
old, new = world.Release(W / "tree"), world.Release(W / "tree2")
new.look()
rows = []
try:
    for build in (1, 2):
        folder = W / "run/wish-11" / f"build-{build}"
        check, change = ft2.load(folder / "check.json"), (folder / "change.txt").read_text(encoding="utf-8")
        for release, name in ((old, "release-1"), (new, "release-2")):
            wrote = W / "proof/product-apply" / f"build-{build}-{name}"
            product = dict(release.files)
            for file in sorted(f for f in wrote.rglob("*") if f.is_file()):
                product[file.relative_to(wrote).as_posix()] = file.read_bytes().decode("utf-8")
            row = {"build": build, "release": name, "files_changed": sorted(p for p in product if product[p] != release.files.get(p)),
                   "same_as_contract_python": product == ft2.applied(change, release.files)}
            if release is new:
                merged, conflicts = ft2.merged(old.files, ft2.applied(change, old.files), new.files)
                row |= {"git_conflicts": conflicts, "same_as_git_merge": product == merged}
            for runner, program in (("stand_in", None), ("product_runner", RUNNER)):
                os.environ.pop("CHECK_RUNNER", None)
                if program:
                    os.environ["CHECK_RUNNER"] = program
                place = W / "proof" / runner / f"build-{build}-{name}"
                for what, files in (("with_the_wish", product), ("without_it", release.files)):
                    try:
                        ft2.works(files, release, check, place / what)
                        outcome = "passes"
                    except ft2.Unusable as no:
                        outcome = "fails: " + no.record["code"]
                    steps = ft2.load(place / what / "run-1.json") if (place / what / "run-1.json").exists() else []
                    row[f"{runner}.{what}"] = outcome
                    row[f"{runner}.{what}.steps"] = {k: sum(s["result"] == k for s in steps) for k in ("passed", "failed", "not_reached")}
            rows.append(row)
            print(json.dumps(row), flush=True)
finally:
    world.sweep(f"ft2={world.RUN}")
ft2.store(W / "proof/result.json", rows)
