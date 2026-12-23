#!/usr/bin/env bash
# Puts every machine of the cluster to sleep and wakes them again, and applies
# a changed cluster file in between. See README.md.
#
# Needs the environment of `vm.sh env`, and takes it from there if it is not set.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
DIR=${VIRTAX_VM_DIR:-$HOME/.local/share/virtax-vm}
ASLEEP=$DIR/asleep # the machines that sleep-all put to sleep, one id a line

[ -n "${VIRTAX_API_KEY:-}" ] || eval "$("$HERE/vm.sh" env)"

all() { # PHASE
    vx machine list --phase "$1" --json | jq -r '.machines[].id'
}

# Runs `vx machine $1 ID --wait` for every id on standard input, all at once.
each() {
    local ids=() pids=() id pid failed=0
    mapfile -t ids
    for id in "${ids[@]}"; do
        vx machine "$1" "$id" --wait &
        pids+=($!)
    done
    for pid in "${pids[@]}"; do wait "$pid" || failed=1; done
    return "$failed"
}

sleep_all() {
    local ids
    ids=$(all running; all paused)
    [ -n "$ids" ] || { echo "no machine is awake"; return; }
    # Written first: a run that is cut off still leaves the list for wake-all.
    printf '%s\n' "$ids" >>"$ASLEEP"
    each hibernate <<<"$ids"
}

wake_all() {
    local ids left
    ids=$(sort -u "$ASLEEP" 2>/dev/null || true)
    left=$(comm -12 <(printf '%s\n' "$ids") <(all hibernated | sort))
    if [ -n "$left" ]; then each wake <<<"$left"; else echo "no machine to wake"; fi
    rm -f "$ASLEEP"
}

case "${1:-}" in
sleep-all) sleep_all ;;
wake-all) wake_all ;;
apply) sleep_all && "$HERE/vm.sh" install && wake_all ;;
*) echo "usage: $0 sleep-all|wake-all|apply" >&2; exit 2 ;;
esac
