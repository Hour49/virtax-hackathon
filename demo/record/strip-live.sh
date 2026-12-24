#!/usr/bin/env bash
# The strip of the film on real virtax. DRAFT, NEVER RUN: the VM was not ours. It asks the database (psql inside its
# machine) and virtax (vx), never our own program, and what the people who save heard (the file that the live script
# writes). It writes one line for the page behind the windows, as fast as the questions come back, and says when it asked.
#
#     strip-live.sh WORK RUN FRAME    WORK and RUN as in apps/control/tests/copy-switch-live.sh or golden-2-live.sh,
#                                     FRAME the folder `frame` in the run folder of the stage (lib.sh)
#
# Start it from the live script after `use_our_vm`, in the background, and end it with the script. To settle in the
# first run: how long one round takes with 15 machines (each `vx machine get` is a call), and whether the round
# should keep the database's machine until a question to it fails, in place of looking for it every time.
set -u
work=${1:?the live script's work folder}; RUN=${2:?the run's mark}; frame=${3:?the folder of the page behind the windows}
HERE=${TESTS:?the folder apps/control/tests of the commit that runs}
. "$HERE/live-helpers.sh"
live_database() {
    local one
    for one in $(our_ids machine "$RUN"); do
        vx machine get "$one" --json | jq -r 'select([.. | numbers] | any(. == 536870912)) | .id'
    done
}
while [ ! -e "$work/strip.stop" ]; do
    asked=$(date +%H:%M:%S)
    database=$(live_database | head -1)
    row=$(sql "$database" "SELECT concat_ws(' ', (SELECT release FROM release), (SELECT open FROM gate))")
    read -r release open <<<"${row:-? ?}"
    case $open in t) saves="open" ;; f) saves="held" ;; *) saves="no answer" ;; esac
    sql "$database" "SELECT text, count(*) FROM messages WHERE text LIKE 'save-%' GROUP BY text" | sort >"$work/strip.there"
    answered=$(grep -c ' saved$' "$work/saves" 2>/dev/null || true)
    once=$(awk -F '[ |]' 'NR == FNR { there[$1] = $2; next } $4 == "saved" && there[$3] == 1 { n++ } END { print n + 0 }' "$work/strip.there" "$work/saves" 2>/dev/null)
    read -r machines _ _ points <<<"$(things "$RUN")"
    words="$release | saves: $saves | answered ${answered:-?}, found once ${once:-?} | machines $machines, points $points | asked $asked"
    printf '{"words":%s}' "$(jq -Rn --arg w "$words" '$w')" >"$frame/status.tmp" && mv "$frame/status.tmp" "$frame/status.json"
done
