#!/usr/bin/env bash
# `first-database` and `control` themselves, with the `live` profile, on real virtax in the VM of infra/.
# Nobody else may be using the VM.
#
#     live-start.sh cuts       first-database, killed at three places and called again. About a minute
#     live-start.sh control    everything else. One to two minutes
#
# Both programs run on this computer, as they are. The databases and the app are in machines, and the real
# doorman runs in the VM. A person in Chromium signs in and saves something. In the end, golden path 3 is
# played at this `control`. However it ends, it removes everything of its own.
#
# It needs `npm ci --ignore-scripts` in evidence/browser. The screenshots are in evidence/browser/scratch.
# The times are of a nested VM and not for publishing. Everything a run says goes into a file in
# evidence/golden-3/results.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/infra/lib.sh"
what=${1:-}
[ "$what" = cuts ] || [ "$what" = control ] || die "usage: $0 cuts|control"
RUN=start-$(random)
. "$HERE/in-the-vm.sh"
keep_output "start-$what" "$what"
PUBLIC=127.0.0.1:18180
DATA=127.0.0.1:18110

shots=$ROOT/evidence/browser/scratch
[ "$what" = cuts ] || [ -d "$ROOT/evidence/browser/node_modules" ] || die "run npm ci --ignore-scripts in evidence/browser first"
mkdir -p "$shots"
rm -f "$shots/cookies.json"

work=$(mktemp -d)
control=''
clean() {
    local code=$?
    trap - EXIT
    [ -z "$control" ] || { kill -9 "$control" 2>/dev/null || true; wait "$control" 2>/dev/null || true; }
    # A cut that did not work can leave one behind, also one that stands still.
    for file in "$work"/*.pid; do
        [ -e "$file" ] && [ "$(readlink "/proc/$(<"$file")/exe")" = "$bin/first-database" ] && kill -9 "$(<"$file")" || true
    done
    [ "$code" = 0 ] || tail -n 5 "$work"/*.said >&2 || true
    # One that was just starting can be back for a moment after the stop, so there is a second try.
    for mark in "$RUN" $cut_off; do remove_ours "$mark" || remove_ours "$mark" || code=1; done
    clean_vm || code=1
    rm -f "$shots/cookies.json"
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
part() { echo "== $1 (after $SECONDS s)"; }
# A mark ends with the name of the ledger, which is random: yours=MARK.NAME
ours() { # KIND MARK: like `list`, for every ledger with this mark
    local answer
    answer=$(vx "$1" list --json) || return 1
    jq -r --arg mark "$2." '.[] | arrays | .[] | select((.labels.yours // "") | startswith($mark))
        | [.id, .phase // empty, .wanted // empty, .labels.yours] | join(" ")' <<<"$answer"
}
remove_ours() { # MARK
    local kind lines all='' label failed=0
    for kind in machine point disk network; do
        lines=$(ours "$kind" "$1") || { say "cannot list what is left: $kind"; return 1; }
        all+=$lines$'\n'
    done
    for label in $(awk 'NF { print $NF }' <<<"$all" | sort -u); do remove_labelled "yours=$label" || failed=1; done
    return "$failed"
}
our_ids() { ours "$1" "$2" | cut -d ' ' -f 1 | sort; } # KIND MARK
count() { ours "$1" "$2" | grep -c . || true; }        # KIND MARK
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

part "build, and the images"
build -p control --bins --example live-start
bin=$(target_folder)/debug
docker build -q -t "$VIRTAX_REGISTRY_PUSH/postgres:start" "$ROOT/infra/images/postgres" >/dev/null
database_image=$(push postgres:start)
app_image=$(class_app class-app:start)
CONTROL_DOORMAN_KEY=$(random)$(random)
CONTROL_MACHINE_DATABASE_PASSWORD=$(random)$(random)$(random)
export CONTROL_DOORMAN_KEY CONTROL_MACHINE_DATABASE_PASSWORD CONTROL_VIRTAX_KEY=$VIRTAX_API_KEY
[ "$what" = cuts ] || doorman "$CONTROL_DOORMAN_KEY" "$DATA"
echo "virtax: $(vx version)"

the_machine() { ours machine "$RUN-$1"; }                   # NAME: id, phase, wanted, label
has_a_disk() { [ "$(count disk "$RUN-$1")" -gt 0 ]; }       # NAME
has_a_machine() { [ -n "$(the_machine "$1")" ]; }           # NAME
answers() { [ "$(sql "$1" 'SELECT 1')" = 1 ]; }             # MACHINE
waits_for_us() { [ "$(sql "$1" "SELECT count(*) FROM pg_stat_activity WHERE application_name = 'data-service' AND wait_event_type = 'Lock'")" = 1 ]; }
is_locked() { [ "$(sql "$1" "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep'")" = 1 ]; } # MACHINE
at_the_disk() { soon 60 has_a_disk disk; }
at_the_machine() { soon 200 has_a_machine machine; }
at_the_filling() {
    local machine
    soon 200 has_a_machine filling
    # It stands still until nobody can make a table any more. Then it goes on and waits for us.
    kill -STOP "$program"
    machine=$(the_machine filling | cut -d ' ' -f 1)
    soon 60 answers "$machine"
    vx machine exec "$machine" --no-terminal --timeout 40s -- su postgres -c \
        'psql -qc "BEGIN; LOCK TABLE pg_class IN SHARE MODE; SELECT pg_sleep(30)"' >/dev/null 2>&1 &
    soon 20 is_locked "$machine"
    kill -CONT "$program"
    soon 20 waits_for_us "$machine"
}
cut_it_off() { # NAME
    local program code=0
    profile "$1" "$RUN-$1"
    "$bin/first-database" "$work/$1.json" >"$work/$1.said" 2>&1 &
    program=$!
    echo "$program" >"$work/$1.pid"
    "at_the_$1"
    kill -9 "$program" 2>/dev/null || die "$1: it had ended already: $(cat "$work/$1.said")"
    wait "$program" 2>/dev/null || true
    echo "            cut off at the $1, machine '$(the_machine "$1" | cut -d ' ' -f 2,3)' (machines, disks, networks, points: $(things "$RUN-$1"))"
    "$bin/first-database" "$work/$1.json" >"$work/$1.said" 2>&1 || code=$?
    expect "cut off at the $1: the second call makes it" 0 "$code"
    expect "cut off at the $1: one machine, one disk, one network, no point" "1 1 1 0" "$(things "$RUN-$1")"
    expect "cut off at the $1: with the school" "$(jq '.people | length' "$ROOT/contracts/seed.json")" \
        "$(sql "$(the_machine "$1" | cut -d ' ' -f 1)" 'SELECT count(*) FROM people' || true)"
    remove_ours "$RUN-$1"
}
ends() {
    echo "$checks checks, $failed failed, $SECONDS s"
    [ "$failed" = 0 ]
    exit
}
if [ "$what" = cuts ]; then
    cut_off="$RUN-disk $RUN-machine $RUN-filling"
    part "first-database, cut off and called again"
    # The first one alone: the image is new to virtax then. The other two side by side.
    cut_it_off disk
    cut_it_off machine >"$work/machine.lines" 2>&1 &
    one=$!
    code=0
    cut_it_off filling || code=$?
    wait "$one" || code=$?
    cat "$work/machine.lines"
    [ "$code" = 0 ] || die "a cut did not work"
    checks=$((checks + 3)) failed=$((failed + $(grep -c ^FAILED "$work/machine.lines" || true)))
    ends
fi

part "first-database"
profile live "$RUN"
since=$(ms)
"$bin/first-database" "$work/live.json" >"$work/live.said" 2>&1 &
program=$!
is_there() { [ -n "$(ours machine "$RUN")" ]; }
is_running() { ours machine "$RUN" | grep -q ' running '; }
soon 200 is_there
took "$since" "the machine is made"
soon 200 is_running
took "$since" "it runs"
runs_since=$(ms)
database=$(our_ids machine "$RUN")
soon 60 answers "$database"
took "$runs_since" "from there to the first answer of its database (asked through exec, so a bit late)"
wait "$program"
took "$since" "first-database is done"
expect "it names the machine" 1 "$(grep -c "$database" "$work/live.said" || true)"
code=0
"$bin/first-database" "$work/live.json" >"$work/live.said" 2>&1 || code=$?
expect "the second call refuses and names it too" "1 1" "$code $(grep -c "already: $database" "$work/live.said" || true)"
expect "nothing is new" "1 1 1 0" "$(things "$RUN")"

part "control, for the first time, and somebody comes at once"
start_control() {
    "$bin/control" "$work/live.json" >"$work/control.out" 2>"$work/control.said" &
    control=$!
    since=$(ms)
}
is_ready() { grep -q ^ready "$work/control.out" || ! kill -0 "$control" 2>/dev/null; }
ready() {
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
person() { timeout 400 node "$ROOT/evidence/browser/person.js" "http://app.localhost:${PUBLIC##*:}/" "$shots" "$1"; }
somebody() { # STEP TEXT
    local code=0
    person "$1" || code=$?
    expect "a person in Chromium $2" 0 "$code"
}
is_open() { curl -s -o /dev/null "http://$PUBLIC/"; }
start_control
soon 10 is_open
person arrives >"$work/person.said" 2>&1 &
arrives=$!
ready
took "$since" "the first start is ready: it made the school and the base"
code=0
wait "$arrives" || code=$?
expect "a person in Chromium sees that it is starting, and then the sign-in page without doing anything" 0 "$code"
expect "one machine, and two points" "1 2" "$(count machine "$RUN") $(count point "$RUN")"

part "a person in a real browser"
somebody saves "signs in, opens pages of the app and saves a message"
before="$(our_ids machine "$RUN") $(our_ids point "$RUN")"
stop_control

part "the point of the school (point 10 of the copy's list)"
cp "$work/live.ledger" "$work/school.ledger"
school=$(python3 -c 'import json, sqlite3, sys
print(json.loads(sqlite3.connect(sys.argv[1]).execute("SELECT rest FROM bases").fetchone()[0])["school"])' "$work/school.ledger")
frozen=$(vx point get "$school" --json | jq -er '.disks[] | select(.name == "boot") | .disk')
network=$(vx network create --name "$RUN" --label "yours=$RUN" --json | made)
since=$(ms)
copy=$(vx disk copy "$frozen" --name "$RUN" --label "yours=$RUN" --json | made)
vx disk wait "$copy" >/dev/null
machine=$(timeout 60 vx machine create "$copy" --point "$school" --name "$RUN" --label "yours=$RUN" \
    --net "eth0=$network" --egress eth0=none --wait --json | made)
soon 20 answers "$machine"
took "$since" "a machine from the point answers"
expect "the school is in it" "$(jq '.people | length' "$ROOT/contracts/seed.json")" "$(sql "$machine" 'SELECT count(*) FROM people')"
expect "without a message of a real person" "$(jq '.messages | length' "$ROOT/contracts/seed.json")" "$(sql "$machine" 'SELECT count(*) FROM messages')"
expect "and nobody else is connected" 0 \
    "$(sql "$machine" "SELECT count(*) FROM pg_stat_activity WHERE backend_type = 'client backend' AND pid <> pg_backend_pid()")"
remove_labelled "yours=$RUN"

part "control again"
start_control
ready
took "$since" "the second start is ready"
expect "the same machines and the same points" "$before" "$(our_ids machine "$RUN") $(our_ids point "$RUN")"
somebody sees "is still signed in and sees the saved message"
stop_control

part "golden path 3 at this control: two people get the hostile guest as their version"
timeout 120 "$bin/examples/live-start" "$work/live.json" puts-in
start_control
ready
code=0
timeout 100 "$bin/examples/live-start" "$work/live.json" attacks "$PUBLIC" || code=$?
expect "the hostile version gets nothing from control" 0 "$code"
stop_control
part "the same machines with one defence after the other off (not control: it has no switches)"
code=0
timeout 200 "$bin/examples/live-start" "$work/live.json" switches >"$work/switches.said" 2>&1 || code=$?
cat "$work/switches.said"
expect "each defence is why" 0 "$code"

ends
