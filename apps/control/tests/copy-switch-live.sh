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
# everything of its own. Everything a run says goes into a file in evidence/copy-switch/results. The times
# are of a nested VM and not for publishing.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/infra/lib.sh"
what=${1:-}
[ "$what" = copy ] || [ "$what" = switch ] || die "usage: $0 copy|switch"
RUN=copy-$(random)
RESULTS=evidence/copy-switch/results
. "$HERE/in-the-vm.sh"
. "$HERE/live-helpers.sh"
. "$HERE/saves-helpers.sh"
keep_output "live-$what" "$what"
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
    if [ -n "${KEEP:-}" ]; then cp "$work"/{*.said,saves,live.ledger*} "$KEEP"/ || true; fi
    rm -r "${work:?}"
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
trap clean EXIT

# The program that takes the place of `control`. It gets one line and answers with one.
start_desk() {
    rm -f "$work/desk.in" "$work/desk.out"
    mkfifo "$work/desk.in" "$work/desk.out"
    "$program" "$work/live.json" serves "$work/saves" <"$work/desk.in" >"$work/desk.out" 2>>"$work/desk.said" &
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

start_savers() { # [PAUSE], after start_desk
    # The program in the place of `control` ends when nobody has its input open any more, so they may not have it.
    "$program" saves "$PUBLIC" "$work/saves" "$@" {to_desk}>&- {from_desk}<&- 2>"$work/savers.said" &
    savers=$!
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
