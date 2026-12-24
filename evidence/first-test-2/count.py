"""The numbers of RESULT.md that `ft2.py summary` doesn't give. It needs only Python and changes nothing: python count.py run

It reads both judges' answers in run/judges/ and applies their rule again: a line is right only if every judge who looked says yes, and
"can't tell" is no yes. It stops if a judge.json says something else, or if an answer is anything but yes, no or can't tell.
"""
import json
import re
import sys
from collections import Counter
from pathlib import Path

VERSIONS = {"release-1": "## First version\n", "release-2": "## Second version\n"}
SHORT = {"yes": "y", "no": "n", "can't tell": "?", True: "y", False: "n"}


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def answers(text):
    """{release: ["yes", "no", ...]}, one answer for each "Done when" line, from the file of one judge."""
    found = {}
    for release, heading in VERSIONS.items():
        if heading in text:
            lines = re.findall(r"^(\d+)\. (?:(yes|no|can't tell)\b)?", text.split(heading, 1)[1].split("\n## ", 1)[0], re.M)
            if [number for number, _ in lines] != [str(n) for n in range(1, len(lines) + 1)] or not all(answer for _, answer in lines) or not lines:
                raise ValueError(f"{heading.strip()}: not one yes, no or can't tell for each line: {lines}")
            found[release] = [answer for _, answer in lines]
    return found


def right(first, second):
    return [set(line) == {"yes"} for line in (zip(first, second, strict=True) if second else zip(first))]


def judged(run):
    """{wish: {release: (answers of the first judge, of the second or None, which lines are right)}}"""
    wishes = {}
    for name in sorted(folder.name for folder in run.glob("wish-*")):
        again = run / f"judges/second/{name}-answers.md"  # the second judge didn't look at every wish
        first = answers((run / f"judges/first/{name}-answers.md").read_text(encoding="utf-8"))
        second = answers(again.read_text(encoding="utf-8")) if again.exists() else {}
        both = {release: (first[release], second.get(release), right(first[release], second.get(release))) for release in first}
        if load(run / name / "judge.json") != {release: lines for release, (_, _, lines) in both.items()}:
            raise ValueError(f"{name}: judge.json says something else than the judges")
        wishes[int(name[-2:])] = both
    return wishes


def main(run):
    wishes = judged(run)
    move = {n: load(run / f"wish-{n:02}/move/result.json") for n in wishes}
    check = {n: load(run / f"wish-{n:02}/build-1/check.json") for n in wishes}  # the first build is the one that was moved
    moved = [n for n in wishes if move[n]["moved_by"]]
    names = lambda numbers: ", ".join(map(str, numbers)) or "none"
    short = lambda values: "".join(SHORT[value] for value in values) if values else "-"

    print("The judges, one letter for each line: y yes, n no, ? can't tell. Every judge.json says the same as the last column.")
    print("wish  release  first  second  right")
    for n, releases in wishes.items():
        for release, (first, second, lines) in releases.items():
            print(f"{n:>4}  {release[-1]:>7}  {short(first):5}  {short(second):6}  {short(lines)}")
    each = [(n, release[-1], number, one, two) for n, releases in wishes.items() for release, (first, second, _) in releases.items()
            for number, (one, two) in enumerate(zip(first, second or first), 1)]
    print("They differ in:", "; ".join(f"wish {n}, line {line}, release {release}" for n, release, line, one, two in each if one != two))
    print("Can't tell:", "; ".join(f"wish {n}, line {line}, release {release}" for n, release, line, *both in each if "can't tell" in both))

    print("\nLines that are right")
    share = lambda numbers, release: [sum(sum(wishes[n][release][2]) for n in numbers), sum(len(wishes[n][release][2]) for n in numbers)]
    print("  on release 1, all wishes: {} of {}".format(*share(wishes, "release-1")))
    print("  on release 1, the {} moved ones: {} of {}".format(len(moved), *share(moved, "release-1")))
    print("  on release 2, the {} moved ones: {} of {}".format(len(moved), *share(moved, "release-2")))
    print("  moved wishes in which a line changed its answer:", names(n for n in moved if wishes[n]["release-1"][2] != wishes[n]["release-2"][2]))
    whole = {release: [n for n in wishes if release in wishes[n] and all(wishes[n][release][2])] for release in VERSIONS}
    print(f"  right in every line on release 1: wishes {names(whole['release-1'])}. Moved, and right in every line on release 2: {names(whole['release-2'])}")

    print("\nOur check against the judges")
    tested = [n for n in wishes if check[n]["scenes"]]
    for release, passed in (("release-1", tested), ("release-2", [n for n in tested if n in moved])):
        wrong = [n for n in passed if n not in whole[release]]
        print(f"  release {release[-1]}: the check passes for {len(passed)} wishes, and in {len(wrong)} of them a line is not right: {names(wrong)}")
    print(f"  the check fails on release 2 for {names(n for n in tested if n not in moved)}: not judged there, so nobody knows if it is right about them")

    print("\nThe move")
    clean = [n for n in wishes if not move[n]["conflicts"]]
    print(f"  merged by git without a conflict: {names(clean)}. Of these the check failed for: "
          + "; ".join(f"{n} (status {move[n]['merge']['failure']['observed']['status']})" for n in clean if n in tested and "failure" in move[n].get("merge", {})))
    fills = lambda step: any(field["label"] == "Deadline" for field in step.get("submit", {}).get("fields", []))
    failed = Counter()
    for n in wishes:
        for path in sorted((run / f"wish-{n:02}/move").glob("try-*/result.json")):
            if not (result := load(path))["usable"]:
                failure = result["failure"]
                step = check[n]["scenes"][failure["scene"] - 1]["steps"][failure["step"] - 1]
                failed[n, failure["operation"], failure["reason"], fills(step), "Deadline" in failure["observed"]["text"]] += 1
    print(f"  failed tries of the AI: {sum(failed.values())}. The first step that failed in each:")
    for (n, operation, reason, field, shown), times in failed.items():
        print(f"    wish {n}, {times} of them: {operation}, {reason}. It fills in \"Deadline\": {'yes' if field else 'no'}. The page says \"Deadline\": {'yes' if shown else 'no'}")
    print("  checks that fill in \"Deadline\" somewhere:", names(n for n in tested if any(fills(step) for scene in check[n]["scenes"] for step in scene["steps"])))

    cross = Counter(load(path)["verdict"] for path in run.glob("wish-*/cross-*/result.json"))
    print(f"\nEach build against the other's check, {sum(cross.values())} runs:", ", ".join(f"{verdict} {times}" for verdict, times in cross.most_common()))
    for path in sorted(run.glob("wish-*/cross-*/result.json")):
        if (result := load(path))["verdict"] != "passed":
            wish, mine = path.parents[1], path.parent.name.removeprefix("cross-")
            known = {build: {name for kind in ("links", "headings", "labels") for name in load(wish / build / "check.json")["names"][kind]} for build in ("build-1", "build-2")}
            here, there = known[mine], known["build-1" if mine == "build-2" else "build-2"]
            steps = Counter(step["result"] for step in load(path.with_name("run-1.json")))
            print(f"  {wish.name}, check of {mine}: {result['verdict']}. {steps['failed']} of {result['steps']} steps failed, {steps['not_reached']} skipped. "
                  f"Names only this check has: {names(sorted(here - there))}. Only the other has: {names(sorted(there - here))}")

    print("\nCalls")
    for part, places in (("build", "build-*/*/try-*"), ("move", "move/try-*")):
        calls = [load(path) for path in run.glob(f"wish-*/{places}/call.json")]
        usage = lambda *keys: sum(call["usage"].get(key, 0) for call in calls for key in keys)
        print(f"  {part}: {len(calls)} calls, {sum(c['duration_ms'] for c in calls) / 60000:.1f} minutes, "
              f"{usage('input_tokens', 'cache_creation_input_tokens', 'cache_read_input_tokens'):,} tokens in, {usage('output_tokens'):,} out, "
              f"${sum(c['total_cost_usd'] for c in calls):.2f} at list price")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    sys.stdout.reconfigure(encoding="utf-8")
    main(Path(sys.argv[1]))
