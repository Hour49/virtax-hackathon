#!/usr/bin/env bash
# The strip of the film on real virtax. NEVER RUN ON VIRTAX: only on stand-ins (test_strip.py). It only reads: it
# asks the database (one question a round, by psql inside its machine) and virtax (vx), never our own program or its ledger, and it
# reads what the people who save heard (the file that the live script writes). Once a second it writes one line for
# the page behind the windows, with the time at which it asked.
#
#     TESTS=.../apps/control/tests strip-live.sh WORK MARK FRAME
#
# WORK and MARK are `work` and `RUN` of apps/control/tests/copy-switch-live.sh or golden-2-live.sh, FRAME is the
# folder `frame` in the run folder of the stage (lib.sh). It writes into FRAME and into a folder of its own, never
# into WORK.
#
# It ends by itself when WORK or FRAME is gone, when WORK/strip.stop is there, or when the program that started it
# is gone. So start it from the live script after its first `start_control`, in the background, while no test world
# is there yet.
#
# What it says when it does not know: `?`. A question without an answer is never a 0, because the moment of the
# kill is on film.
#
# Which database is the live one: virtax can't say. Our database machines are the ones with 512 MiB, and a test
# world has one too. So the strip takes the live one only while there is exactly one, keeps it by its id, and looks
# for another one only when that id is gone from virtax and exactly one is left.
#
# Not seen, for whoever runs it first: how long one round takes with 15 machines (each `vx machine get` is a call;
# the page turns the line red when it is older than 5 s), and whether its question gets in the way when `control`
# starts and ends the other sessions of the live database. It asks once a second, with one session.
set -u
work=${1:?"WORK: the work folder of the live script"}
mark=${2:?"MARK: the mark of the run"}
frame=${3:?"FRAME: the folder of the page behind the windows"}
HERE=${TESTS:?"TESTS: the folder apps/control/tests of the commit that runs"}
. "$HERE/../../../infra/lib.sh"
. "$HERE/live-helpers.sh"
use_our_vm
mine=$(mktemp -d)
trap 'rm -f "${mine:?}/heard" "${mine:?}/there"; rmdir "${mine:?}"' EXIT
started_by=$PPID

# The ids of our database machines, one a line. Fails if virtax does not answer.
databases() {
    local lines one got
    lines=$(ours machine "$mark") || return 1
    for one in $(cut -d ' ' -f 1 <<<"$lines"); do
        got=$(vx machine get "$one" --json) || return 1
        jq -r 'select([.. | numbers] | any(. == 536870912)) | .id' <<<"$got"
    done
}
counted() { # KIND: how many of ours, or `?`
    local lines
    lines=$(ours "$1" "$mark") || { echo '?'; return; }
    grep -c . <<<"$lines" || true
}

live=''
while [ -d "$work" ] && [ -d "$frame" ] && [ ! -e "$work/strip.stop" ] && [ "$(ps -o ppid= -p $$ | tr -d ' ')" = "$started_by" ]; do
    asked=$(date +%H:%M:%S)
    at=$(date +%s%3N)
    release='?' saves='no answer' answered='?' once='?'
    # What the people heard comes first: a save that comes after this is in neither count.
    if cp "$work/saves" "$mine/heard" 2>/dev/null; then answered=$(grep -c ' saved$' "$mine/heard" || true); fi
    # One question, so one session: a line "now RELEASE GATE", and a line "save TEXT|COUNT" for each save that is there.
    said=''
    if [ -n "$live" ] && said=$(sql "$live" "SELECT 'now ' || concat_ws(' ', (SELECT release FROM release), (SELECT open FROM gate)) UNION ALL SELECT 'save ' || text || '|' || count(*) FROM messages WHERE text LIKE 'save-%' GROUP BY text") && grep -q '^now ' <<<"$said"; then
        read -r release open <<<"$(sed -n 's/^now //p' <<<"$said" | head -1)"
        case $open in t) saves=open ;; f) saves=held ;; *) release='?' ;; esac
        sed -n 's/^save //p' <<<"$said" >"$mine/there"
        if [ "$answered" != '?' ] && [ "$release" != '?' ]; then
            once=$(awk -F '[ |]' 'NR == FNR { there[$1] = $2; next } $4 == "saved" && there[$3] == 1 { n++ } END { print n + 0 }' "$mine/there" "$mine/heard")
        fi
    elif found=$(databases); then
        # No answer from the one we know, or we know none. Another one is taken only if ours is gone, and one is left.
        if ! grep -qxF "${live:-none}" <<<"$found" && [ "$(grep -c . <<<"$found")" = 1 ]; then live=$found; fi
        [ -n "$live" ] || saves="live database not known, $(grep -c . <<<"$found" || true) found"
    fi
    words="$release | saves: $saves | answered $answered, found once $once | machines $(counted machine), points $(counted point) | asked $asked"
    jq -cn --arg words "$words" --argjson at "$at" '{words: $words, at: $at}' >"$frame/status.tmp" 2>/dev/null && mv "$frame/status.tmp" "$frame/status.json"
    sleep 1
done
