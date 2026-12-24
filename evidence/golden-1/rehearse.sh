#!/usr/bin/env bash
# The people of golden path 1 in real browsers, without virtax and without an AI: `control` with the fakes and the small
# app of the offline test (apps/control/tests/golden_1). About a minute, Chromium and Firefox side by side.
# It needs `npm ci --ignore-scripts` in evidence/browser. The pictures go to evidence/browser/scratch.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
[ $# = 0 ] || { echo "usage: $0" >&2; exit 2; }
cd "$ROOT"
cargo build -q --locked -p control --example golden-1-live
program=$(cargo metadata --format-version 1 --no-deps | jq -er .target_directory)/debug/examples/golden-1-live

in_one_browser() { # KIND
    local kind=$1 shots=$ROOT/evidence/browser/scratch/golden-1-$1 app line code=0
    mkdir -p "$shots"
    # Its input is ours, so it ends with us.
    local folder people from to stop
    folder=$(mktemp -d)
    mkfifo "$folder/stop" "$folder/app" "$folder/to" "$folder/from"
    "$program" rehearse 127.0.0.1:0 <"$folder/stop" >"$folder/app" &
    exec {stop}>"$folder/stop"
    read -r -t 60 app <"$folder/app"
    timeout 170 node "$HERE/people.js" "$app" "Let me write down the next step that I want to do." "$shots" "$kind" \
        <"$folder/to" >"$folder/from" &
    people=$!
    exec {to}>"$folder/to" {from}<"$folder/from"
    while IFS= read -r line <&"$from"; do
        echo "$kind: $line"
        case $line in
        "@ ready "*) echo '["Steps"]' >&"$to" ;;
        "@ "*) echo >&"$to" ;;
        esac
    done
    wait "$people" || code=$?
    exec {stop}>&-
    rm "$folder/stop" "$folder/app" "$folder/to" "$folder/from"
    rmdir "$folder"
    return "$code"
}
in_one_browser chromium 2>&1 &
first=$!
code=0
in_one_browser firefox 2>&1 || code=$?
wait "$first" || code=$?
[ "$code" = 0 ] && echo "the rehearsal went well in both browsers" || echo "FAILED"
exit "$code"
