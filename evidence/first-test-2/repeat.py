# /// script
# requires-python = ">=3.11"
# dependencies = ["jsonschema==4.26.0", "beautifulsoup4==4.14.3", "html5lib==1.1", "requests==2.32.5"]
# ///
"""Runs what was run on release 1 again, without a model call, and compares every step with what is stored. It changes nothing there.

  uv run repeat.py run build-1 | build-2 | cross | checks

`checks` are the runs in which a check has to fail because the wish isn't there. Needed when a script changes after the build.
"""
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import ft2
import world


def jobs(run, part, old):
    """(name, files of the app, check, folder with the stored run-1.json and run-2.json)"""
    usable = lambda folder: next(p.parent for p in sorted(folder.glob("try-*/result.json")) if ft2.load(p)["usable"])
    code = lambda build: ft2.applied((build / "change.txt").read_text(encoding="utf-8"), old.files)
    for wish in sorted(run.glob("wish-*")):
        one, two = wish / "build-1", wish / "build-2"
        for build, other in ((one, two), (two, one)):
            check = ft2.load(build / "check.json")
            if part == build.name:
                yield f"{wish.name}/{part}", code(build), check, usable(build / "change")
            elif part == "cross" and check["scenes"]:
                yield f"{wish.name}/cross-{build.name}", code(other), check, wish / f"cross-{build.name}"
            elif part == "checks" and check["scenes"]:
                yield f"{wish.name}/{build.name}/check", None, check, usable(build / "check")


def main(run, part):
    old, started = world.Release(ft2.ROOT), time.monotonic()
    with tempfile.TemporaryDirectory(prefix="ft2-") as folder:
        def again(job):
            name, files, check, stored = job
            place = Path(folder, name)
            ft2.two_runs(old, files, check, place)
            now, then = ([ft2.load(at / f"run-{n}.json") for n in (1, 2)] for at in (place, stored))
            return name, sum(map(len, now)), now == then
        try:
            with ThreadPoolExecutor(2) as pool:
                results = list(pool.map(again, jobs(run, part, old)))
        finally:
            world.sweep(f"ft2={world.RUN}")
    other = [name for name, _, same in results if not same]
    print(f"{part}: {len(results)} repeated, twice each, {sum(n for _, n, _ in results)} steps, {time.monotonic() - started:.0f} s. "
          + (f"DIFFERENT: {other}" if other else "Every step the same as stored, with its text"))
    return bool(other or not results)


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[2] not in ("build-1", "build-2", "cross", "checks"):
        sys.exit(__doc__)
    sys.exit(main(Path(sys.argv[1]), sys.argv[2]))
