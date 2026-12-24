#!/usr/bin/env bash
# Does the first data call of a new fork arrive? 50 forks on real virtax, in the VM of infra/, five at a time.
# Nobody else may be using it.
#
#     first-call.sh
#
# The calls go through the real doorman. The test itself (tests/live_first_call.rs) takes the place of
# `control` behind it. It prints one line for each fork, and fails if one first call was lost. However it
# ends, it removes everything of its own. Everything a run says goes into a file in evidence/first-call/results.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/infra/lib.sh"
RUN=first-$(random)
RESULTS=evidence/first-call/results
. "$ROOT/apps/control/tests/in-the-vm.sh"
keep_output first-call
export YOURS_LIVE_CONTROL=127.0.0.1:18110

work=$(mktemp -d)
clean() {
    local code=$?
    trap - EXIT
    nothing_stops_the_cleanup
    clean_vm || code=1
    rm -f "${work:?}"/{doorman,Dockerfile}
    rmdir "${work:?}" || code=1
    [ "$code" = 0 ] && say "all first calls arrived, everything removed" || say "FAILED, see above"
    exit "$code"
}
trap clean EXIT

# Before anything is started, so that a mistake in the code costs no time in the VM.
test=(-p yours-adapter-virtax --test live_first_call)
(cd "$ROOT" && cargo test -q --locked "${test[@]}" --no-run)

use_our_vm
nobody_uses_the_vm
export YOURS_LIVE_MARK=$RUN
YOURS_LIVE_IMAGE=$(class_app class-app:first-call)
export YOURS_LIVE_IMAGE
doorman "$(random)$(random)" "$YOURS_LIVE_CONTROL"
(cd "$ROOT" && cargo test -q --locked "${test[@]}" -- --ignored --nocapture)
