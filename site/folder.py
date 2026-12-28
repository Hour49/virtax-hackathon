#!/usr/bin/env python3
"""Puts the whole website together in a new folder. It publishes nothing.

    site/folder.py FOLDER          from a clean checkout, because the pages name their commit
    site/folder.py FOLDER --try    also with changes that are not committed

FOLDER must be new or empty. It gets the front page and 404.html (`npm run build`), /end-it/, /past-us/, /break-it and `_headers`.
The attacks and the planted faults are the runs that evidence/check-readme counts, so there the pages and the README never differ.
KILLS and GOLDEN are written here. /licences/ has the licence of each font, because it has to go along with every copy.
It needs `npm ci` in site/ and Rust with the target wasm32-wasip1. Then: FOLDER=... node check.mjs
Exit code: 0 the folder is complete, 2 something is missing or wrong, and then there is no folder."""
import argparse
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
KILLS = "evidence/copy-switch/results/live-switch-2026-12-24-231213.txt"
GOLDEN = "evidence/golden-3/results/golden-3-2026-12-24-054254.txt"
# That page has its style inside and no script, so it keeps the rule that it had.
BREAK_IT = "default-src 'none'; img-src 'self'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
NOINDEX = '<meta name="robots" content="noindex">'
ICON = '<link rel="icon" href="/favicon.svg" type="image/svg+xml">'
VIEWPORT = '<meta name="viewport" content="width=device-width, initial-scale=1">\n'


class Wrong(Exception):
    """There is no folder. The text says why."""


def run(*command, where=ROOT):
    made = subprocess.run([str(word) for word in command], cwd=where, capture_output=True, text=True)
    if made.returncode:
        raise Wrong(f"{command[0]} ended with {made.returncode}:\n{made.stdout[-1500:]}{made.stderr[-1500:]}")
    return made.stdout


def stored():
    """The two attack runs and the two runs with planted faults, as evidence/check-readme names them."""
    text = (ROOT / "evidence/check-readme").read_text(encoding="utf-8")
    attacks = re.findall(r'^    \("attacks", "(evidence/attacks/results/[^"]+\.json)"\),$', text, re.M)
    faults, before = (re.findall(rf'^{name} = "(evidence/faults/results/[^"]+)"$', text, re.M) for name in ("FAULTS", "FAULTS_BEFORE"))
    if (len(attacks), len(faults), len(before)) != (2, 1, 1):
        raise Wrong(f"evidence/check-readme names {len(attacks)} attack runs, {len(faults)} run with faults and {len(before)} before it, not 2, 1 and 1")
    return attacks, faults[0], before[0]


def headers(parts):
    """`_headers` of the whole site. Every other address takes the rule of the site away first, or both would hold."""
    whole = (HERE / "public/_headers").read_text(encoding="utf-8")
    ours = "".join(f"{address}\n  ! Content-Security-Policy\n  Content-Security-Policy: {BREAK_IT}\n" for address in ("/break-it", "/break-it.html"))
    return whole + ours + "".join((part / "_headers").read_text(encoding="utf-8") for part in parts)


def with_head(page):
    """No page is to be found by a search engine before the owner says so, and each has our icon."""
    text = page.read_text(encoding="utf-8")
    missing = [line + "\n" for mark, line in ((NOINDEX, NOINDEX), ('rel="icon"', ICON)) if mark not in text]
    if missing:
        if text.count(VIEWPORT) != 1:
            raise Wrong(f"{page.name} has no place for {missing}")
        page.write_text(text.replace(VIEWPORT, VIEWPORT + "".join(missing)), encoding="utf-8")


def licences(site):
    """The licence of each font, as a text that a browser shows."""
    fonts = HERE / "src/fonts"
    (site / "licences").mkdir()
    for font in sorted(fonts.glob("*.woff2")):
        name = font.name.split("-latin")[0]
        licence = fonts / f"{name}.LICENSE"
        if not licence.is_file():
            raise Wrong(f"{font.name} has no licence beside it")
        shutil.copyfile(licence, site / "licences" / f"{name}.txt")


def put_together(site, work):
    attacks, faults, before = stored()
    end, past = work / "end", work / "past"
    # Cargo takes one build after the other, so only what doesn't compile runs beside it.
    with ThreadPoolExecutor() as pool:
        front = pool.submit(run, "npm", "run", "build", "--", "--outDir", site, "--emptyOutDir", where=HERE)
        cards = pool.submit(run, "evidence/break-it/page", "--out", work / "break-it.html", "--golden", GOLDEN, "--attacks", attacks[0], "--attacks", attacks[1],
                            "--kills", KILLS, "--faults", faults, "--before", before)
        run("evidence/end-it/build", "--out", end, "--kills", KILLS)
        run("evidence/past-us/build", "--out", past, "--faults", faults, "--before", before)
        front.result(), cards.result()
    shutil.copytree(end / "end-it", site / "end-it")
    shutil.copytree(past / "past-us", site / "past-us")
    shutil.copyfile(work / "break-it.html", site / "break-it.html")
    licences(site)
    (site / "_headers").write_text(headers([end, past]), encoding="utf-8")
    for page in site.rglob("*.html"):
        with_head(page)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--try", action="store_true", dest="is_try")
    words = parser.parse_args()
    out = words.folder.absolute()
    try:
        if out.exists() and (not out.is_dir() or any(out.iterdir())):
            raise Wrong(f"{out} is not an empty folder")
        if not words.is_try and run("git", "status", "--short").strip():
            raise Wrong("something here is not committed, and each page would say so. With --try it is made all the same")
        out.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=out.parent, prefix=f".{out.name}-") as made:
            site = Path(made) / "site"
            put_together(site, Path(made))
            site.replace(out)
    except (Wrong, OSError) as error:
        print(f"site/folder.py: {error}", file=sys.stderr)
        return 2
    print(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
