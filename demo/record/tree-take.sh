#!/usr/bin/env bash
# Films a leaf that wakes: the owner's tree on the left, Cai's app on the right. It is started beside the run
# evidence/everybody-home/live.sh and with the same folder:
#
#     STAGE=FOLDER TAKE_FACTS=FOLDER PLAYWRIGHT=FOLDER demo/record/tree-take.sh
#
# The run writes run.json (its address, the owner, Cai, its mark and its work folder) before anybody visits, `asleep` when
# our rule has put every fork to sleep, `lost` when it goes on without us, and `over` at its end. This script writes `ready` when
# both are signed in, `clicked` when Cai has his page, and `filmed` at the end. From `ready` to the click it asks for
# nothing in Cai's name: each page of his app would start the time of our rule again.
#
# The tree changes only when it loads itself again, every 30 seconds. So nobody presses anything for the picture: the click
# comes CLICK_AFTER seconds after a load, and the next load has to show the leaf awake. If it does not, because the click came
# late or the machine woke slowly, the film would show a sleeping leaf beside Cai's open app until the load after it.
# Such a take is not complete.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
: "${STAGE:?a folder outside the repository}" "${TAKE_FACTS:?the empty folder that the run has too}" "${PLAYWRIGHT:?a folder with node_modules/playwright-core}"
MOST_SECONDS=${MOST_SECONDS:-300}      # of the film, only for a run that never ends
RUN_SECONDS=${RUN_SECONDS:-3600}       # until the run is there: it builds first
ASLEEP_SECONDS=${ASLEEP_SECONDS:-1800} # from `ready` until everybody sleeps
PAGE_SECONDS=${PAGE_SECONDS:-60}       # until a page shows something
# Seconds after the tree was loaded. What is left of the 30 is for the pointer, about 1, and for the wake: in the run without
# a film (evidence/everybody-home, 25 December 2026, 07:42 UTC) Cai had his pages 0.7 seconds after he came back.
CLICK_AFTER=${CLICK_AFTER:-26}
STAGE_BROWSER_WORDS="${STAGE_BROWSER_WORDS:-} --remote-debugging-port=0 --remote-debugging-address=127.0.0.1"
STAGE_ARGUMENTS="with TAKE_FACTS=$TAKE_FACTS"
FORKS=4 # as many people have a version in the run. A leaf that is missing is no sleeping one
. "$HERE/lib.sh"
TAKE=tree
. "$HERE/pointer.sh"

leaves() { pages owner count "svg[data-tree] [data-machine=\"$1\"]"; } # awake|asleep|moving|no-answer
# All forks but these are asleep, and none is on its way or without an answer.
tree_has() { # AWAKE ASLEEP
    [ "$(leaves awake) $(leaves asleep) $(leaves moving) $(leaves no-answer)" = "$1 $2 0 0" ]
}
# When the tree was loaded that the owner's window shows now, if it is another one than the one before the click.
is_loaded_again() { shown=$(pages owner born) && shown=${shown%.*} && [ "$shown" != "$loaded" ]; }
is_drawn() { [ "$(pages owner count 'svg[data-tree] [data-machine]')" = "$FORKS" ]; }
now() { date +%s%3N; }
notes() { echo "$(date +%T) $*" >>"$STAGE_RUN/takes/tree.notes.txt"; }

says "waiting for the run"
waits "$RUN_SECONDS" told run.json
public=$(fact .public) owner=$(fact .owner) cai=$(fact .cai) work=$(fact .work) mark=$(fact .mark) || gives_up "run.json can't be read"
app=http://app.localhost:${public##*:}/ manage=http://manage.localhost:${public##*:}

says "the stage"
stage_up
starts_pages
TESTS=$HERE/../../apps/control/tests own bash "$HERE/strip-live.sh" "$work" "$mark" "$STAGE_RUN/frame" >"$STAGE_RUN/strip.txt" 2>&1 &
remember $!
# One line, and the page hides a second one: at most 118 signs. It stands there after the click too, so it says "slept".
back "title=The owner's tree and Cai's app. Nobody had clicked for some minutes, so every fork slept. A script moves the pointer"

says "the owner and Cai sign in"
# Both end above the subtitles, which begin at y = 896. At 100 % the whole tree fits there, with what its signs mean.
win owner 0 96 1440 800 "$app" app 1
win cai 1440 96 480 800 "$app"
signs_in owner "$owner"
signs_in cai "$cai"
# Below the windows. On a link, its address would stand over the page.
moves 1680 960
tells ready "$(now)"

says "waiting until everybody sleeps"
waits "$ASLEEP_SECONDS" told asleep
# The run has looked at virtax and at our records, and the tree shows our records.
pages owner goes "$manage/map/tree?words" >/dev/null || gives_up "the tree does not open"
loaded=$(pages owner born) || gives_up "the tree can't be read"
tree_has 0 "$FORKS" || gives_up "the tree does not show that everybody sleeps"
loaded=${loaded%.*}

says "the film begins"
take tree "$MOST_SECONDS" "$STAGE_RUN/film-is-over" &
film=$!
waits 30 test -s "$STAGE_RUN/takes/tree.part.mp4"
notes "all $FORKS leaves are asleep"
it_is_time() { [ "$(now)" -ge $((loaded + CLICK_AFTER * 1000)) ]; }
waits $((CLICK_AFTER + 10)) it_is_time
[ "$(pages owner born | cut -d . -f 1)" = "$loaded" ] || gives_up "the tree has loaded itself again before the click"

says "Cai clicks"
clicked=$(now)
opens_from_the_menu cai "This week"
notes "Cai has his page $(($(now) - clicked)) ms after the pointer began to move"
tells clicked "$(now)"

says "waiting for his leaf"
waits 45 is_loaded_again
[ $((shown - loaded)) -lt 45000 ] || gives_up "Cai's page took so long that the tree has loaded itself again more than once"
waits 5 is_drawn
tree_has 1 $((FORKS - 1)) || gives_up "the first tree after the click does not show his leaf awake and the others asleep"
notes "one leaf is awake $((shown - clicked)) ms after the pointer began to move, and $((FORKS - 1)) sleep"
sleep 4 # to be seen

says "the film ends"
touch "$STAGE_RUN/film-is-over"
wait "$film" || { film=''; gives_up "the film is not complete"; }
film=''
[ -s "$STAGE_RUN/takes/tree.mp4" ] || gives_up "there is no film"
cp "$TAKE_FACTS/run.json" "$STAGE_RUN/takes/tree.run.json"
echo "This film counts only if the run ends with \"all checks passed\". What the run says is in $(jq -r .output "$TAKE_FACTS/run.json")" >>"$STAGE_RUN/takes/tree.notes.txt"
says "the windows close"
stage_down
said=yes
tells filmed complete
