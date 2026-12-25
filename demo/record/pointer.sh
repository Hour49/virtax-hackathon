# shellcheck shell=bash
# What the takes with a pointer share: update-take.sh and kill-take.sh. Source it after lib.sh, with TAKE (the name of the
# film), HERE, TAKE_FACTS, PLAYWRIGHT and PAGE_SECONDS set.
step='the start' film='' said=''
says() { echo "$(date +%T) $*"; step=$*; }
tells() { printf '%s\n' "$2" >"$TAKE_FACTS/$1.tmp" && mv "$TAKE_FACTS/$1.tmp" "$TAKE_FACTS/$1"; } # NAME TEXT
ends() { # [CODE]: the exit code after a signal
    local code=${1:-$?}
    # Only in the script's own shell: one that bash has just forked still has these traps for a moment.
    [ "$BASHPID" = "$$" ] || exit "$code"
    trap '' HUP INT TERM # once it cleans up, nothing stops it
    trap - EXIT
    # With the screen the film ends too, and it keeps the name of a film that is not complete.
    stage_down
    [ -z "$film" ] || wait "$film" 2>/dev/null || true
    [ -n "$said" ] || tells filmed "it failed at: $step"
    [ -n "$said" ] && echo "the take is complete: $STAGE_RUN/takes/$TAKE.mp4. It counts only if the run ends with \"all checks passed\"" || { echo "THE TAKE FAILED at: $step" >&2; [ "$code" != 0 ] || code=1; }
    exit "$code"
}
trap ends EXIT
# Not `exit 130`: a second ctrl+c just after the first would end it without a cleanup.
trap 'ends 130' INT
trap 'ends 143' TERM
trap 'ends 129' HUP
gives_up() { step="$step: $*"; exit 1; }

# Before each wait and each press, so nothing is pressed that nobody films.
goes_on() {
    [ ! -e "$TAKE_FACTS/lost" ] || gives_up "the run goes on without us: $(<"$TAKE_FACTS/lost")"
    [ ! -e "$TAKE_FACTS/over" ] || gives_up "the run has ended with $(<"$TAKE_FACTS/over")"
    [ -z "$film" ] || kill -0 "$film" 2>/dev/null || gives_up "the film has ended"
}
within() { # SECONDS COMMAND...: until the command says yes. 1: it did not in that time
    local end=$((SECONDS + $1))
    shift
    goes_on
    until "$@"; do
        goes_on
        [ "$SECONDS" -lt "$end" ] || return 1
        sleep 0.2
    done
}
waits() { within "$@" || gives_up "not in time: ${*:2}"; } # SECONDS COMMAND...
told() { [ -e "$TAKE_FACTS/$1" ]; }                      # NAME
fact() { jq -er "$1" "$TAKE_FACTS/run.json"; }           # FILTER
# One helper for the whole take answers about every window (pages.mjs). An answer that came too late for its question is
# skipped by its number.
starts_pages() {
    local profiles=${STAGE_PROFILES:+$STAGE_PROFILES/${STAGE_RUN##*/}}
    mkfifo "$STAGE_RUN/pages.in" "$STAGE_RUN/pages.out"
    PLAYWRIGHT=$PLAYWRIGHT own node "$HERE/pages.mjs" "${profiles:-$STAGE_RUN}" <"$STAGE_RUN/pages.in" >"$STAGE_RUN/pages.out" 2>>"$STAGE_RUN/pages.txt" &
    remember $!
    exec {to_pages}>"$STAGE_RUN/pages.in" {from_pages}<"$STAGE_RUN/pages.out"
}
pages() { # WINDOW WHAT...
    local number line rest
    number=$BASHPID.$RANDOM$RANDOM
    (IFS=$'\t'; printf '%s\n' "$number"$'\t'"$*") >&"$to_pages"
    while IFS= read -r -t 30 line <&"$from_pages"; do
        [ "${line%% *}" = "$number" ] || continue
        rest=${line#* }
        if [ "${rest%% *}" = ok ]; then echo "${rest#* }"; return 0; fi
        echo "$1 ${rest#* }" >>"$STAGE_RUN/pages.txt"
        return 1
    done
    echo "$1 $2: no answer" >>"$STAGE_RUN/pages.txt"
    return 1
}
shows() { [ "$(pages "$1" shows "${@:2}")" = yes ]; }    # WINDOW old|new|SELECTOR...
# The pointer goes there in small steps, so that somebody who watches can follow it. Where the button is, is asked
# again before the press: a page can load itself again meanwhile.
at=(960 540)
moves() { # X Y
    local step
    for step in 1 2 3 4 5 6 7 8 9 10 11 12; do
        point $((at[0] + ($1 - at[0]) * step / 12)) $((at[1] + ($2 - at[1]) * step / 12))
        sleep 0.03
    done
    at=("$1" "$2")
}
presses() { # WINDOW SELECTOR...
    local place
    waits "$PAGE_SECONDS" shows "$@"
    place=$(pages "$1" where "${@:2}") || gives_up "$1 has no $2"
    # shellcheck disable=SC2086 # two numbers
    moves $place
    place=$(pages "$1" where "${@:2}") || gives_up "$1 has no $2 any more"
    goes_on
    # shellcheck disable=SC2086
    click $place
}
signs_in() { # WINDOW PERSON
    presses "$1" "form[action=\"/sign-in\"] button[value=\"$2\"]"
    waits "$PAGE_SECONDS" shows "$1" old
}
# A page of the app, by its menu. One press: a menu entry that is not there or opens something else is a failed take.
opens_from_the_menu() { # WINDOW ENTRY
    presses "$1" "app:nav[aria-label=\"Main\"] a:text-is(\"$2\")"
    waits "$PAGE_SECONDS" shows "$1" "app:nav[aria-label=\"Main\"] a[aria-current=\"page\"]:text-is(\"$2\")"
    waits "$PAGE_SECONDS" shows "$1" "app:h1:text-is(\"$2\")"
    # Away from the link, or the browser writes its address over the page. Down there is the strip.
    moves 960 1048
}
