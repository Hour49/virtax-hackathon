#!/usr/bin/env bash
# Films one update: the owner's page above, four people below. It is started beside the run and with the same folder:
#
#     STAGE=FOLDER TAKE_FACTS=FOLDER PLAYWRIGHT=FOLDER demo/record/update-take.sh
#
# The run is apps/control/tests/golden-2-live.sh (virtax), or whole-update.sh with TAKE_FACTS (a rehearsal, containers).
# What the two tell each other in TAKE_FACTS is at the top of apps/control/tests/take-hooks.sh. This script starts and
# ends nothing of the run, and it reaches it only through its pages, as a person does.
#
# Before the film each window signs in on the real page. In the film a pointer moves and presses what is on the pages:
# "Begin", each question's yes under its two pages, "Open again" in each window, once shortly before the yes and once
# after the switch, and then the page of a wish in the app's menu, if the person has one (`opens` in run.json). Each window has to show the app then, in the release that its person has, and not a page of ours.
# pages.mjs says where a button is, and presses nothing. The screen says that a script moves the pointer, all the time.
#
# It says "complete" to the run only when the film is whole and its windows are closed. If anything fails it says what,
# so the run never waits for it in vain. The film is run.*/takes/update.mp4 in STAGE, with notes beside it.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
: "${STAGE:?a folder outside the repository}" "${TAKE_FACTS:?the empty folder that the run has too}" "${PLAYWRIGHT:?a folder with node_modules/playwright-core}"
MOST_SECONDS=${MOST_SECONDS:-5400}  # of the film, only for a run that never ends
RUN_SECONDS=${RUN_SECONDS:-3600}    # until the run is there: it builds first
PAGE_SECONDS=${PAGE_SECONDS:-60}    # until a page shows something
AGAIN_SECONDS=${AGAIN_SECONDS:-30}  # until "Open again" shows the app. After that it is pressed once more, three times in all
QUESTION_SECONDS=${QUESTION_SECONDS:-3} # for what the owner is asked. It is above the two pages
READ_SECONDS=${READ_SECONDS:-5}     # for the two pages that the owner says yes to
STAGE_BROWSER_WORDS="${STAGE_BROWSER_WORDS:-} --remote-debugging-port=0 --remote-debugging-address=127.0.0.1"
STAGE_ARGUMENTS="with TAKE_FACTS=$TAKE_FACTS"
. "$HERE/lib.sh"

step='the start' film='' said=''
says() { echo "$(date +%T) $*"; step=$*; }
tells() { printf '%s\n' "$2" >"$TAKE_FACTS/$1.tmp" && mv "$TAKE_FACTS/$1.tmp" "$TAKE_FACTS/$1"; } # NAME TEXT
ends() { # [CODE]
    local code=${1:-$?}
    trap '' HUP INT TERM
    trap - EXIT
    # With the screen the film ends too, and it keeps the name of a film that is not complete.
    stage_down
    [ -z "$film" ] || wait "$film" 2>/dev/null || true
    [ -n "$said" ] || tells filmed "it failed at: $step"
    [ -n "$said" ] && echo "the take is complete: $STAGE_RUN/takes/update.mp4" || { echo "THE TAKE FAILED at: $step" >&2; [ "$code" != 0 ] || code=1; }
    exit "$code"
}
trap ends EXIT
trap 'ends 129' HUP
trap 'ends 130' INT
trap 'ends 143' TERM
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
MORE='header.ours button.more' AGAIN='header.ours a:text-is("Open again")'
is_another_page() { # WINDOW BORN old|new
    local born
    born=$(pages "$1" born) && [ "$born" != "$2" ] && shows "$1" "$3"
}
# In a narrow window our links are behind "More". The page that was open counts for nothing: its app is still shown for
# a moment after the press. And a page of ours in the place of the app is no app: then it is opened again.
opens_again() { # WINDOW old|new
    local born
    for _ in 1 2 3; do
        waits "$PAGE_SECONDS" shows "$1" "$MORE" "$AGAIN"
        born=$(pages "$1" born) || gives_up "$1 can't be read"
        shows "$1" "$AGAIN" || presses "$1" "$MORE"
        presses "$1" "$AGAIN"
        if within "$AGAIN_SECONDS" is_another_page "$1" "$born" "$2"; then return 0; fi
        echo "         $1 does not show the $2 release: $(pages "$1" tells)"
    done
    gives_up "$1 does not show the $2 release"
}
# The page of a wish, after the switch. One press: a menu entry that is not there or opens something else is a failed take.
opens_from_the_menu() { # WINDOW ENTRY
    presses "$1" "app:nav[aria-label=\"Main\"] a:text-is(\"$2\")"
    waits "$PAGE_SECONDS" shows "$1" "app:nav[aria-label=\"Main\"] a[aria-current=\"page\"]:text-is(\"$2\")"
    waits "$PAGE_SECONDS" shows "$1" "app:h1:text-is(\"$2\")"
    # Away from the link, or the browser writes its address over the page. Down there is the strip.
    moves 960 1048
}
signs_in() { # WINDOW PERSON
    presses "$1" "form[action=\"/sign-in\"] button[value=\"$2\"]"
    waits "$PAGE_SECONDS" shows "$1" old
}
# The owner's window over the four others while there is something to read in it. Its size and place are pixels.
is_high() { # HEIGHT
    local id
    id=$(DISPLAY=$SCREEN "$XDO" search --onlyvisible --pid "$(<"$STAGE_RUN/win-owner.pid")" | tail -1) && [ -n "$id" ] &&
        DISPLAY=$SCREEN "$XDO" windowsize "$id" 1920 "$1" windowraise "$id"
}
# The four windows over the owner's: what the wishes show has to be above the subtitles.
are_high() {
    local i id
    for i in 0 1 2 3; do
        id=$(DISPLAY=$SCREEN "$XDO" search --onlyvisible --pid "$(<"$STAGE_RUN/win-one$i.pid")" | tail -1) && [ -n "$id" ] &&
            DISPLAY=$SCREEN "$XDO" windowmove "$id" $((i * 480)) 96 windowsize "$id" 480 920 windowraise "$id" || return 1
    done
}
notes() { echo "$1 $2 $(pages "$2" tells)" >>"$STAGE_RUN/takes/update.notes.txt"; } # WHEN WINDOW

says "waiting for the run"
waits "$RUN_SECONDS" told run.json
public=$(fact .public) owner=$(fact .owner) release=$(fact .release) work=$(fact .work) mark=$(fact .mark) || gives_up "run.json can't be read"
port=${public##*:} stands_in=$(jq -r '.stands_in // empty' "$TAKE_FACTS/run.json")
mapfile -t people < <(jq -r '.people[].person' "$TAKE_FACTS/run.json")
mapfile -t entries < <(jq -r '.people[] | .opens // ""' "$TAKE_FACTS/run.json")
[ "${#people[@]}" = 4 ] || gives_up "there have to be four people in run.json"

says "the stage"
stage_up
starts_pages
if [ -n "$stands_in" ]; then
    (while kill -0 $$ 2>/dev/null; do status "nobody asks virtax or the database"; sleep 1; done) >/dev/null 2>&1 &
else
    TESTS=$HERE/../../apps/control/tests own bash "$HERE/strip-live.sh" "$work" "$mark" "$STAGE_RUN/frame" >"$STAGE_RUN/strip.txt" 2>&1 &
fi
remember $!
# A note takes its place from the strip's line, which is long on virtax. So what is always true stands at the top.
back "title=The update: the owner and four people. A script moves the pointer and presses the owner's buttons&note=$stands_in"

says "five windows sign in"
app=http://app.localhost:$port manage=http://manage.localhost:$port
win owner 0 96 1920 360 "$app/" app
for i in 0 1 2 3; do win "one$i" $((i * 480)) 456 480 560 "$app/" app; done
signs_in owner "$owner"
pages owner goes "$manage/updates" >/dev/null || gives_up "the owner's page does not open"
for i in 0 1 2 3; do signs_in "one$i" "${people[i]}"; done
waits "$PAGE_SECONDS" shows owner '#release'

says "the film begins"
take update "$MOST_SECONDS" "$STAGE_RUN/film-is-over" &
film=$!
waits 30 test -s "$STAGE_RUN/takes/update.part.mp4"
for i in 0 1 2 3; do notes before "one$i"; done
tells ready "$(date +%s%3N)"

says "waiting for the word to begin"
waits 600 told begin
says "the owner begins"
presses owner '#release'
type_in "$release"
[ "$(pages owner value '#release')" = "$release" ] || gives_up "the field for the release has something else in it"
presses owner 'form[action="/updates/begin"] button'

says "waiting for a question"
# An update without a question goes on to its switch.
is_asked_or_over() { told asks || told switched; }
waits "$MOST_SECONDS" is_asked_or_over
asks=()
[ ! -e "$TAKE_FACTS/asks" ] || read -ra asks <"$TAKE_FACTS/asks"
if [ "${#asks[@]}" -gt 0 ]; then
    # Each look of the run's own watcher opens a view, and the oldest of a person ends when there are more than 32. So
    # the pages that are filmed are loaded again now, and each is looked at.
    for i in 0 1 2 3; do
        says "window $i opens the app again before the yes"
        opens_again "one$i" old
        notes before-the-yes "one$i"
    done
    is_high 920 || gives_up "the owner's window can't be made higher"
fi
for wish in "${asks[@]}"; do
    says "the owner answers about $wish"
    # While a piece of work runs, our page asks them to try again in a moment.
    for _ in $(seq 30); do
        presses owner "a[href=\"/updates/look?version=$wish\"]"
        waits "$PAGE_SECONDS" shows owner 'form[action="/updates/fine"] button'
        # The two pages, now and after the update. A question about a check has none.
        if shows owner .pair; then
            sleep "$QUESTION_SECONDS"
            pages owner scrolls .pair >/dev/null || gives_up "the two pages can't be shown"
        fi
        sleep "$READ_SECONDS"
        pages owner scrolls 'form[action="/updates/fine"]' >/dev/null || gives_up "the owner can't get to the button"
        sleep 1.5
        presses owner 'form[action="/updates/fine"] button'
        waits "$PAGE_SECONDS" shows owner 'main a[href="/updates"]:text-is("Look again")' 'form[action="/updates/begin"]'
        if ! shows owner 'h1:text-is("That was not done")' 'h1:text-is("One moment")'; then break; fi
        presses owner 'main a[href="/updates"]'
        waits "$PAGE_SECONDS" shows owner "a[href=\"/updates/look?version=$wish\"]"
    done
done
# The switch comes about a second after the last yes, and it belongs to the four windows.
[ "${#asks[@]}" = 0 ] || is_high 360 || gives_up "the owner's window can't be made lower"

says "waiting for the switch"
waits 600 told switched
read -ra keep <"$TAKE_FACTS/switched"
[ "${keep[*]}" != unknown ] || gives_up "the database did not say who keeps the old version"
# Their page offers the next update only when this one is over. Nothing happens in that window any more, so it may go.
waits "$PAGE_SECONDS" shows owner 'form[action="/updates/begin"]'
sleep 2 # to be seen
are_high || gives_up "the four windows can't be made higher"
for i in 0 1 2 3; do
    wanted=new
    [[ " ${keep[*]} " != *" ${people[i]} "* ]] || wanted=old
    says "window $i opens the app again after the switch, and has to show the $wanted release"
    opens_again "one$i" "$wanted"
    if [ -n "${entries[i]}" ]; then
        says "window $i opens \"${entries[i]}\" in the menu of the app"
        opens_from_the_menu "one$i" "${entries[i]}"
    fi
    notes after "one$i"
done
sleep 4 # to be seen

says "the film ends"
touch "$STAGE_RUN/film-is-over"
wait "$film" || { film=''; gives_up "the film is not complete"; }
film=''
[ -s "$STAGE_RUN/takes/update.mp4" ] || gives_up "there is no film"
cp "$TAKE_FACTS/run.json" "$STAGE_RUN/takes/update.run.json"
says "the windows close"
stage_down
said=yes
tells filmed complete
