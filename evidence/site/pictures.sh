#!/usr/bin/env bash
# The pictures of the page at the domain, from the pages that one live run of golden path 2 stored.
#
#     pictures.sh SHOWN OUT
#
# SHOWN is the folder that the run kept beside its result file (golden-2-<time>-shown/): for each person
# <person>-before.html and <person>-after.html, the page as it came through the router, and beside each the style
# sheet that this page asked for (<person>-before.css, <person>-after.css). OUT gets <person>-before.png and
# <person>-after.png, 520 by 700, for the four people of the page, and copies of what is stored: no-conflict.png, the two
# drawings of every machine and the tree of run 8. These are the names that index.template.html uses.
#
# Nothing here asks a server: each page is opened from a file, with its own style sheet beside it. It refuses if a
# file is missing or a picture is there already, and then it makes no picture at all. Run 10 of 24 December 2026 was
# the first that stored these files (README.md beside this file); test_pictures.py uses invented pages.
#
# It needs a Chromium that can run without a window: CHROME, or the newest one that Playwright keeps.
set -euo pipefail
[ $# = 2 ] || { echo "usage: $0 SHOWN OUT" >&2; exit 2; }
shown=$1 out=$2
PEOPLE="pupil-3 teacher-1 parent-2 teacher-2"
die() { echo "pictures: $*" >&2; exit 2; }

[ -d "$shown" ] || die "no folder $shown"
# These pictures of the page aren't of the run. They are stored, and only copied: the name on the page, and where it lies.
here=$(cd "$(dirname "$0")" && pwd)
declare -A stored=([no-conflict.png]=$here/no-conflict/no-conflict.png [machines-wide.svg]=$here/../every-machine/wide.svg [machines-narrow.svg]=$here/../every-machine/narrow.svg [tree.svg]=$here/../golden-2/tree/tree.svg)
for name in "${!stored[@]}"; do
    [ -s "${stored[$name]}" ] || die "no picture ${stored[$name]}"
    [ ! -e "$out/$name" ] || die "$out/$name is there already: nothing is replaced"
done
for person in $PEOPLE; do
    for when in before after; do
        for kind in html css; do
            [ -s "$shown/$person-$when.$kind" ] || die "the run stored no $person-$when.$kind in $shown"
        done
        [ ! -e "$out/$person-$when.png" ] || die "$out/$person-$when.png is there already: nothing is replaced"
        # The page names its style sheet by the address it had in the app. Here it lies beside the page.
        grep -q 'href="/app.css' "$shown/$person-$when.html" || die "$person-$when.html does not ask for /app.css, so its style sheet can't be put beside it"
    done
done
browser=${CHROME:-$(ls -d "$HOME"/.cache/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-linux64/chrome-headless-shell 2>/dev/null | sort -V | tail -1)}
[ -n "$browser" ] && [ -x "$browser" ] || die "no Chromium: set CHROME"

# A folder of its own for the copies and the browser's profile. It stays: this script removes nothing.
work=$(mktemp -d)
mkdir -p "$out"
for person in $PEOPLE; do
    for when in before after; do
        mkdir "$work/$person-$when"
        sed 's|href="/app\.css[^"]*"|href="app.css"|' "$shown/$person-$when.html" >"$work/$person-$when/index.html"
        cp "$shown/$person-$when.css" "$work/$person-$when/app.css"
        "$browser" --headless --no-sandbox --disable-gpu --hide-scrollbars --user-data-dir="$work/profile" --window-size=520,700 \
            --screenshot="$work/$person-$when.png" "file://$work/$person-$when/index.html" >"$work/said.txt" 2>&1 ||
            die "no picture of $person-$when: $(tail -2 "$work/said.txt")"
        [ -s "$work/$person-$when.png" ] || die "no picture of $person-$when: $(tail -2 "$work/said.txt")"
    done
done
# Only when all eight are there.
for person in $PEOPLE; do
    for when in before after; do mv "$work/$person-$when.png" "$out/$person-$when.png"; done
done
for name in "${!stored[@]}"; do cp "${stored[$name]}" "$out/$name"; done
echo "pictures: 8 in $out, from $shown, and no-conflict.png, machines-wide.svg, machines-narrow.svg and tree.svg"
