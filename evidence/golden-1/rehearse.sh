#!/usr/bin/env bash
# The people of golden path 1 in real browsers, without virtax and without an AI: `control` with the fakes and the small
# app of the offline test (apps/control/tests/golden_1). About a minute, Chromium, Firefox and a Chromium that is filmed
# (film.js) side by side. The filmed one has to make the same checks as the other Chromium.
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

starts() { # NAME, a browser or "filmed": the program and its people, in a folder of their own
    local shots=$ROOT/evidence/browser/scratch/golden-1-$1 film=''
    mkdir -p "$shots"
    work=$(mktemp -d)
    [ "$1" != filmed ] || film=$work/film
    . "$HERE/helpers.sh"
    trap ends EXIT
    start_program "$program" rehearse 127.0.0.1:0
    hears 60
    # More looks than the router keeps views. The "no" to the last wish is an answer that we wrote ourselves (golden_1/author.rs).
    # Of the page with the steps: nobody has saved one, and what the test of the wish saves stays in its own school.
    ROWS='{"there": ["nothing yet"], "never": ["Written by the test"]}' FILM=$film LOOKS=40 STOPPED=${STOPPED-$(<"$HERE/stopped.txt")} start_people 170 "$heard" "Let me write down the next step that I want to do." Home "$shots" "${1/filmed/chromium}"
}
ends() {
    local code=$?
    trap - EXIT
    stop_both
    [ "$code" = 0 ] || tail -n 6 "$work"/*.said || true
    rm -r "${work:?}"
    exit "$code"
}
# Without the numbers of looks, which are other ones each time.
checks_of() { sed -n '/^    ok  /{s/, [0-9]* times in the tab/, in the tab/;s/ in [0-9]* new ones/ in new ones/;p}' "$1"; } # FILE
is_on_film() {
    local first=$work/film/00001.jpg one
    for one in "Let me write down the next step that I want to do." "Your wish is ready to try" "Steps" "This is your app now"; do
        grep -qF "$one" "$work/film/text" || { echo "'$one' is not in the text of the film"; return; }
    done
    [[ $(file "$first") == *1920x1200* ]] || { echo "another size: $(file "$first")"; return; }
    [[ $(tail -n 1 "$work/film/times") == "end "* ]] || { echo "it has no end"; return; }
    [ ! -e "$work/film/trouble" ] || { cat "$work/film/trouble"; return; }
    echo yes
}
in_one_browser() ( # NAME
    starts "$1"
    : >"$said/$1"
    while IFS= read -r line <&"$from"; do
        echo "$1: $line"
        echo "$line" >>"$said/$1"
        case $line in
        "@ ready "*) look; marks_of "${line##* }" >&"$to" ;;
        "@ tried "*) look; [ "$(own_test "${line##* }")" = "true true" ] || die "$1: the wish's own test said '$(own_test "${line##* }")'"
            echo "$1:     ok  the wish's own test ran twice with this change, and passed both times"
            echo >&"$to" ;;
        "@ stopped "*) look; [ "$(of_wish "${line##* }" '"\(.state) \(.build)"')" = "not_built null" ] || die "$1: the ledger does not say that the wish was not built"
            why_stopped "$(of_wish "${line##* }" .id)" >&"$to" ;;
        "@ "*) echo >&"$to" ;;
        esac
    done
    # Said out loud, because whoever asks how this function ended switches `set -e` off in it.
    wait "$people" || die "$1: the people found something"
    people=''
    [ "$1" != filmed ] || [ "$(is_on_film)" = yes ] || die "filmed: $(is_on_film)"
    kill -TERM "$control"
    wait "$control" || die "$1: the program did not stop cleanly"
    control=''
)
browsers() { pgrep -fc -- "$work" || true; } # the programs of our browser that run
cut_off() (
    starts chromium
    IFS= read -r line <&"$from"
    echo "cut off: at '$line', with $(browsers) programs of the browser"
    [ "$(browsers)" -gt 0 ] || die "there is no browser to look for"
    stop_both
    [ -z "$killed" ] || die "a browser was still there after the stop"
    echo "cut off: none is left"
)
said=$(mktemp -d)
in_one_browser chromium 2>&1 &
first=$!
in_one_browser filmed 2>&1 &
second=$!
code=0
in_one_browser firefox 2>&1 || code=$?
wait "$first" || code=$?
wait "$second" || code=$?
if [ -s "$said/filmed" ] && diff <(checks_of "$said/chromium") <(checks_of "$said/filmed"); then
    echo "filmed: the same $(checks_of "$said/filmed" | wc -l) lines ok as without a film"
else
    echo "the filmed people made other checks"
    code=1
fi
rm "${said:?}/chromium" "${said:?}/firefox" "${said:?}/filmed" && rmdir "${said:?}"
cut_off 2>&1 || code=$?
[ "$code" = 0 ] && echo "the rehearsal went well in both browsers" || echo "FAILED"
exit "$code"
