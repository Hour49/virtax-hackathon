#!/usr/bin/env bash
# picture.sh OUT: two pictures of page.html, which make.py stored: no-conflict.png for the front page, and film.png for the video
# (1920x1080, its lower 130 lines are empty, because the subtitles stand there). Both say "in a container" on them.
#
# It asks no server. It needs a Chromium that can run without a window: CHROME, or the newest one that Playwright keeps.
set -euo pipefail
[ $# = 1 ] || { echo "usage: $0 OUT, a folder that is not there yet" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd) out=$1
browser=${CHROME:-$(ls -d "$HOME"/.cache/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-linux64/chrome-headless-shell 2>/dev/null | sort -V | tail -1)}
[ -n "$browser" ] && [ -x "$browser" ] || { echo "picture: no Chromium: set CHROME" >&2; exit 2; }
mkdir "$out"
work=$(mktemp -d)
shot() { # NAME WIDTH HEIGHT SCALE PAGE_HEIGHT
    cat >"$work/$1.html" <<HTML
<!doctype html><meta charset="utf-8"><style>html,body{margin:0;background:#141412;overflow:hidden}iframe{display:block;border:0;width:$2px;height:$5px;background:#fff}
p{margin:0;padding:0 24px;height:36px;font:600 19px/36px "DejaVu Sans",sans-serif;color:#ece8de}</style>
<iframe src="file://$here/page.html" scrolling="no"></iframe><p>in a container, 24 December 2026</p>
HTML
    "$browser" --headless --no-sandbox --disable-gpu --hide-scrollbars --user-data-dir="$work/profile" --window-size="$2,$3" --force-device-scale-factor="$4" \
        --screenshot="$work/$1.png" "file://$work/$1.html" >"$work/said.txt" 2>&1 && [ -s "$work/$1.png" ] || { echo "picture: no $1: $(tail -2 "$work/said.txt")" >&2; exit 2; }
}
shot no-conflict 800 476 2 440
shot film 1280 720 1.5 597
mv "$work/no-conflict.png" "$work/film.png" "$out/"
echo "picture: no-conflict.png and film.png in $out"
