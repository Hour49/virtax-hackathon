#!/usr/bin/env bash
# Films the page "Try to break it" as it is online, for the film's shot at 2:02: one take, no cut, nothing typed.
#
#     STAGE=FOLDER demo/record/break-it-take.sh [ADDRESS]
#
# One browser with its address bar, at 150 %. A script turns the wheel and moves the pointer. Each move has its moment,
# counted in seconds from the film's begin and not from the move before it, so a slow computer shifts none of them:
#
#      0     the top of the page: the headline and the counts
#      7     7 turns of the wheel down, one every quarter of a second: the card "Use a pass after its page has ended"
#      9.6   the pointer goes to that card's switch
#     10.5   it presses the switch: "Works without the end of its page"
#     12.75  17 turns down, the last at 16.75: the red card "Flood it from two hostile machines"
#     22.5   the take ends. The shot has 21 s, and the rest is for the cut's end
#
# The moments follow the words that are spoken over the shot (docs/DEMO.md, row 2:02).
#
# The script can't see the page. The turns and the switch's place (1320/553) were measured on the page of
# 25 December 2026 (31 scenes, three cards in a row, one turn is 180 lines). A page with other cards needs them measured
# again, and every take has to be looked at: pictures at 2, 11 and 18 s show the counts, the pressed switch and the red card.
#
# The film is run.*/takes/try-to-break-it.mp4 in STAGE. Its .txt names this script and its sha256, the address, and the
# sha256 of the page as curl got it right before the take. Without the page nothing starts.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
: "${STAGE:?a folder outside the repository}"
PAGE=${1:-https://wishtree.bogdantruta.com/break-it}
NAME=try-to-break-it
LOAD_SECONDS=${LOAD_SECONDS:-4} # for the browser to show the page, before the film
STAGE_ARGUMENTS=$PAGE
. "$HERE/lib.sh"

moves=''
ends() { # [CODE]: the exit code after a signal
    local code=${1:-$?}
    # Only in the script's own shell. The moves are a shell of their own, and one that is ended in its first moment
    # still has these traps (bash takes them off a moment after it forks): it would take the stage down a second time.
    [ "$BASHPID" = "$$" ] || exit "$code"
    # A second ctrl+c, or a TERM after it, would end this in its middle.
    trap '' HUP INT TERM
    trap - EXIT
    # The moves first: a pointer that goes on after the film presses what nobody films.
    [ -z "$moves" ] || kill "$moves" 2>/dev/null || true
    stage_down
    exit "$code"
}
trap ends EXIT
# Not `exit 130`: a second ctrl+c just after the first would end it without a cleanup.
trap 'ends 130' INT
trap 'ends 143' TERM
trap 'ends 129' HUP

# Whether this script still runs, asked by a shell that it started. A kill of such a shell in its first moment can be lost, so each of them has to
# notice the end by itself. `kill -0 $$` says yes to a zombie too, and a script stays one for as long as nobody has asked how it ended.
runs() { local pid name state rest; read -r pid name state rest <"/proc/$$/stat" && [ "$state" != Z ]; } 2>/dev/null

clock() { NOW=$((${EPOCHREALTIME/[.,]/} / 1000)); } # in thousandths of a second
at() { # THOUSANDTHS after the film's begin: waits for that moment. A moment that has passed is not waited for
    local left rest
    clock
    left=$((BEGAN + $1 - NOW))
    [ "$left" -gt 0 ] || return 0
    printf -v rest '%d.%03d' "$((left / 1000))" "$((left % 1000))"
    sleep "$rest"
}
wheel() { # FIRST TURNS: one turn down every 250 thousandths, the first at FIRST
    local n
    for ((n = 0; n < $2; n++)); do
        at "$(($1 + n * 250))"
        DISPLAY=$SCREEN "$XDO" click 5
    done
}

fetched=$(curl -fsS -m 20 "$PAGE" | sha256sum | cut -d' ' -f1) || stage_die "the page $PAGE can't be fetched: nothing is filmed"
stage_up
win page 0 0 1920 1080 "$PAGE" bar 1.5
sleep "$LOAD_SECONDS"
point 1260 700
sign=$STAGE_RUN/the-take-may-end
(
    # The film has begun when its file is there. If this script ends before that, nothing is moved.
    until [ -e "$STAGE_RUN/takes/$NAME.part.mp4" ]; do
        runs || exit 1
        sleep 0.05
    done
    clock
    BEGAN=$NOW
    wheel 7000 7
    at 9600
    point 1320 553
    at 10500
    click 1320 553
    at 12600
    point 1260 700
    wheel 12750 17
    at 22500
    touch "$sign"
) &
moves=$!
take "$NAME" 60 "$sign"
wait "$moves"
moves=''
printf 'script:  %s\nsha256:  %s\npage:    %s\nfetched: %s (sha256 of the page as curl got it right before the take)\n' \
    "${0##*/}" "$(sha256sum "$0" | cut -d' ' -f1)" "$PAGE" "$fetched" >>"$STAGE_RUN/takes/$NAME.txt"
echo "the take: $STAGE_TAKE"
cat "$STAGE_RUN/takes/$NAME.txt"
