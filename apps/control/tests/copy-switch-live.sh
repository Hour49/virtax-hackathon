#!/usr/bin/env bash
# The copy, the switch and the way back on real virtax, in the VM of infra/. Nobody else may be using it.
#
#     copy-switch-live.sh copy      a copy of the live system while people save, and what it can reach
#     copy-switch-live.sh switch    an update that fails, one that works, and `kill -9` in the middle
#
# `control` can't start an update yet. So a test program made of its real parts takes its place
# (copy_switch/live/), and the real `control` does each repair. People save through the router all the
# time, and at the end the database is compared with what they heard.
#
# Each part takes about a minute, and the start before it another one. However it ends, it removes
# everything of its own. The times are of a nested VM and not for publishing.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/infra/lib.sh"
what=${1:-}
[ "$what" = copy ] || [ "$what" = switch ] || die "usage: $0 copy|switch"
RUN=copy-$(random)
. "$HERE/in-the-vm.sh"
. "$HERE/live-helpers.sh"
PUBLIC=127.0.0.1:18180
DATA=127.0.0.1:18110

work=$(mktemp -d)
control='' desk='' savers=''
clean() {
    local code=$? pid
    trap - EXIT
    for pid in $control $desk $savers; do kill -9 "$pid" 2>/dev/null || true; done
    [ "$code" = 0 ] || tail -n 6 "$work"/*.said >&2 || true
    # One that was just starting can be back for a moment after the stop, so there is a second try.
    remove_ours "$RUN" || remove_ours "$RUN" || code=1
    clean_vm || code=1
    if [ -n "${KEEP:-}" ]; then cp "$work"/{*.said,saves} "$KEEP"/ || true; fi
    rm -r "${work:?}"
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
trap clean EXIT

# The program that takes the place of `control`. It gets one line and answers with one.
start_desk() {
    rm -f "$work/desk.in" "$work/desk.out"
    mkfifo "$work/desk.in" "$work/desk.out"
    "$program" "$work/live.json" serves <"$work/desk.in" >"$work/desk.out" 2>>"$work/desk.said" &
    desk=$!
    exec {to_desk}>"$work/desk.in" {from_desk}<"$work/desk.out"
    hears ready
}
heard=''
hears() { # WORDS: the next line has to have them
    IFS= read -r -t 90 heard <&"$from_desk" || die "no answer from the program: $(tail -3 "$work/desk.said")"
    [[ "$heard" == *"$1"* ]] || die "wanted '$1', got '$heard'"
}
desk() { echo "$*" >&"$to_desk"; } # WORDS...
does() { desk "$@"; hears ''; echo "            $1: $heard"; }
close_desk() { exec {to_desk}>&- {from_desk}<&-; }
end_desk() { exec {to_desk}>&-; wait "$desk"; desk=''; exec {from_desk}<&-; }
kill_desk() { kill -9 "$desk"; wait "$desk" 2>/dev/null || true; desk=''; close_desk; }
kill_control() { kill -9 "$control"; wait "$control" 2>/dev/null || true; control=''; }

start_savers() {
    "$program" saves "$PUBLIC" "$work/saves" 2>"$work/savers.said" &
    savers=$!
}
LINE='^[0-9]{13} [0-9]{13} save-(pupil|teacher)-[1-9]-[0-9]+ (saved|nothing|refused|unknown)$'
saved() { cat "$work/saves" 2>/dev/null | grep -c ' saved$' || true; } # 0 while there is no file
has_saved() { [ "$(saved)" -ge "$1" ]; }
some_saves() { soon 120 has_saved $(($(saved) + $1)); } # that many more
stop_savers() { touch "$work/saves.stop"; wait "$savers"; savers=''; }
# The longest time that one person waited for an answer to a save since then, and how it went.
longest() { awk -v since="$1" '$2 >= since { t = $2 - $1; if (t > most) most = t; n[$4]++ }
    END { printf "%d ms at most, saved %d, given back %d, refused %d, unknown %d", most, n["saved"], n["nothing"], n["refused"], n["unknown"] }' "$work/saves"; } # SINCE
# The same as two numbers for a check: the longest wait, and how many saves ended in anything but "saved".
waited() { awk -v since="$1" '$2 >= since && $2 - $1 > most { most = $2 - $1 } END { print most + 0 }' "$work/saves"; } # SINCE
not_saved() { awk -v since="$1" '$2 >= since && $4 != "saved" { n++ } END { print n + 0 }' "$work/saves"; }              # SINCE
# Every save in the database, and how often.
in_database() { sql "$1" "SELECT text, count(*) FROM messages WHERE text LIKE 'save-%' GROUP BY text" | sort; } # MACHINE
nothing_lost() { # MACHINE TEXT
    # The people go on, so what they heard comes first.
    cp "$work/saves" "$work/heard"
    expect "$2: every line of the people can be read" 0 "$(grep -cvE "$LINE" "$work/heard" || true)"
    in_database "$1" >"$work/there"
    awk -F '[ |]' 'NR == FNR { there[$1] = $2; next } $4 == "saved" && there[$3] != 1 { n++ } END { print n + 0 }' \
        "$work/there" "$work/heard" >"$work/lost"
    awk -F '[ |]' 'NR == FNR { there[$1] = $2; next } ($4 == "nothing" || $4 == "refused") && $3 in there { n++ } END { print n + 0 }' \
        "$work/there" "$work/heard" >"$work/wrong"
    expect "$2: each of $(grep -c " saved$" "$work/heard") answered saves is there once" 0 "$(<"$work/lost")"
    expect "$2: none that was given back or refused is there, and none is there twice" "0 0" \
        "$(<"$work/wrong") $(awk -F '|' '$2 > 1' "$work/there" | wc -l)"
}
# The data service refuses a person who sends too much in a day (spec 02, "Long lists"). That would look like a
# save that an update refused, so nobody may get there. It counts whatever they ever sent.
nobody_sent_too_much() { # MACHINE
    local most size count sent
    read -r most size <<<"$("$program" limits)"
    IFS='|' read -r count sent <<<"$(sql "$1" 'SELECT max(count), max(size) FROM (
        SELECT count(*), sum(octet_length(text)) AS size FROM messages GROUP BY \"from\") AS each_sender')"
    echo "            one person sent $count messages at most ($most are allowed), and $sent bytes ($size)"
    expect "no save was refused because somebody had sent too much" yes \
        "$([ "$count" -gt 0 ] && [ "$count" -lt "$most" ] && [ "$sent" -lt "$size" ] && echo yes)"
}
address() { vx machine get "$1" --json | jq -er '[.shape.devices[] | select(.kind == "net") | .address][0] // error("no address")'; }
# Our database machines are the ones with 512 MiB. Ask while there is no test world.
live_database() {
    local one
    for one in $(our_ids machine "$RUN"); do
        vx machine get "$one" --json | jq -r 'select([.. | numbers] | any(. == 536870912)) | .id'
    done
}

use_our_vm
nobody_uses_the_vm

part "build, the images, the doorman, and the first start of control"
build -p control --bins --example copy-switch-live
bin=$(target_folder)/debug
program=$bin/examples/copy-switch-live
docker build -q -t "$VIRTAX_REGISTRY_PUSH/postgres:start" "$ROOT/infra/images/postgres" >/dev/null
database_image=$(push postgres:start)
app_image=$(class_app class-app:start)
CONTROL_DOORMAN_KEY=$(random)$(random)
CONTROL_MACHINE_DATABASE_PASSWORD=$(random)$(random)$(random)
export CONTROL_DOORMAN_KEY CONTROL_MACHINE_DATABASE_PASSWORD CONTROL_VIRTAX_KEY=$VIRTAX_API_KEY
doorman "$CONTROL_DOORMAN_KEY" "$DATA"
echo "virtax: $(vx version)"
profile live "$RUN"
"$bin/first-database" "$work/live.json" >"$work/first.said" 2>&1
start_control
ready
stop_control
. "$HERE/copy_switch/$what.sh"
ends
