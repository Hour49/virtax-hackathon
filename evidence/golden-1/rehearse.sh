#!/usr/bin/env bash
# The people of golden path 1 in real browsers, without virtax and without an AI: `control` with the fakes and the small
# app of the offline test (apps/control/tests/golden_1). About a minute, Chromium and Firefox side by side.
# Afterwards the people are stopped in the middle, as after ctrl+c, and no browser may be left.
# It needs `npm ci --ignore-scripts` in evidence/browser. The pictures go to evidence/browser/scratch.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
. "$ROOT/infra/lib.sh"
[ $# = 0 ] || { echo "usage: $0" >&2; exit 2; }
cd "$ROOT"
cargo build -q --locked -p control --example golden-1-live
program=$(cargo metadata --format-version 1 --no-deps | jq -er .target_directory)/debug/examples/golden-1-live

starts() { # KIND: the program and its people, in a folder of their own
    local shots=$ROOT/evidence/browser/scratch/golden-1-$1
    mkdir -p "$shots"
    work=$(mktemp -d)
    . "$HERE/helpers.sh"
    trap ends EXIT
    start_program "$program" rehearse 127.0.0.1:0
    hears 60
    # What they start has REHEARSAL in its environment, so it can be found. More LOOKS than the router keeps views.
    LOOKS=40 REHEARSAL=$work start_people 170 "$heard" "Let me write down the next step that I want to do." Home "$shots" "$1"
}
ends() {
    local code=$?
    trap - EXIT
    stop_both
    [ "$code" = 0 ] || tail -n 6 "$work"/*.said || true
    rm -r "${work:?}"
    exit "$code"
}
in_one_browser() ( # KIND
    starts "$1"
    while IFS= read -r line <&"$from"; do
        echo "$1: $line"
        case $line in
        "@ ready "*) look; marks_of "${line##* }" >&"$to" ;;
        "@ "*) echo >&"$to" ;;
        esac
    done
    # Said out loud, because whoever asks how this function ended switches `set -e` off in it.
    wait "$people" || die "$1: the people found something"
    people=''
    kill -TERM "$control"
    wait "$control" || die "$1: the program did not stop cleanly"
    control=''
)
left() { grep -lsaF "REHEARSAL=$work" /proc/[0-9]*/environ | wc -l; }
cut_off() (
    starts chromium
    IFS= read -r line <&"$from"
    echo "cut off: at '$line' $(left) programs of the people are there"
    [ "$(left)" -gt 2 ] || die "there is no browser to look for"
    stop_both
    [ "$(left)" = 0 ] || die "$(left) of them are still there after the stop"
    echo "cut off: none is left"
)
in_one_browser chromium 2>&1 &
first=$!
code=0
in_one_browser firefox 2>&1 || code=$?
wait "$first" || code=$?
cut_off 2>&1 || code=$?
[ "$code" = 0 ] && echo "the rehearsal went well in both browsers" || echo "FAILED"
exit "$code"
