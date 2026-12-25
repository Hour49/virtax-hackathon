# /// script
# requires-python = ">=3.11"
# dependencies = ["jsonschema==4.26.0"]
# ///
"""Writes what each line of lines.json needs: which apps, and which files each one has. run.sh starts it.

  uv run versions.py TO [LINE...]     into the folder TO: plan.json, and apps/NAME/ with the files that differ from the plain release.
                                      It prints which label has a new text in release 2, and who has signed that

With OLD_LABEL=1, release 2 and everything on it keeps the label "Deadline", so no check gets another text.

The versions are the stored ones of first test 2. Each wish on release 1 is its first build, and on release 2 the first answer of the AI, or
what git merged for wish 6. A line changes the release, the version or nothing (edits/). No model call.
"""
import json
import os
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "contracts"))

import rules

RUN = ROOT / "evidence/first-test-2/run"
FOLDERS = ("lib", "pages", "public")
STYLE = "public/app.css"
MANIFEST = "releases/release-2/release.json"
NEW_LABEL, OLD_LABEL = "Due date and time", "Deadline"
KEEPS_LABEL = bool(os.environ.get("OLD_LABEL"))
# Only for a release 2 without a signed entry. No file has this one.
MADE_UP = {"from": OLD_LABEL, "to": NEW_LABEL, "reviewed_by": "nobody", "reviewed_at": "2026-12-25T00:00:00Z"}


def read(path):
    return path.read_bytes().decode("utf-8")


def app(guest):
    root = ROOT / "guests" / guest
    return {f.relative_to(root).as_posix(): read(f) for folder in FOLDERS for f in sorted((root / folder).rglob("*")) if f.is_file()}


def change_of(wish, release):
    """The stored change that builds this wish on this release."""
    folder = RUN / f"wish-{wish:02}"
    answer = folder / "move/try-1/answer.txt"
    return read(answer if release == 2 and answer.exists() else folder / "build-1/change.txt")


def check_of(wish):
    """The frozen check. `None`: this wish has none."""
    file = RUN / f"wish-{wish:02}/build-1/check.json"
    if not file.exists():
        return None
    check = json.loads(read(file))
    return check if check["scenes"] else None


def author_of(wish):
    """Nobody wrote down who made the wish, only their role. So it is the first one with that role who isn't in the check, which is
    the harder case, or the first one of all if every one of them is in it."""
    role = re.search(rf"^## Wish {wish}: (\w+),", read(ROOT / "evidence/plans/wishes.md"), re.M)[1]
    school = json.loads(read(ROOT / "contracts/seed.json"))
    everyone = sorted(person["id"] for person in school["people"] if person["role"] == role)
    in_check = {scene["as"] for scene in (check_of(wish) or {"scenes": []})["scenes"]}
    return next((person for person in everyone if person not in in_check), everyone[0])


# The author has used the wish before the update, as in a real one. It is a record that the old version saves itself.
BEFORE = {2: ("assignment-5", {"done": [1]}), 9: ("put-away-messages", [4])}


def saved_before(wish):
    if wish not in BEFORE:
        return []
    key, value = BEFORE[wish]
    return [{"family": "family-steps", "person": author_of(wish), "key": key, "value": value}]


def as_check(scenes):
    """The names are those that the scenes use."""
    if KEEPS_LABEL:
        scenes = json.loads(json.dumps(scenes).replace(NEW_LABEL, OLD_LABEL))
    names = {"links": [], "headings": [], "labels": [], "records": []}
    kinds = {"link": "links", "heading": "headings", "label": "labels", "button": "labels"}

    def look(part):
        for key, value in part.items() if isinstance(part, dict) else enumerate(part) if isinstance(part, list) else ():
            if key in kinds and isinstance(value, str) and value not in names[kinds[key]]:
                names[kinds[key]].append(value)
            look(value)

    look(scenes)
    return {"version": 1, "names": names, "scenes": scenes}


def new_labels():
    """The entries for the labels that have a new text in release 2, and a sentence about whose they are. They are those of its manifest if the
    owner has signed each one. Else one is made up."""
    entries = json.loads(read(ROOT / MANIFEST)).get("label_renames", [])
    signed = bool(entries) and all(entry.get("reviewed_by") and entry.get("reviewed_at") for entry in entries)
    if signed and [(entry["from"], entry["to"]) for entry in entries] != [(OLD_LABEL, NEW_LABEL)]:
        its = ", ".join(f'"{entry["from"]}" is now "{entry["to"]}"' for entry in entries)
        sys.exit(f'{MANIFEST} says: {its}. But this run is made for one new label: "{OLD_LABEL}" is now "{NEW_LABEL}" '
                 "(OLD_LABEL and NEW_LABEL in evidence/faults/versions.py, and json_in in run/stage.rs). So nothing ran.")
    if KEEPS_LABEL:
        return [], "none"
    text = f"{OLD_LABEL} -> {NEW_LABEL}. "
    if signed:
        return entries, f"{text}Signed by {entries[0]['reviewed_by']} at {entries[0]['reviewed_at']}"
    return [MADE_UP], f"{text}Made up for this run, nobody has signed it"


def edited(files, name):
    return rules.apply_change(read(HERE / "edits" / name), files) if name else files


def main(to, wanted):
    label_renames, whose = new_labels()
    old, new = app("class-app"), app("class-app-v2")
    apps, plan = {"old": {}}, []

    def add(name, files, plain):
        if KEEPS_LABEL and plain is new:
            files = {path: text.replace(NEW_LABEL, OLD_LABEL) for path, text in files.items()}
        apps[name] = {path: text for path, text in files.items() if plain.get(path) != text}
        return name

    add("new", new, new)
    lines = [line for line in json.loads(read(HERE / "lines.json")) if not wanted or line["id"] in wanted]
    wishes = sorted({line["wish"] for line in lines})
    # Each wish without a fault comes first: a detector sees a fault only if it says something else here.
    for line in [{"id": f"W{wish:02}", "wish": wish} for wish in wishes] + lines:
        wish, name = line["wish"], line["id"].lower()
        release = edited(new, line.get("release"))
        version = edited(rules.apply_change(change_of(wish, 2), release), line.get("version"))
        if line.get("the_release_does_the_wish_itself"):
            release = version
        if line.get("ends_with_the_style_of_the_release"):
            version = version | {STYLE: version[STYLE] + "\n" + release[STYLE]}
        plan.append({
            "id": line["id"], "wish": wish, "check": check_of(wish), "author": author_of(wish), "right": f"w{wish:02}", "proof": line.get("proof"),
            "label_renames": label_renames, "saved_before": saved_before(wish),
            "only_the_right_one_passes": as_check(line["only_the_right_one_passes"]) if "only_the_right_one_passes" in line else None,
            "old": "old",
            "old_with_wish": add(f"old-{wish:02}", rules.apply_change(change_of(wish, 1), old), old),
            "new": add(f"{name}-release", release, new) if release != new else "new",
            "new_with_wish": add(name, version, new),
        })
    for name, files in apps.items():
        for path, text in files.items():
            file = to / "apps" / name / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(text.encode("utf-8"))
        (to / "apps" / name).mkdir(parents=True, exist_ok=True)
    (to / "plan.json").write_text(json.dumps(plan, ensure_ascii=False, indent=1), encoding="utf-8")
    print(whose)


if __name__ == "__main__":
    main(Path(sys.argv[1]), sys.argv[2:])
