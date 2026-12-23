#!/usr/bin/env bash
# Puts every machine of our VM to sleep and wakes them again, and applies a
# changed cluster file in between. See README.md.
set -euo pipefail
. "$(dirname "$0")/lib.sh"

DIR=${VIRTAX_VM_DIR:-$HOME/.local/share/virtax-vm}
ASLEEP=$DIR/asleep # the machines that sleep-all put to sleep, one id a line

use_our_vm

in_phase() { # PATTERN : the ids of the machines in such a phase
    local machines
    machines=$(list machine) || return 1
    awk -v phase="^($1)$" 'NF == 1 {exit 1} $2 ~ phase {print $1}' <<<"$machines"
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
    local awake
    awake=$(in_phase 'running|paused') || die "cannot tell which machines are awake"
    [ -n "$awake" ] || { echo "no machine is awake"; return; }
    # Written first: a run that is cut off still leaves the list for wake-all.
    printf '%s\n' "$awake" >>"$ASLEEP" || die "cannot write $ASLEEP"
    each hibernate <<<"$awake" || die "a machine did not go to sleep"
    awake=$(in_phase 'running|paused') || die "cannot tell whether every machine is asleep"
    [ -z "$awake" ] || die "still awake: $awake"
}

wake_all() {
    local ours asleep left
    [ -e "$ASLEEP" ] || { echo "no machine to wake"; return; }
    ours=$(sort -u "$ASLEEP") || die "cannot read $ASLEEP"
    asleep=$(in_phase hibernated) || die "cannot tell which machines are asleep; $ASLEEP is kept"
    left=$(both "$ours" "$asleep")
    if [ -n "$left" ]; then
        each wake <<<"$left" || die "a machine did not wake; $ASLEEP is kept"
        asleep=$(in_phase hibernated) || die "cannot tell whether every machine is awake; $ASLEEP is kept"
        left=$(both "$ours" "$asleep")
        [ -z "$left" ] || die "still asleep: $left; $ASLEEP is kept"
    else
        echo "no machine to wake"
    fi
    rm -f "${ASLEEP:?}"
}

both() { # LINES LINES : the lines that are in both
    awk 'NR == FNR {first[$0]; next} $0 != "" && $0 in first' <(printf '%s\n' "$1") <(printf '%s\n' "$2")
}

case "${1:-}" in
sleep-all) sleep_all ;;
wake-all) wake_all ;;
apply)
    sleep_all
    "$INFRA/vm.sh" install
    wake_all
    ;;
*) echo "usage: $0 sleep-all|wake-all|apply" >&2; exit 2 ;;
esac
