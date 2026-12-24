# /// script
# requires-python = ">=3.11"
# dependencies = ["jsonschema==4.26.0", "beautifulsoup4==4.14.3", "html5lib==1.1", "requests==2.32.5"]
# ///
"""uv run make.py OUT: what git alone makes of the wishes of first test 2, and Mira's page after such a merge.

Merges the change of each wish into release 2 with `git merge`, as evidence/first-test-2/ft2.py does. Each version that merged without
a conflict and has a check is started in a container, and its page is opened: once as git left it, and once with nothing changed but
the name of the renamed field (`deadline`, now `due_at`). OUT, a new folder, gets said.txt, and page.html with page.css: Mira's page.

It needs Docker and uv, and no virtax and no AI. It ends with 1 if a page doesn't answer as the stored test says."""
import json
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.dont_write_bytecode = True
sys.path[:0] = [str(ROOT / "evidence/first-test-2"), str(ROOT / "contracts")]

import requests

import ft2
import world

RUN = ROOT / "evidence/first-test-2/run"
OLD_NAME, NEW_NAME = "['deadline']", "['due_at']"
# Whose page the wish's own check opens first, and where the stored test says that it broke.
WHO = {1: "teacher-1", 3: "parent-2", 8: "teacher-1"}


def opened(release, files, who, path):
    """The page and its style sheet, as this person gets them."""
    with world.World(release, files) as url, requests.Session() as browser:
        browser.get(f"{url}/__dev/as/{who}", timeout=20)
        return browser.get(url + path, timeout=20), browser.get(url + "/app.css", timeout=20).text


def main(out):
    out.mkdir()
    lines, wrong = [], 0
    with tempfile.TemporaryDirectory(prefix="ft2-release-2-") as folder:
        # The scripts of that test look for the app of a release in guests/class-app only.
        Path(folder, "guests").mkdir()
        Path(folder, "guests/class-app").symlink_to(ROOT / "guests/class-app-v2")
        Path(folder, "contracts").symlink_to(ROOT / "contracts")
        old, new = world.Release(ROOT), world.Release(folder)
        for number in range(1, 11):
            check, change, _ = ft2.built(RUN, number)[0]
            files, conflicts = ft2.merged(old.files, ft2.applied(change, old.files), new.files)
            if conflicts:
                lines.append(f"wish {number}: conflict in {', '.join(conflicts)}")
                continue
            if not check["scenes"]:
                lines.append(f"wish {number}: no conflict. It changes only the looks and has no check, so nothing was opened")
                continue
            said = json.loads((RUN / f"wish-{number:02}/move/result.json").read_text(encoding="utf-8"))["merge"]["text"]
            path, status = re.search(r'"path": "([^"]+)",\s+"status": (\d+)', said).groups()
            page, style = opened(new, files, WHO[number], path)
            # Only in the files that the wish has changed.
            renamed = {name: text.replace(OLD_NAME, NEW_NAME) if new.files.get(name) != text else text for name, text in files.items()}
            again, _ = opened(new, renamed, WHO[number], path)
            wrong += (page.status_code, again.status_code) != (int(status), 200)
            lines.append(f"wish {number}: no conflict. {WHO[number]} opens {path}: {page.status_code} (stored: {status}). "
                         f"With {NEW_NAME} in place of {OLD_NAME} and nothing else changed: {again.status_code}")
            if number == 1:
                (out / "page.html").write_text(page.text.replace('href="/app.css', 'href="page.css'), encoding="utf-8")
                (out / "page.css").write_text(style, encoding="utf-8")
    (out / "said.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))
    return bool(wrong)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__.splitlines()[0])
    sys.exit(main(Path(sys.argv[1])))
