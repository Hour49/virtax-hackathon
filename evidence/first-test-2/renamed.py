# /// script
# requires-python = ">=3.11"
# dependencies = ["jsonschema==4.26.0", "beautifulsoup4==4.14.3", "html5lib==1.1", "requests==2.32.5"]
# ///
"""The second number: the stored answers for release 2, against the frozen checks with the renamed label put in. No model call.

  uv run renamed.py run --release2 <checkout>

EXTRA.md has the rule, which was written down before the first run. The counted result stays as it is: this writes only to run/renamed/.
It stops if two runs of one answer don't agree.
"""
import argparse
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import ft2
import world

OLD, NEW = "Deadline", "Due date and time"  # as release 2 declares it in its CHANGES.md


def with_new_label(check):
    """A copy that names a field by the new label wherever this one names it by exactly the old one, and in how many places that is."""
    places = 0

    def walk(value):
        nonlocal places
        if isinstance(value, list):
            return [walk(inner) for inner in value]
        if not isinstance(value, dict):
            return value
        if value.get("label") == OLD:
            places += 1
            value = value | {"label": NEW}
        return {key: walk(inner) for key, inner in value.items()}
    return walk(check), places


def jobs(run, release, applied=ft2.applied):
    """(wish, name, files of the app, check) for every wish whose check has the old label: first without the wish, then each stored answer."""
    for wish in sorted(run.glob("wish-*")):
        check, places = with_new_label(ft2.load(wish / "build-1/check.json"))  # the first build is the one that was moved
        if places:
            yield int(wish.name[-2:]), "without", None, check
            for answer in sorted(wish.glob("move/try-*/answer.txt")):
                yield int(wish.name[-2:]), answer.parent.name, applied(answer.read_bytes().decode("utf-8"), release), check


def told(results):
    """An answer passes only if no step fails."""
    first = next((r for r in results if r["result"] == "failed"), None)
    return f"fails at {first['scene']}.{first['step']}, {first['operation']}: {first['failure']['reason']}" if first else "passes"


def main(run, root):
    release, started, out = world.Release(root), time.monotonic(), run / "renamed"
    todo = list(jobs(run, release.files))

    def one(job):
        wish, name, files, check = job
        folder = out / f"wish-{wish:02}"
        ft2.store(folder / "check.json", check)
        return ft2.two_runs(release, files, check, folder / name)
    try:
        with ThreadPoolExecutor(2) as pool:
            done = list(pool.map(one, todo))
    finally:
        world.sweep(f"ft2={world.RUN}")

    print(f'The frozen checks with "{NEW}" for "{OLD}". Every line is two runs on fresh apps, and the two agreed.')
    first, proven = [], []
    for (wish, name, _, _), results in zip(todo, done, strict=True):
        before = ft2.load(run / f"wish-{wish:02}/move/{name}/run-1.json")
        skipped = [(r["scene"], r["step"]) for r in before if r["result"] == "not_reached"]
        reached = [r for r in results if (r["scene"], r["step"]) in skipped and r["result"] != "not_reached"]
        print(f"wish {wish:>2}, {name:<7}: {told(results)}. {len(results)} steps, {len(skipped)} skipped with the old label, {len(reached)} of these reached now")
        if name == "without" and ft2.proves(results):
            proven.append(wish)
        if name == "try-1" and told(results) == "passes":
            first.append(wish)
    names = lambda numbers: ", ".join(map(str, numbers)) or "none"
    print(f"The check fails without the wish, as it has to: {names(proven)}")
    print(f"The first answer passes: {names(first)}")
    print(f"{len(todo)} jobs, {2 * sum(map(len, done))} steps, {time.monotonic() - started:.0f} s", file=sys.stderr)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("run", type=Path)
    parser.add_argument("--release2", type=Path, required=True)
    given = parser.parse_args()
    main(given.run, given.release2)
