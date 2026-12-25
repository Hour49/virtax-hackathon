#!/usr/bin/env bash
# Films the second kill of apps/control/tests/kill-switch-live.sh: Cai's browser on the left, a terminal on the right. It is
# started beside the run and with the same folder:
#
#     STAGE=FOLDER TAKE_FACTS=FOLDER PLAYWRIGHT=FOLDER demo/record/kill-take.sh
#
# What the two tell each other is at the top of apps/control/tests/kill_switch/film.sh. Before the film Mira, a teacher, writes a
# message to Cai in the app (parents can't send any), and Cai opens it. In the film the terminal has `kill -9` with the number of
# `control` typed already, and Enter comes when the run says that it holds the database. Then the pointer presses the browser's
# reload button, and the browser shows its own error page. The run starts `control` again, which nothing does by itself: the line
# at the top says so all the time, and that a script types the kill and moves the pointer. The pointer reloads again and opens "Messages", and the message has to be there once.
#
# The film begins before the owner's "Begin" and lasts for minutes. The shot is its end.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
: "${STAGE:?a folder outside the repository}" "${TAKE_FACTS:?the empty folder that the run has too}" "${PLAYWRIGHT:?a folder with node_modules/playwright-core}"
MOST_SECONDS=${MOST_SECONDS:-2400} # of the film, only for a run that never ends
RUN_SECONDS=${RUN_SECONDS:-3600}   # until the run is there: it builds, and it has the first kill before
PAGE_SECONDS=${PAGE_SECONDS:-60}   # until a page shows something
STAGE_BROWSER_WORDS="${STAGE_BROWSER_WORDS:-} --remote-debugging-port=0 --remote-debugging-address=127.0.0.1"
STAGE_ARGUMENTS="with TAKE_FACTS=$TAKE_FACTS"
MESSAGE="The bird count was a joy to read." # only plain letters: the stage's keyboard made a small one of a big É
ERROR='#main-frame-error' # the browser's own page
. "$HERE/lib.sh"
TAKE=kill
. "$HERE/pointer.sh"

message() { echo "app:.messages .prose:text-is(\"$MESSAGE\")"; }
is_there_once() { [ "$(pages "$1" count "$(message)")" = 1 ]; }     # WINDOW
can_be_pressed() { pages "$1" where "$2" >/dev/null; }              # WINDOW SELECTOR
# The form is at the end of the page, below all messages. A press on the heading gives the keyboard to the app.
goes_to_the_end() { # WINDOW SELECTOR
    presses "$1" 'app:h1:text-is("Messages")'
    key End
    waits 10 can_be_pressed "$1" "$2"
}
# In the film with the wheel: after a key the app draws a frame around its page. Two more turns, so that the whole card is seen.
turns_the_wheel() { DISPLAY=$SCREEN "$XDO" click 5; sleep 0.2; }
# It is in the film, so more than MOST_TURNS (about 3 seconds) is a failed take: then something else is above the message.
MOST_TURNS=10
scrolls_down_to() { # WINDOW SELECTOR, with the pointer over the page
    local turns=0 began=${EPOCHREALTIME/./}
    until can_be_pressed "$1" "$2"; do
        [ "$turns" -lt "$MOST_TURNS" ] || gives_up "what the film shows is more than $MOST_TURNS turns of the wheel below"
        turns=$((turns + 1))
        turns_the_wheel
    done
    turns_the_wheel
    turns_the_wheel
    waits 5 can_be_pressed "$1" "$2"
    echo "         scrolled for $(((${EPOCHREALTIME/./} - began) / 1000)) ms, $((turns + 2)) turns of the wheel"
}
SEND='app:form button[type="submit"]:text-is("Send message")'
# With the keyboard, in the real form. A press on a label gives it to the field, and in a closed list the first letters
# choose. Had they chosen somebody else, Cai would not get the message, and then there is no film.
mira_writes_to_cai() {
    opens_from_the_menu mira Messages
    goes_to_the_end mira "$SEND"
    presses mira 'app:label[for="to"]'
    type_in "Cai"
    presses mira 'app:label[for="about_pupil"]'
    type_in "Élia"
    presses mira 'app:label[for="text"]'
    type_in "$MESSAGE"
    presses mira "$SEND"
    waits "$PAGE_SECONDS" is_there_once mira
}
cai_looks_at_it() {
    opens_from_the_menu cai Messages
    within 10 is_there_once cai || gives_up "the message is there $(pages cai count "$(message)") times, and not once"
    moves 480 600
    scrolls_down_to cai "$(message)"
    moves 1440 600
}
reloads() {
    local place
    place=$(pages cai reload) || gives_up "nobody knows where the browser's reload button is"
    # shellcheck disable=SC2086 # two numbers
    moves $place
    goes_on
    # shellcheck disable=SC2086
    click $place
}
is_back() { ! shows cai "$ERROR" && shows cai "app:nav[aria-label=\"Main\"]"; }
notes() { echo "$(date +%T) $1 $(pages cai tells)" >>"$STAGE_RUN/takes/kill.notes.txt"; } # WHEN

says "waiting for the run"
waits "$RUN_SECONDS" told run.json
public=$(fact .public) work=$(fact .work) mark=$(fact .mark) number=$(fact .control) || gives_up "run.json can't be read"
app=http://app.localhost:${public##*:}/

says "the stage"
stage_up
starts_pages
TESTS=$HERE/../../apps/control/tests own bash "$HERE/strip-live.sh" "$work" "$mark" "$STAGE_RUN/frame" >"$STAGE_RUN/strip.txt" 2>&1 &
remember $!
# One line, and the page hides a second one: at most 118 signs.
back "title=Our script holds the database here so the kill hits it, types the kill, moves the pointer and starts the server again"

says "Mira writes to Cai"
# Nobody films her, so it is at 100 %: at 150 % the form of the real app is higher than her window.
win mira 960 96 960 920 "$app" app 1
signs_in mira teacher-1
mira_writes_to_cai
shut mira

says "Cai opens the message"
# It ends above the subtitles, which begin at y = 896.
win cai 0 96 960 800 "$app" bar
signs_in cai parent-2
cai_looks_at_it

says "the terminal"
term kill 960 96 62 28 env PS1='$ ' bash --norc --noprofile
waits 20 has_window "$(<"$STAGE_RUN/win-kill.pid")"
to_term
type_in "ps -p $number -o pid,comm"
key Return
sleep 1 # its answer comes first, or the typed letters get into it
type_in "kill -9 $number"

says "the film begins"
take kill "$MOST_SECONDS" "$STAGE_RUN/film-is-over" &
film=$!
waits 30 test -s "$STAGE_RUN/takes/kill.part.mp4"
notes "before the kill"
tells ready "$(date +%s%3N)"

says "waiting until the run holds the database"
waits "$MOST_SECONDS" told held
# No look at anything first: a statement of the database ends after 10 seconds.
key Return
says "Enter"
waits 10 told dead
sleep 1 # to be seen

says "Cai reloads, and there is no server"
reloads
waits "$PAGE_SECONDS" shows cai "$ERROR"
notes "after the kill"
sleep 2 # to be seen
tells dark "$(date +%s%3N)"

says "waiting until the run has started control again"
waits "$PAGE_SECONDS" told back
# "One moment, we are updating" is no app: then it is reloaded again.
for _ in 1 2 3 4 5; do
    reloads
    ! within 10 is_back || break
done
is_back || gives_up "the app does not come back"
says "Cai looks for the message"
cai_looks_at_it
notes "after the new start"
sleep 4 # to be seen

says "the film ends"
touch "$STAGE_RUN/film-is-over"
wait "$film" || { film=''; gives_up "the film is not complete"; }
film=''
[ -s "$STAGE_RUN/takes/kill.mp4" ] || gives_up "there is no film"
cp "$TAKE_FACTS/run.json" "$STAGE_RUN/takes/kill.run.json"
echo "This film counts only if the run ends with \"all checks passed\". What the run says is in $(jq -r .output "$TAKE_FACTS/run.json")" >>"$STAGE_RUN/takes/kill.notes.txt"
says "the windows close"
stage_down
said=yes
tells filmed complete
