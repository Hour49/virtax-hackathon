#!/usr/bin/env bash
# The picture that a shared link to the page shows (og:image): the top of the page as it is after the update.
#
#     preview.sh OUT
#
# OUT is the folder that fill.py and pictures.sh filled: index.html and the eight pictures. OUT gets preview.png,
# 1200 by 630: what a browser of that size shows of index.html once "After the update" is pressed. Nothing is
# drawn for it, so it says what the page says. It refuses if the page is missing or a preview is there already.
#
# It needs a Chromium that can run without a window: CHROME, or the newest one that Playwright keeps.
set -euo pipefail
[ $# = 1 ] || { echo "usage: $0 OUT" >&2; exit 2; }
out=$(cd "$1" 2>/dev/null && pwd) || { echo "preview: no folder $1" >&2; exit 2; }
die() { echo "preview: $*" >&2; exit 2; }

[ -s "$out/index.html" ] || die "no page $out/index.html"
[ ! -e "$out/preview.png" ] || die "$out/preview.png is there already: nothing is replaced"
# The page has no script: which of the two is shown is the radio button that is checked. Both have to be found.
[ "$(grep -c ' id="before" checked>' "$out/index.html")" = 1 ] && [ "$(grep -c ' id="after">' "$out/index.html")" = 1 ] ||
    die "the page has not the two buttons \"Before the update\" (checked) and \"After the update\""
browser=${CHROME:-$(ls -d "$HOME"/.cache/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-linux64/chrome-headless-shell 2>/dev/null | sort -V | tail -1)}
[ -n "$browser" ] && [ -x "$browser" ] || die "no Chromium: set CHROME"

[ "$(grep -c '<head>' "$out/index.html")" = 1 ] || die "the page has not one <head>"
case $out in *[\|\&\"]*) die "the folder's name has a sign that this script can't write into the page: $out" ;; esac

# A folder of its own for the copy of the page and the browser's profile. It stays: this script removes nothing.
# The copy has the other button checked, and says where the page lies, because it names its pictures beside it.
work=$(mktemp -d)
sed -e 's| id="before" checked>| id="before">|' -e 's| id="after">| id="after" checked>|' -e "s|<head>|<head><base href=\"file://$out/\">|" "$out/index.html" >"$work/after.html"
"$browser" --headless --no-sandbox --disable-gpu --hide-scrollbars --user-data-dir="$work/profile" --window-size=1200,630 \
    --screenshot="$work/preview.png" "file://$work/after.html" >"$work/said.txt" 2>&1 || die "no picture: $(tail -2 "$work/said.txt")"
[ -s "$work/preview.png" ] || die "no picture: $(tail -2 "$work/said.txt")"
mv "$work/preview.png" "$out/preview.png"
echo "preview: $out/preview.png"
