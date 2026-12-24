#!/usr/bin/env bash
# Golden path 2 on real virtax, in the VM of infra/. Nobody else may be using it.
#
# The class app is updated from release 1 to release 2 while people use it. Three of them have a version, with
# code and checks from first test 2: one comes along by itself, the owner decides about one, and one fails
# each try. What each check here would show if something were broken is in docs/specs/05-update-tester.md,
# "Golden path 2 on virtax".
#
# `control` can't start an update yet. So a test program made of its real parts takes its place
# (golden_2/live/), with stand-ins for what is missing (stand_ins.rs): the comparison and the rebuild. It keeps
# everything it says in evidence/golden-2/results. The times are of a nested VM and not for publishing.
#
# FIRST_TEST_2 is the folder `run` of first test 2, for as long as evidence/first-test-2 is not in this branch.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/infra/lib.sh"
[ $# = 0 ] || die "usage: $0"
wishes=${FIRST_TEST_2:-$ROOT/evidence/first-test-2/run}
[ -d "$wishes/wish-01/build-1" ] || die "$wishes is not the folder 'run' of first test 2"
RUN=golden2-$(random)
RESULTS=evidence/golden-2/results
. "$HERE/in-the-vm.sh"
. "$HERE/live-helpers.sh"
. "$HERE/saves-helpers.sh"
keep_output golden-2
PUBLIC=127.0.0.1:18180
DATA=127.0.0.1:18110

work=$(mktemp -d)
control='' desk='' savers='' watcher='' probe='' to_probe=''
clean() {
    local code=$? pid
    trap - EXIT
    for pid in $control $desk $savers $watcher; do kill -9 "$pid" 2>/dev/null || true; done
    stop_probe || true
    [ "$code" = 0 ] || tail -n 6 "$work"/*.said >&2 || true
    # One that was just starting can be back for a moment after the stop, so there is a second try.
    remove_ours "$RUN" || remove_ours "$RUN" || code=1
    clean_vm || code=1
    if [ -n "${KEEP:-}" ]; then cp "$work"/{*.said,saves,seen,memory,found,steps} "$KEEP"/ || true; fi
    rm -r "${work:?}"
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
trap clean EXIT
trap 'exit 143' TERM

# --- the program that takes the place of `control`: it gets one line and answers with one
start_desk() {
    mkfifo "$work/desk.in" "$work/desk.out"
    "$program" "$work/live.json" serves "$wishes" "$work/releases" "$work" \
        <"$work/desk.in" >"$work/desk.out" 2>"$work/desk.said" &
    desk=$!
    exec {to_desk}>"$work/desk.in" {from_desk}<"$work/desk.out"
    hears ready
}
heard=''
hears() { # WORDS: the next line has to have them
    IFS= read -r -t 180 heard <&"$from_desk" || die "no answer from the program: $(tail -3 "$work/desk.said")"
    [[ "$heard" == *"$1"* ]] || die "wanted '$1', got '$heard'"
}
desk() { echo "$*" >&"$to_desk"; hears ''; } # WORDS...

# --- the people
save_with() { # PAUSE FROM TO AT_ONCE PERSON...
    rm -f "$work/saves.stop"
    "$program" saves "$PUBLIC" "$work/saves" "$@" 2>>"$work/savers.said" &
    savers=$!
}
last_seen() { awk -v who="$1" '$3 == who { seen = $4 " " $5 } END { print seen }' "$work/seen"; }           # PERSON
sees() { [ "$(last_seen "$1")" = "page $2" ]; }                                                             # PERSON WHAT
# How often somebody saw something since then, without the last line, which may be half there.
seen_since() { awk -v since="$1" -v who="${2:-}" '$1 >= since && (who == "" || $3 == who) { print $4, $5 }' "$work/seen"; } # SINCE [PERSON]
# How many of the looks since then were anything but these. Without a single look it says so, and not 0.
others_since() { # SINCE KINDS
    local seen
    seen=$(seen_since "$1")
    if [ -z "$seen" ]; then echo "no look at all"; else grep -cvE "^($2) " <<<"$seen" || true; fi
}
kinds() { sort | uniq -c | awk '{ printf "%s%s %s: %d", (NR > 1 ? ", " : ""), $2, $3, $1 }'; }
# "old" and "new" in the order in which this person had them, each change once.
order() { seen_since 0 "$1" | sed -n 's/^page \(old\|new\)-.*/\1/p' | uniq | paste -sd ' '; } # PERSON

# --- the memory of the server, each second: when, MiB in use, MiB that forks hold, MiB of virtax's storage
LOOKS=$(cat <<'REMOTE'
while :; do
    used=$(awk '/^MemTotal/ { t = $2 } /^MemAvailable/ { a = $2 } END { print int((t - a) / 1024) }' /proc/meminfo)
    held=$(sudo ~/live/bin/virtax-module-look held 2>/dev/null | sed 's/.*"in_memory":\([0-9]*\).*/\1/')
    store=$(ps -o rss= -p "$(systemctl show -p MainPID --value virtax-storage)")
    echo "$(date +%s%3N) $used $((${held:-0} / 1048576)) $((store / 1024))"
    # Until the other end goes away.
    code=0
    read -r -t 1 _ || code=$?
    [ "$code" -gt 128 ] || break
done
REMOTE
)
start_probe() {
    exec {to_probe}> >(in_vm "$LOOKS" >"$work/memory" 2>"$work/probe.said")
    probe=$!
}
stop_probe() { if [ -n "$probe" ]; then exec {to_probe}>&-; wait "$probe" 2>/dev/null || true; probe=''; fi; }
memory() { # TEXT: what virtax gave, and what is really in use
    local given machines
    sleep 3
    given=$(vx node get worker-0 --json | jq -er '.memoryGiven / 1048576 | floor')
    machines=$(vx machine list --json | jq '[.[] | arrays | .[] | select(.phase == "running")] | length')
    echo "            memory, $1: $machines machines with $given MiB declared; $(tail -1 "$work/memory" |
        awk '{ printf "in use on the server %d MiB, of that held by machines and points %d, by virtax'"'"'s storage %d", $2, $3, $4 }')"
}

row() { sql "$1" "SELECT concat_ws(' ', (SELECT release FROM release), (SELECT open FROM gate),
    (SELECT count(*) FROM information_schema.columns WHERE table_name = 'messages' AND column_name = 'teacher_only'),
    (SELECT count(*) FROM information_schema.columns WHERE table_name = 'assignments' AND column_name = 'deadline'))"; } # MACHINE
of_wish() { jq -r --arg wish "$1" ".versions[\$wish] | $2" "$work/found" || true; } # WISH FILTER

use_our_vm
nobody_uses_the_vm

part "build, the images, the doorman, and the first start of control"
build -p control --bins --example golden-2-live
bin=$(target_folder)/debug
program=$bin/examples/golden-2-live
docker build -q -t "$VIRTAX_REGISTRY_PUSH/postgres:start" "$ROOT/infra/images/postgres" >/dev/null
database_image=$(push postgres:start)
app_image=$(class_app class-app:start)
next_image=$(class_app class-app:release-2 class-app-v2)
mkdir "$work/releases"
touch "$work/seen"
"$ROOT/releases/make" --to "$work/releases" --image "release-1=$app_image" --image "release-2=$next_image"
CONTROL_DOORMAN_KEY=$(random)$(random)
CONTROL_MACHINE_DATABASE_PASSWORD=$(random)$(random)$(random)
export CONTROL_DOORMAN_KEY CONTROL_MACHINE_DATABASE_PASSWORD CONTROL_VIRTAX_KEY=$VIRTAX_API_KEY
doorman "$CONTROL_DOORMAN_KEY" "$DATA"
start_probe
memory "before anything of ours is there"
profile live "$RUN"
"$bin/first-database" "$work/live.json" >"$work/first.said" 2>&1
start_control
ready
stop_control

part "three people have a version, and one has none"
start_desk
desk wishes
echo "            $heard"
"$program" watches "$PUBLIC" "$work/seen" 2>"$work/watcher.said" &
watcher=$!
for who in teacher-1 parent-1 parent-2; do soon 60 sees "$who" old-with-wish-says-nothing; done
soon 60 sees teacher-2 old-plain-says-nothing
echo "            each sees the old release, three with their wish and one without"
save_with 800 1 25 3 teacher-1 pupil-1 pupil-2 teacher-2 pupil-6
away=save-pupil-1-1
is_saved() { grep -q " $away saved\$" "$work/saves" 2>/dev/null; }
soon 60 is_saved
expect "the parent puts a message away with their version" "put away" "$("$program" puts-away "$PUBLIC" "$away")"
some_saves 4
before=$(things "$RUN")
echo "            machines, disks, networks, points: $before"
memory "before the update"

part "the owner begins the update"
begun=$(ms) stands='' copied='' asked='' switching='' measured=0
desk begin release-2
echo "            $heard"
expect "it has begun" yes "$([[ "$heard" == "Ok("* ]] && echo yes)"
end=$(($(ms) + 45 * 60 * 1000))
while :; do
    [ "$(ms)" -lt "$end" ] || die "the update takes longer than 45 minutes: $stands"
    desk stands
    if [ "$heard" != "$stands" ]; then
        stands=$heard
        took "$begun" "$stands"
    fi
    case "$stands" in
    Planned* | '') ;;
    *) if [ -z "$copied" ]; then
        copied=$(ms)
        some_saves 4
        stop_savers
        echo "            a save during the copy waited $(longest "$begun")"
        expect "nobody who saved during the copy was refused" 0 "$(not_saved "$begun")"
        # Two people save now and then while the versions are tested.
        save_with 15000 1 40 1 pupil-3 pupil-4
    fi ;;
    esac
    if [ -e "$work/holds" ]; then
        measured=$((measured + 1))
        echo "            the five worlds of a comparison: $(<"$work/holds")"
        memory "with the five worlds, the live system and three versions"
        rm "$work/holds"
        touch "$work/goes-on"
    fi
    case "$stands" in
    *" asks-the-owner "*)
        [ -z "$asked" ] || die "it asks a second time"
        asked=$stands
        expect "it asks about one version only" "Migrated asks-the-owner put-away" "$stands"
        for who in teacher-1 parent-1 parent-2; do expect "$who still sees their old version" "page old-with-wish-says-nothing" "$(last_seen "$who")"; done
        desk found
        echo "$heard" >"$work/found"
        stop_savers
        save_with 1500 26 40 3 teacher-1 pupil-1 pupil-2 teacher-2 pupil-6 pupil-5
        some_saves 6
        switching=$(ms)
        desk says yes
        expect "the owner says yes" "Ok(())" "$heard"
        ;;
    *" over "*) break ;;
    esac
    sleep 0.3
done
expect "it has switched, and everything is cleared up" "Done over Switched" "$stands"
expect "the owner was asked, and two versions were compared" "yes 2" "${asked:+yes} $measured"
some_saves 6
# Without a question to the owner nobody marked the moment of the switch.
switching=${switching:-$begun}
echo "            a save during the switch waited $(longest "$switching")"
stop_savers

part "what became of the three versions"
desk found
echo "$heard" >"$work/found"
jq -c . "$work/found"
echo "            what failed, with the page (from the start of the program, how long it took):"
grep -E 'FAILED|no result' "$work/steps" | sed 's/^/            /' || true
expect "missed-deadlines passed by itself, at its first try" "1 passed passed passed null" "$(of_wish missed-deadlines \
    '[.tries.number, (.tries.last.built | .found.own_check, .found.owner_checks, .found.comparison, .owner)] | map(tostring) | join(" ")')"
expect "put-away passed its checks, and the owner decided" "1 passed passed looks_different true" "$(of_wish put-away \
    '[.tries.number, (.tries.last.built | .found.own_check, .found.owner_checks, .found.comparison, .owner.is_fine)] | map(tostring) | join(" ")')"
expect "what the parent had put away was found by the new version" passed "$(of_wish put-away '.tries.last.built.records_of["parent-1"]')"
expect "this-week failed its own check at the third try" "3 failed" "$(of_wish this-week '"\(.tries.number) \(.tries.last.built.found.own_check)"')"
safety=$(of_wish this-week '.old_version.safety')
echo "            the old build of this-week, with the new data beside the new app: $safety"
case "$safety" in
safe) stays=this-week shows=old-with-wish-says-nothing ;;
unsafe) stays=main shows=new-plain-says-why ;;
*) stays='safe or unsafe' shows='' ;;
esac
desk uses teacher-1; expect "teacher-1 has the new version of their wish" new-missed-deadlines "$heard"
desk uses parent-1; expect "parent-1 has the new version of theirs" new-put-away "$heard"
desk uses parent-2; expect "parent-2 is where the test of the old version says" "$stays" "$heard"
desk uses teacher-2; expect "teacher-2 is on the main app" main "$heard"

part "what people see"
switched=$(ms)
sleep 10
for one in teacher-1:new-with-wish-says-nothing parent-1:new-with-wish-says-nothing parent-2:$shows teacher-2:new-plain-says-nothing; do
    who=${one%%:*}
    # In a shell of its own: the checks after it have to run also if this one fails.
    (soon 60 sees "$who" "${one#*:}") || true
    expect "$who sees" "page ${one#*:}" "$(last_seen "$who")"
    case "$who:$safety" in parent-2:safe) wanted=old ;; *) wanted='old new' ;; esac
    expect "$who had each release once, in this order" "$wanted" "$(order "$who")"
done
expect "the message is still away, and the others are there" away "$("$program" still-away "$PUBLIC" "$away")"
touch "$work/seen.stop"
wait "$watcher"
watcher=''
echo "            in the whole run: $(seen_since 0 | kinds)"
echo "            since the owner's yes: $(seen_since "$switching" | kinds)"
echo "            the longest wait for a page was $(awk '$2 - $1 > most { most = $2 - $1 } END { print most }' "$work/seen") ms"
expect "nobody saw a broken page" 0 "$(others_since 0 'page|asked-to-wait|asked-to-open-again')"
expect "after the switch, nobody was asked to wait or to open it again" 0 "$(others_since "$switched" page)"

part "the database, and what is left"
database=$(live_database)
expect "there is one database: no test world is left" 1 "$(wc -w <<<"$database")"
expect "release 2 is live, its gate is open, and its change was done" "release-2 t 1 0" "$(row "$database")"
nothing_lost "$database" "at the end"
nobody_sent_too_much "$database"
echo "            machines, disks, networks, points: $(things "$RUN"), before the update $before"
expect "as many machines, disks and networks as before" "${before% *}" "$(things "$RUN" | cut -d ' ' -f 1-3)"
memory "after the update"
end_desk() { exec {to_desk}>&-; wait "$desk"; desk=''; exec {from_desk}<&-; }
end_desk
stop_probe
awk '{ if ($2 > a) { a = $2; at = $1 } if ($3 > b) b = $3 } NR == 1 { first = $1 } END {
    printf "            the memory in %d looks: at most %d MiB in use on the server, %d s after the first look, and at most %d MiB held\n", NR, a, (at - first) / 1000, b }' "$work/memory"
ends
