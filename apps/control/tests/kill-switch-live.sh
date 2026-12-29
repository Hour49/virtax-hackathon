#!/usr/bin/env bash
# The real `control` on real virtax, killed three times in its own switch, in the VM of infra/. Nobody else may be using it.
#
# The class app is updated from release 1 to release 2, without an AI, while people save. The first `kill -9` comes while the
# machine of the live database stands still for its point: the next start has to let it go on, and go back. Then the owner begins again,
# and the second one comes before the mark, after the change of the database: the next start has to go back. The owner begins a last time,
# and the third one comes after the mark, before the saves are let in: the next start has to go forward.
#
# **The script makes each kill hit, and it starts `control` again.** Neither happens by itself. At the first kill it stops
# `control` before it kills it (SIGSTOP), at the other two it holds the database. If the first one comes too late, the run says NOT HIT and
# ends with 1: that is no result about `control`. How: kill_switch/kill.sh. These are three places in the twelve steps of a switch, and
# nothing here says anything about a kill at another one. The owner is a test program that sends the requests of their pages, without a browser. crates/updates/tests/run/crash.rs has them all, on fakes.
#
# TAKE_FACTS is an empty folder, for a run whose last kill is filmed: demo/record/kill-take.sh, started beside this with the same
# folder, types `kill -9` in a terminal, and Cai's page is in a browser (kill_switch/film.sh).
#
# However it ends, it removes everything of its own. Everything a run says goes into a file in evidence/kill-switch/results. The
# times are of a nested VM and not for publishing.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/infra/lib.sh"
[ $# = 0 ] || die "usage: $0"
RUN=kill-$(random)
RESULTS=evidence/kill-switch/results
. "$HERE/in-the-vm.sh"
. "$HERE/live-helpers.sh"
. "$HERE/saves-helpers.sh"
. "$HERE/take-hooks.sh"
take_folder_is_empty
keep_output kill-switch
PUBLIC=127.0.0.1:18180
DATA=127.0.0.1:18110
OWNER=teacher-2 # has no version
PEOPLE="pupil-1 pupil-2 pupil-3 pupil-4 pupil-5 pupil-6 teacher-1 teacher-2"

work=$(mktemp -d)
mkdir "$work/killed"
. "$HERE/kill_switch/kill.sh"
control='' savers=''
clean() {
    local code=$? pid
    trap - EXIT
    nothing_stops_the_cleanup
    # With what the loop of the answers has started: nobody else would end that.
    for pid in $savers $answers ${answers:+$(pgrep -P "$answers")} $holder $events $watcher $control; do kill -9 "$pid" 2>/dev/null || true; done
    [ "$code" = 0 ] || tail -n 6 "$work"/*.said >&2 || true
    # One that was just starting can be back for a moment after the stop, so there is a second try.
    remove_ours "$RUN" || remove_ours "$RUN" || code=1
    clean_vm || code=1
    if [ -n "${KEEP:-}" ]; then cp -r "$work"/{*.said,saves,yes,events.json,killed,live.ledger*} "$KEEP"/ || true; fi
    rm -r "${work:?}"
    take_hears over "$code" || true
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
trap clean EXIT

use_our_vm
nobody_uses_the_vm

part "build, the images, the doorman, and the first start of control"
build_control golden-2-live
bin=$(target_folder)/debug
program=$bin/examples/golden-2-live
docker build -q -t "$VIRTAX_REGISTRY_PUSH/postgres:start" "$ROOT/infra/images/postgres" >/dev/null
database_image=$(push postgres:start)
app_image=$(class_app class-app:start)
next_image=$(class_app class-app:release-2 class-app-v2)
CONTROL_DOORMAN_KEY=$(random)$(random)
CONTROL_MACHINE_DATABASE_PASSWORD=$(random)$(random)$(random)
export CONTROL_DOORMAN_KEY CONTROL_MACHINE_DATABASE_PASSWORD CONTROL_VIRTAX_KEY=$VIRTAX_API_KEY
doorman "$CONTROL_DOORMAN_KEY" "$DATA"
profile live "$RUN"
jq --arg owner "$OWNER" '.owners = [$owner]' "$work/live.json" >"$work/with-owner.json"
mv "$work/with-owner.json" "$work/live.json"
"$bin/first-database" "$work/live.json" >"$work/first.said" 2>&1
start_control
ready
stop_control
# Cai (parent-2) is one of the four. Without an AI his wish can't come along, so he has to keep his old version.
"$program" "$work/live.json" wishes "$ROOT/evidence" 2>"$work/wishes.said"
start_control
ready

part "kill -9 while the machine of the database stands still"
points=$(count point "$RUN")
# Three at a time, one save each 34 seconds: 18 minutes until nobody can take over. A person may send 48 in all.
# What Élia writes is on Cai's page too, above the message that the film shows. In her place Mira saves, who has a version of her
# own too, and writes to pupil-1.
! is_filmed || PEOPLE="pupil-1 pupil-2 teacher-1 pupil-4 pupil-5 pupil-6 teacher-2"
# shellcheck disable=SC2086 # each person is a word
save_with 34000 1 16 3 $PEOPLE
some_saves 3
who=$(people "$(live_database)")
expect "Cai uses his own version" "parent-2|this-week" "$(grep '^parent-2|' <<<"$who")"
begins_and_is_killed_in_the_pause
starts_again
stop_answers
went_on
stands "after the pause" "release-1 t 0 1" same
expect "after the pause: everybody has the version that they had" "$who" "$(people "$live")"
soon 120 is_over 0
expect "after the pause: as many points as before the update" "$points" "$(count point "$RUN")"

part "kill -9 before the mark, with the database changed already"
# shellcheck disable=SC2086
save_with 34000 17 32 3 $PEOPLE
some_saves 3
begins_and_is_killed before switch "release-1 f 1 0"
starts_again
stop_answers
stands "after going back" "release-1 t 0 1" another
expect "after going back: everybody has the version that they had" "$who" "$(people "$live")"
soon 120 is_over 0
expect "after going back: as many points as before the update" "$points" "$(count point "$RUN")"
# The restored database has the trigger too.
sql "$live" "DROP TRIGGER kill_holds ON release; DROP FUNCTION kill_holds()" || die "the first trigger is still there"

part "kill -9 after the mark, before the saves are let in"
kill_gets_ready
# shellcheck disable=SC2086
save_with 34000 33 48 3 $PEOPLE
some_saves 3
begins_and_is_killed after "let saves in" "release-2 f 1 0"
starts_again
stop_answers
stands "after going forward" "release-2 t 1 0" same
take_is_over
soon 120 is_over 0
who=$(people "$live")
stop_control

part "at the end"
echo "            what the owner was asked, in all three updates: $(cat "$work/yes" 2>/dev/null || true)"
nobody_sent_too_much "$live"
case "$(python3 "$HERE/kill_switch/ledger.py" "$work/live.ledger" old this-week)" in
safe) wanted=this-week ;; unsafe) wanted=main ;; *) wanted='what the test of the old version says' ;;
esac
expect "Cai is where the test of his old version says" "parent-2|$wanted" "$(grep '^parent-2|' <<<"$who")"
machines=$(python3 "$HERE/kill_switch/ledger.py" "$work/live.ledger" machines)
left=$(things "$RUN")
expect "virtax has the machines of the ledger, each with one disk and one network" "$machines $machines $machines" "${left% *}"
ends
