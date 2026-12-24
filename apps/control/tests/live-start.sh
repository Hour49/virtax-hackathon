#!/usr/bin/env bash
# `first-database` and `control` themselves, with the `live` profile, on real virtax in the VM of infra/.
# Nobody else may be using the VM.
#
# Both programs run on this computer, as they are. The databases and the app are in machines, and the real
# doorman runs in the VM. However it ends, it removes everything of its own.
#
# The times are of a nested VM and not for publishing.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/infra/lib.sh"
RUN=start-$(random)
. "$HERE/in-the-vm.sh"
PUBLIC=127.0.0.1:18180
DATA=127.0.0.1:18110

work=$(mktemp -d)
control=''
clean() {
    local code=$?
    trap - EXIT
    [ -z "$control" ] || { kill -9 "$control" 2>/dev/null || true; wait "$control" 2>/dev/null || true; }
    [ "$code" = 0 ] || tail -n 5 "$work"/*.said >&2 || true
    # The runs that get cut off have marks of their own.
    for name in $cut_off; do
        remove_labelled "yours=$RUN-$name" || remove_labelled "yours=$RUN-$name" || code=1
    done
    clean_vm || code=1
    rm -r "${work:?}"
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
cut_off=''
trap clean EXIT

checks=0 failed=0
expect() { # TEXT WANTED GOT
    checks=$((checks + 1))
    if [ "$2" = "$3" ]; then echo "    ok  $1"; else echo "FAILED  $1: wanted '$2', got '$3'"; failed=$((failed + 1)); fi
}
ms() { date +%s%3N; }
took() { printf '%7d ms  %s\n' $(($(ms) - $1)) "$2"; } # SINCE TEXT
count() { ids "$1" --label "yours=$2" | grep -c . || true; } # KIND MARK
things() { echo "$(count machine "$1") $(count disk "$1") $(count network "$1") $(count point "$1")"; } # MARK
sql() { vx machine exec "$1" --no-terminal --timeout 10s -- su postgres -c "psql -qAtc \"$2\"" 2>/dev/null; } # MACHINE SQL
# soon SECONDS COMMAND...: until it says yes.
soon() {
    local end=$(($(ms) + $1 * 1000))
    shift
    until "$@"; do [ "$(ms)" -lt "$end" ] || die "not in time: $*"; sleep 0.05; done
}
profile() { # NAME MARK: a profile of its own, with a ledger of its own
    jq --arg ledger "$work/$1.ledger" --arg mark "$2" --arg app "$app_image" --arg database "$database_image" \
        --arg public "$PUBLIC" --arg data "$DATA" '.ledger_file = $ledger | .virtax_mark = $mark
        | .app_image = $app | .database_image = $database | .public_address = $public | .data_address = $data' \
        "$ROOT/apps/control/profiles/live.json" >"$work/$1.json"
}

use_our_vm
nobody_uses_the_vm

echo "== build, and the images"
build -p control --bins
bin=$(target_folder)/debug
docker build -q -t "$VIRTAX_REGISTRY_PUSH/postgres:start" "$ROOT/infra/images/postgres" >/dev/null
database_image=$(push postgres:start)
app_image=$(class_app class-app:start)
CONTROL_DOORMAN_KEY=$(random)$(random)
CONTROL_MACHINE_DATABASE_PASSWORD=$(random)$(random)$(random)
export CONTROL_DOORMAN_KEY CONTROL_MACHINE_DATABASE_PASSWORD CONTROL_VIRTAX_KEY=$VIRTAX_API_KEY
doorman "$CONTROL_DOORMAN_KEY" "$DATA"
echo "virtax: $(vx version)"

echo "== first-database, cut off and called again"
the_machine() { list machine --label "yours=$RUN-$1"; }     # NAME: id, phase, wanted
has_a_disk() { [ "$(count disk "$RUN-$1")" -gt 0 ]; }       # NAME
has_a_machine() { [ -n "$(the_machine "$1")" ]; }           # NAME
runs() { the_machine "$1" | grep -q ' running '; }          # NAME
answers() { [ "$(sql "$1" 'SELECT 1')" = 1 ]; }             # MACHINE
waits_for_us() { [ "$(sql "$machine" "SELECT count(*) FROM pg_stat_activity WHERE application_name = 'data-service' AND wait_event_type = 'Lock'")" = 1 ]; }
at_the_disk() { soon 60 has_a_disk disk; }
at_the_machine() { soon 200 has_a_machine machine; }
at_the_filling() {
    soon 200 runs filling
    machine=$(the_machine filling | cut -d ' ' -f 1)
    # Nobody makes a table while this holds. It tries until the database answers, sooner than we do.
    vx machine exec "$machine" --no-terminal --timeout 40s -- su postgres -c \
        'until psql -qc "BEGIN; LOCK TABLE pg_class IN SHARE MODE; SELECT pg_sleep(30)"; do :; done' >/dev/null 2>&1 &
    soon 20 waits_for_us
}
for name in disk machine filling; do
    cut_off+=" $name"
    profile "$name" "$RUN-$name"
    "$bin/first-database" "$work/$name.json" >"$work/$name.said" 2>&1 &
    program=$!
    "at_the_$name"
    left=$(the_machine "$name")
    kill -9 "$program" 2>/dev/null || die "$name: it had ended already: $(cat "$work/$name.said")"
    wait "$program" 2>/dev/null || true
    echo "            cut off at the $name, with '${left#* }' (machines, disks, networks, points: $(things "$RUN-$name"))"
    code=0
    "$bin/first-database" "$work/$name.json" >"$work/$name.said" 2>&1 || code=$?
    expect "cut off at the $name: the second call makes it" 0 "$code"
    expect "cut off at the $name: one machine, one disk, one network, no point" "1 1 1 0" "$(things "$RUN-$name")"
    expect "cut off at the $name: with the school" "$(jq '.people | length' "$ROOT/contracts/seed.json")" \
        "$(sql "$(the_machine "$name" | cut -d ' ' -f 1)" 'SELECT count(*) FROM people' || true)"
    remove_labelled "yours=$RUN-$name"
done

echo "== first-database"
profile live "$RUN"
since=$(ms)
"$bin/first-database" "$work/live.json" >"$work/live.said" 2>&1 &
program=$!
ours() { list machine --label "yours=$RUN"; }
is_there() { [ -n "$(ours)" ]; }
is_running() { ours | grep -q ' running '; }
soon 200 is_there
took "$since" "the machine is made"
soon 200 is_running
took "$since" "it runs"
database=$(ours | cut -d ' ' -f 1)
soon 60 answers "$database"
took "$since" "its database answers (asked through exec, so a bit late)"
wait "$program"
took "$since" "first-database is done"
expect "it names the machine" 1 "$(grep -c "$database" "$work/live.said" || true)"
code=0
"$bin/first-database" "$work/live.json" >"$work/live.said" 2>&1 || code=$?
expect "the second call refuses and names it too" "1 1" "$code $(grep -c "already: $database" "$work/live.said" || true)"
expect "nothing is new" "1 1 1 0" "$(things "$RUN")"

echo "== control"
start_control() {
    "$bin/control" "$work/live.json" >"$work/control.out" 2>"$work/control.said" &
    control=$!
    since=$(ms)
    is_ready() { grep -q ^ready "$work/control.out" || ! kill -0 "$control" 2>/dev/null; }
    soon 600 is_ready
    grep -q ^ready "$work/control.out" || die "control ended: $(cat "$work/control.said")"
}
stop_control() {
    since=$(ms)
    kill -TERM "$control"
    code=0
    wait "$control" || code=$?
    control=''
    took "$since" "control stopped"
    expect "control stopped cleanly" 0 "$code"
}
start_control
took "$since" "the first start is ready: it made the school and the base"
expect "one machine, and two points" "1 2" "$(count machine "$RUN") $(count point "$RUN")"
points=$(ids point --label "yours=$RUN" | sort)
stop_control
start_control
took "$since" "the second start is ready"
expect "the same machine and the same points" "$database $points" "$(ids machine --label "yours=$RUN") $(ids point --label "yours=$RUN" | sort)"
stop_control

echo "$checks checks, $failed failed"
[ "$failed" = 0 ]
