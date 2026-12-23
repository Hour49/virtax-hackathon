#!/usr/bin/env bash
# How many forks fit on the server: starts forks of one small machine until
# virtax refuses one, says why, and removes them all. MEMORY sets their size.
#
# The forks do nothing, so this finds virtax's own limit. Forks that do real
# work use more memory, and then fewer may fit.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
[ -n "${VIRTAX_API_KEY:-}" ] || eval "$("$HERE/vm.sh" env)"
MEMORY=${MEMORY:-512M}
MOST=${MOST:-64}
RUN=room-$(date +%s)
LABEL=room=$RUN

ids() { vx "$1" list --label "$LABEL" --json | jq -r '.[][].id'; }
clean() {
    local id
    for id in $(ids machine); do
        { vx machine stop "$id" --force --wait; vx machine remove "$id" --disks all; } >/dev/null 2>&1 &
    done
    wait
    for id in $(ids point); do vx point remove "$id" >/dev/null; done
    for id in $(ids disk); do vx disk remove "$id" >/dev/null; done
    for id in $(ids network); do vx network remove "$id" >/dev/null; done
}
trap clean EXIT

memory() { vx node get worker-0 | grep -E 'Memory( in use| given)?:' | tr -s ' ' | paste -sd';'; }

net=$(vx network create --name "$RUN" --label "$LABEL" --json | jq -r .id)
boot=$(vx disk from-image docker.io/library/busybox:1.37 --name "$RUN" --label "$LABEL" --json | jq -r .id)
vx disk wait "$boot" >/dev/null 2>&1
machine=$(vx machine create "$boot" --name "$RUN" --label "$LABEL" --memory "$MEMORY" --net "eth0=$net" \
    --wait --json -- sleep 1000000 2>/dev/null | jq -r .id)
point=$(vx machine capture "$machine" --label "$LABEL" --json | jq -r .id)
vx point wait "$point" >/dev/null 2>&1
frozen=$(vx point get "$point" --json | jq -r '.disks[] | select(.name == "boot") | .disk')
echo "before the forks: $(memory)"

count=1 # the first machine takes room too
while [ "$count" -lt "$MOST" ]; do
    copy=$(vx disk copy "$frozen" --label "$LABEL" --json | jq -r .id)
    vx disk wait "$copy" >/dev/null 2>&1
    if ! said=$(timeout 15 vx machine create "$copy" --point "$point" --name "$RUN-$count" \
        --label "$LABEL" --net "eth0=$net" --egress eth0=none --wait --json 2>&1); then
        echo "refused: $said"
        break
    fi
    count=$((count + 1))
done
running=$(vx machine list --label "$LABEL" --phase running --json | jq '.machines | length')
sleep 6 # the worker reports the memory in use only every few seconds
echo "machines of $MEMORY running at once: $running; $(memory)"
