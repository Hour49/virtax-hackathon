#!/usr/bin/env bash
# Films a terminal that prints lines of the stored switch run that passed, for the film's 17 seconds about the kill
# (docs/DEMO.md, row 0:00: "At the mistake's old place stand these 17 seconds"). One take, no cut, nothing typed.
#
#     STAGE=FOLDER demo/record/switch-take.sh
#
# No browser, no virtax, no network: the run is a file of this repository, and nothing runs again. The terminal shows
# one command, `demo/record/switch-lines FILE`, and its seven lines, each at its second of the film (MOMENTS, counted
# from the film's begin and set to the spoken words). Above the terminal, for the whole take, stand the limits of that
# run in the plan's words. The strip says that the lines come from a stored file, at the film's pace, without their times.
# This take has no clock and no pointer, and no word from outside brings them back: beside lines that come at our pace
# a running clock would let a viewer read a time to be ready again, which nobody measured.
#
# The film is run.*/takes/switch-terminal.mp4 in STAGE. Its .txt names this script and its sha256, the run's file and
# its sha256, the moments, and the lines as they were printed. A run that failed a check is not filmed: switch-lines
# refuses it, and then nothing starts.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
: "${STAGE:?a folder outside the repository}"
RUN=evidence/copy-switch/results/live-switch-2026-12-24-231213.txt
NAME=switch-terminal
MOMENTS=${MOMENTS:-5.7 9 10 10.9 12.3 13.5 15}
SECONDS_OF_IT=${SECONDS_OF_IT:-18} # the shot has 17, and the rest is for the cut's end
# The plan's line for the whole shot, in two halves, because the page behind the windows has no room for it as one.
THE_RUN="One run; the two before it failed. kill -9 four times: three of a test program made of our server's parts, one of the real server while it went back."
ITS_SAVES="Nobody learned what became of 9 saves, 3 at each kill of the test program; none was there twice."
STRIP="Lines of that run's stored file, printed by a script at the film's pace. Their times are left out."
STAGE_ARGUMENTS=$RUN
# Letters a third larger than the stage's: the shot is only read, and often in a small window.
STAGE_TERM_POINTS=24
STAGE_POINTER=0
. "$HERE/lib.sh"

moves=''
ends() { # [CODE]: the exit code after a signal
    local code=${1:-$?}
    # Only in the script's own shell: one that bash has just forked still has these traps for a moment.
    [ "$BASHPID" = "$$" ] || exit "$code"
    trap '' HUP INT TERM # once it cleans up, nothing stops it
    trap - EXIT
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

# Without the moments, or this call would wait for each of them before the stage is up.
printed=$(MOMENTS='' "$HERE/switch-lines" "$ROOT/$RUN") || stage_die "switch-lines refuses $RUN: nothing is filmed"
# So the moments are looked at here: one for each line, each a number as switch-lines takes it, each inside the film.
number='^[0-9]+(\.[0-9]{1,3})?$'
[[ $SECONDS_OF_IT =~ $number ]] || stage_die "SECONDS_OF_IT is a number of seconds like 18 or 18.5, not $SECONDS_OF_IT"
read -r -a moments <<<"$MOMENTS"
[ "${#moments[@]}" = "$(wc -l <<<"$printed")" ] || stage_die "MOMENTS has ${#moments[@]} numbers, and there are $(wc -l <<<"$printed") lines"
for one in "${moments[@]}"; do
    [[ $one =~ $number ]] || stage_die "a moment is a number of seconds like 12 or 12.5, not $one"
    awk -v one="$one" -v all="$SECONDS_OF_IT" 'BEGIN { exit !(one + 0 < all + 0) }' \
        || stage_die "the line at $one s would not be in a film of $SECONDS_OF_IT s: nothing is filmed"
done
stage_up
back "n1=The run&s1=$THE_RUN&n2=Its saves&s2=$ITS_SAVES&clock=no"
# The strip's line turns red when it is older than 5 s, so it is written again every second.
(while runs; do status "$STRIP"; sleep 1; done) &
remember $!
begun=$STAGE_RUN/the-film-has-begun
sign=$STAGE_RUN/the-take-may-end
# 19 rows of 24 points end above line 896, where the subtitles begin, and 94 columns are as wide as the screen.
# shellcheck disable=SC2016
term lines 0 96 94 19 bash -c '
    cd "$1" || exit 1
    until [ -e "$2" ]; do sleep 0.05; done
    printf "$ demo/record/switch-lines %s\n" "$3"
    MOMENTS=$4 demo/record/switch-lines "$3"
    sleep 600' _ "$ROOT" "$begun" "$RUN" "$MOMENTS"
sleep 2 # for the terminal's window
(
    # The film has begun when its file is there. If this script ends before that, nothing is printed.
    until [ -e "$STAGE_RUN/takes/$NAME.part.mp4" ]; do
        runs || exit 1
        sleep 0.05
    done
    touch "$begun"
    sleep "$SECONDS_OF_IT"
    touch "$sign"
) &
moves=$!
take "$NAME" 60 "$sign"
wait "$moves"
moves=''
{
    printf 'script:  %s\nsha256:  %s\nrun:     %s\nsha256:  %s\nmoments: %s\nprinted:\n' \
        "${0##*/}" "$(sha256sum "$0" | cut -d' ' -f1)" "$RUN" "$(sha256sum "$ROOT/$RUN" | cut -d' ' -f1)" "$MOMENTS"
    printf '%s\n' "$printed"
} >>"$STAGE_RUN/takes/$NAME.txt"
echo "the take: $STAGE_TAKE"
cat "$STAGE_RUN/takes/$NAME.txt"
