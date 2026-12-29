#!/usr/bin/env python3
"""The film draws the one tree and the one diagram with the website's own two files, so that both show one drawing.

  drawings.py FOLDER   reads FOLDER/one-tree.js and FOLDER/one-diagram.js and writes assets/one-tree.js and
                       assets/one-diagram.js

The website's files are modules (`export`). A scene of the film is loaded as a plain script, so each file becomes
one: its own names stay inside it, and what it exports is one object, window.ONE_TREE or window.ONE_DIAGRAM. Nothing
else is changed. Change the drawing in the website's file and run this again, never in assets/.
"""

import hashlib
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent.parent
FILES = {"one-tree.js": "ONE_TREE", "one-diagram.js": "ONE_DIAGRAM"}
EXPORTED = re.compile(r"^export\s+(const|function)\s+([A-Za-z_$][\w$]*)", re.M)


class Refused(Exception):
    pass


def plain(source, name, origin):
    """The module's text as a plain script that sets window[name] to what the module exports."""
    if re.search(r"^\s*import\b", source, re.M):
        raise Refused(f"{origin}: it imports another file, and the film has only this one")
    names = [found.group(2) for found in EXPORTED.finditer(source)]
    body = EXPORTED.sub(lambda found: f"{found.group(1)} {found.group(2)}", source)
    if re.search(r"^\s*export\b", body, re.M):
        raise Refused(f"{origin}: an export that is neither `export const` nor `export function`")
    if not names:
        raise Refused(f"{origin}: it exports nothing")
    mark = hashlib.sha256(source.encode("utf-8")).hexdigest()[:16]
    return (
        f"// Written by tools/drawings.py from {origin} (sha256 begins {mark}). Change that file, never this one.\n"
        f"window.{name} = (() => {{\n{body.rstrip()}\nreturn {{ {', '.join(names)} }};\n}})();\n"
    )


def main(argv):
    if len(argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    folder = pathlib.Path(argv[1])
    try:
        made = {}
        for file, name in FILES.items():
            made[file] = plain((folder / file).read_text(encoding="utf-8"), name, file)
    except (Refused, OSError) as why:
        print("drawings.py: " + str(why), file=sys.stderr)
        return 1
    for file, text in made.items():
        (HERE / "assets" / file).write_text(text, encoding="utf-8")
        print(f"assets/{file}: {text.splitlines()[0][3:]}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
