#!/usr/bin/env bash
# "Everybody goes home" on real virtax, in the VM of infra/. Nobody else may be using it.
#
# Four people have a machine of their own. Nobody clicks any more, and our rule puts all four to sleep. Then one after
# the other comes back and has to find their wish and their last save. README.md beside this has the rules for red.
# Memory is written down and never judged. No AI is asked.
#
# TAKE_FACTS is an empty folder, for a run in which Cai's return is filmed: film.sh beside this says what the run and the take
# write there. Every check of the run stays.
# KEEP is a folder for the ledger, the saves and what each program said. Without it they go with the work folder.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
# shellcheck source=../../infra/lib.sh
. "$ROOT/infra/lib.sh"
[ $# = 0 ] || die "usage: $0"
# Whoever has the computer for a live run says so in this file, and holds its lock. LIVE_RUN_HOLDER is set by whoever
# starts this script under their own sign.
SIGN=${LIVE_RUN_SIGN:-/data/virtax/live-run-waits}
if [ -s "$SIGN" ] && ! flock -n "$SIGN" true && ! grep -qxF "holder ${LIVE_RUN_HOLDER:-nobody}" "$SIGN"; then
    die "another live run has this computer: $(<"$SIGN")"
fi
RUN=home-$(random)
RESULTS=evidence/everybody-home/results
TESTS=$ROOT/apps/control/tests
# shellcheck source=../../apps/control/tests/in-the-vm.sh
. "$TESTS/in-the-vm.sh"
# shellcheck source=../../apps/control/tests/live-helpers.sh
. "$TESTS/live-helpers.sh"
# shellcheck source=../../apps/control/tests/saves-helpers.sh
. "$TESTS/saves-helpers.sh"
# shellcheck source=film.sh
. "$ROOT/evidence/everybody-home/film.sh"
# shellcheck source=../../apps/control/tests/take-hooks.sh
. "$TESTS/take-hooks.sh"
take_folder_is_empty
keep_output everybody-home
PUBLIC=127.0.0.1:18180
DATA=127.0.0.1:18110
PEOPLE=(parent-1 parent-2 pupil-3 teacher-1) # as `sort` has them
CAI=parent-2
BACK=("$CAI" parent-1 pupil-3 teacher-1) # Cai is the first, so in a film one leaf wakes while the others sleep
OWNER=teacher-2 # has no version. Without an owner the map and the tree are there for nobody

work=$(mktemp -d)
control='' desk='' savers=''
clean() {
    local code=${1:-$?}
    nothing_stops_the_cleanup
    trap - EXIT
    [ -z "$savers" ] || kill -9 "$savers" 2>/dev/null || true
    # `golden-2-live` ends with its input.
    [ -z "${to_desk:-}" ] || exec {to_desk}>&-
    [ -z "$control" ] || kill -TERM "$control" 2>/dev/null || true
    # shellcheck disable=SC2086 # nothing at all, if it does not run
    ends_by_itself 30 $control $desk
    [ "$code" = 0 ] || tail -n 6 "$work"/*.said >&2 || true
    # One that was just starting can be back for a moment after the stop, so there is a second try.
    remove_ours "$RUN" || remove_ours "$RUN" || code=1
    clean_vm || code=1
    if [ -n "${KEEP:-}" ]; then cp "$work"/{*.said,saves,steps,memory.*,live.ledger*} "$KEEP"/ || true; fi
    rm -r "${work:?}"
    take_hears over "$code" || true
    if [ "$code" = 0 ]; then say "all checks passed, everything removed"; else say "FAILED, see above"; fi
    exit "$code"
}
trap clean EXIT

# --- `control`, in a program that also answers questions about its ledger: one line in, one line out
start_desk() {
    mkfifo "$work/desk.in" "$work/desk.out"
    "$program" "$work/live.json" serves "$work/steps" <"$work/desk.in" >"$work/desk.out" 2>"$work/desk.said" &
    desk=$!
    exec {to_desk}>"$work/desk.in" {from_desk}<"$work/desk.out"
    local ready
    IFS= read -r -t 600 ready <&"$from_desk" && [ "$ready" = ready ] || die "control did not start"
}
# The machines that our ledger has for these people, as PERSON=WHAT, sorted.
in_our_records() { # WHAT: a field of the row
    local rows
    echo machines >&"$to_desk"
    IFS= read -r -t 180 rows <&"$from_desk" || die "no answer about the machines"
    jq -r --arg what "$1" '.[] | (.purpose | objects | .app | objects | select(.kind == "private") | .person) + "=" + .[$what]' <<<"$rows" |
        sort | paste -sd ' '
}

# --- what virtax's own list says about the four machines
declare -A id
stand() {
    local lines who its all=''
    lines=$(list machine) || { echo no-answer; return 1; }
    for who in "${PEOPLE[@]}"; do
        # One that was asked to wake still says "hibernated" for a while.
        its=$(awk -v id="${id[$who]}" '$1 == id { print ($2 == $3 ? $2 : $2 "->" $3) }' <<<"$lines")
        all+="$who=${its:-gone} "
    done
    echo "${all% }"
}
stands_if_awake() { # PERSON...: what `stand` has to say if these machines run, and the others sleep
    local who all=''
    for who in "${PEOPLE[@]}"; do
        if [[ " $* " == *" $who "* ]]; then all+="$who=running "; else all+="$who=hibernated "; fi
    done
    echo "${all% }"
}
settles() { # WANTED COMMAND...: asks some more times, because a change takes a moment. Gives the last answer
    local wanted=$1 now=''
    shift
    for _ in {1..20}; do
        now=$("$@") || true
        [ "$now" != "$wanted" ] || break
        sleep 1
    done
    echo "$now"
}
stays() { # WANTED: `stand` gives this, and goes on giving it. A machine can wake a moment after somebody else's visit
    local now
    now=$(settles "$1" stand)
    for _ in {1..10}; do
        [ "$now" = "$1" ] || break
        sleep 1
        now=$(stand) || true
    done
    echo "$now"
}

# --- the memory: what virtax holds for machines and points, what the whole server uses, and what virtax's storage uses
LOOK=$(cat <<'REMOTE'
set -euo pipefail
awk '/^MemTotal/ { t = $2 } /^MemAvailable/ { a = $2 } END { printf "%s %s ", t, a }' /proc/meminfo
sudo ~/live/bin/virtax-module-look held | tr -d '\n'
REMOTE
)
memory() { # NAME WHEN: five looks. It fails if a number is missing, and never takes that for a 0
    local look answer held stored
    for look in 1 2 3 4 5; do
        [ "$look" = 1 ] || sleep 1
        answer=$(in_vm "$LOOK" </dev/null) || return 1
        [[ $answer =~ ^([0-9]+)\ ([0-9]+)\ (\{.*\})$ ]] || return 1
        answer=$(((BASH_REMATCH[1] - BASH_REMATCH[2]) * 1024))
        held=$(jq -er '.in_memory | numbers' <<<"${BASH_REMATCH[3]}") || return 1
        stored=$(vx cluster pool --json | jq -er '[.volumes[].used] | if all(type == "number") then add else error("no number") end') || return 1
        echo "            memory, $2, look $look: held $held, used $answer, stored $stored bytes"
        echo "$held $answer $stored" >>"$work/memory.$1"
    done
}
expect_memory() { # NAME WHEN
    local read=yes
    memory "$1" "$2" || read='no, a number is missing'
    expect "the memory was read five times, $2" yes "$read"
}
of_five() { cut -d ' ' -f "$2" "$work/memory.$1" | sort -n | sed -n "$3p"; } # NAME COLUMN PLACE: 1 is the lowest look, 3 the middle
# The looks of both times have to lie apart, by at least what one fork takes in this measure (README.md, fixed before the run).
compare() { # COLUMN MARGIN_MIB TEXT
    local when all='' said="No clear change"
    for when in awake asleep back; do
        all+="$(($(of_five $when "$1" 3) >> 20)) MiB $when ($(($(of_five $when "$1" 1) >> 20)) to $(($(of_five $when "$1" 5) >> 20))), "
    done
    if [ $(($(of_five awake "$1" 1) - $(of_five asleep "$1" 5))) -ge $(($2 << 20)) ]; then said="It fell"; fi
    if [ $(($(of_five asleep "$1" 1) - $(of_five awake "$1" 5))) -ge $(($2 << 20)) ]; then said="It rose"; fi
    echo "            $3: ${all%, }. $said while they slept"
}

use_our_vm
nobody_uses_the_vm
part "can the memory be read"
memory empty "nothing of ours is there" || die "the memory can't be read: is virtax-module-look in the VM? spikes/live/setup.sh puts it there"

part "build, the images, the doorman, and the first start of control"
# Both examples first: the programs that `build_control` makes last have no fakes in them.
build -p control --example everybody-home-live
build_control golden-2-live
bin=$(target_folder)/debug
program=$bin/examples/golden-2-live
home=$bin/examples/everybody-home-live
read -r sleeps every <<<"$("$home" times)"
docker build -q -t "$VIRTAX_REGISTRY_PUSH/postgres:start" "$ROOT/infra/images/postgres" >/dev/null
database_image=$(push postgres:start)
app_image=$(class_app class-app:start)
CONTROL_DOORMAN_KEY=$(random)$(random)
CONTROL_MACHINE_DATABASE_PASSWORD=$(random)$(random)$(random)
export CONTROL_DOORMAN_KEY CONTROL_MACHINE_DATABASE_PASSWORD CONTROL_VIRTAX_KEY=$VIRTAX_API_KEY
profile live "$RUN"
jq --arg owner "$OWNER" '.owners = [$owner]' "$work/live.json" >"$work/with-owner.json"
mv "$work/with-owner.json" "$work/live.json"
[ "$(jq -r .ai "$work/live.json")" = off ] || die "the AI has to be off in this run"
doorman "$CONTROL_DOORMAN_KEY" "$DATA"
"$bin/first-database" "$work/live.json" >"$work/first.said" 2>&1
start_control
ready
stop_control

part "four people have a version, and people save"
"$program" "$work/live.json" wishes "$ROOT/evidence" 2>"$work/wishes.said"
start_desk
touch "$work/saves"
"$program" saves "$PUBLIC" "$work/saves" 3000 1 40 3 teacher-1 pupil-1 pupil-3 2>"$work/savers.said" &
savers=$!
saved_twice() {
    local who
    for who in teacher-1 pupil-1 pupil-3; do
        [ "$(grep -c " save-$who-[0-9]* saved\$" "$work/saves")" -ge 2 ] || return 1
    done
}
soon 120 saved_twice
stop_savers
last_save() { sed -n "s/^.* \(save-$1-[0-9]*\) saved\$/\1/p" "$work/saves" | tail -1; } # PERSON
away=$(last_save pupil-1)
expect "parent-1 puts the last message of pupil-1 away" "put away" "$("$program" puts-away "$PUBLIC" "$work/saves" "$away" 2>"$work/away.said")"
# parent-2 can't send anything, so they look for the last message of their child, pupil-3.
declare -A last=([parent-1]="away $away" [parent-2]="there $(last_save pupil-3)" [pupil-3]="there $(last_save pupil-3)" [teacher-1]="there $(last_save teacher-1)")
comes() { # PERSON: what they find
    # shellcheck disable=SC2086 # two words
    "$home" visits "$PUBLIC" "$1" ${last[$1]} 120 2>>"$work/visits.said" || echo "the test program failed"
}
home_gets_ready
declare -A came_at
for who in "${PEOPLE[@]}"; do
    came_at[$who]=$(ms)
    expect "$who finds their wish and their save" "wish and save" "$(comes "$who")"
done

machines=$(in_our_records id)
expect "each of the four has one machine" "${PEOPLE[*]}" "$(tr ' ' '\n' <<<"$machines" | cut -d = -f 1 | paste -sd ' ')"
[ "$failed" = 0 ] || die "it is wrong before anybody sleeps"
for one in $machines; do id[${one%%=*}]=${one#*=}; done
echo "            their machines: $machines"
all_awake=$(stands_if_awake "${PEOPLE[@]}")
expect_memory awake "all four are awake"
expect "virtax's list, after that" "$all_awake" "$(stand)"

part "nobody asks for a page"
# The rule counts from the last visit, and `control` looks at it once in `every` seconds.
limit=$((sleeps + 3 * every)) since=$(ms)
all_asleep=$(stands_if_awake)
while :; do
    now=$(stand) || die "virtax gave no list of its machines"
    [[ $now != *=gone* ]] || die "a machine is gone and does not sleep: $now"
    for one in $now; do
        # `control` counts in whole seconds, so it can be one second early.
        [ "${one#*=}" = running ] || [ $(($(ms) - came_at[${one%%=*}])) -ge $(((sleeps - 1) * 1000)) ] ||
            die "a machine sleeps before the time of our rule: $now"
    done
    [ "$now" != "$all_asleep" ] || break
    [ $(($(ms) - since)) -lt $((limit * 1000)) ] || die "not everybody sleeps in time: $now"
    sleep 5
done
expect "virtax's list" "$all_asleep" "$now"
sleeping=${all_asleep//hibernated/sleeping}
expect "our own records say so too" "$sleeping" "$(settles "$sleeping" in_our_records state)"
expect_memory asleep "all four sleep"
expect "virtax's list, after that" "$all_asleep" "$(stand)"

part "one after the other comes back"
pointer_wakes_cai
came=()
for who in "${BACK[@]}"; do
    since=$(ms)
    found=$(comes "$who")
    echo "            $who had their pages after $(($(ms) - since)) ms"
    expect "$who finds their wish and their save, back again" "wish and save" "$found"
    came+=("$who")
    wanted=$(stands_if_awake "${came[@]}")
    expect "after the visit of $who, virtax's list" "$wanted" "$(stays "$wanted")"
    # In the film only Cai's leaf wakes.
    [ "$who" != "$CAI" ] || take_is_over
done
expect_memory back "all four are back"

part "what is left"
expect "everybody has the machine from before" "$machines" "$(in_our_records id)"
database=$(live_database)
nothing_lost "$database" "at the end"
if [ "$failed" = 0 ]; then
    compare 1 8 "held by machines and points"
    compare 2 22 "used on the whole server"
    compare 3 64 "virtax's storage"
fi
exec {to_desk}>&-
wait "$desk"
desk=''
ends
