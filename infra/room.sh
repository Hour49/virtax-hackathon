#!/usr/bin/env bash
# How many forks fit on the server: starts forks of one small machine until
# virtax refuses one, says why, and removes them all. MEMORY sets their size.
#
# The forks do nothing, so this finds virtax's own limit. Forks that do real
# work use more memory, and then fewer may fit.
set -euo pipefail

. "$(dirname "$0")/lib.sh"

use_our_vm
MEMORY=${MEMORY:-512M}
MOST=${MOST:-64}
RUN=room-$(random)
LABEL=room=$RUN

remove_at_exit "$LABEL"

memory() { vx node get worker-0 | grep -E 'Memory( in use| given)?:' | tr -s ' ' | paste -sd';'; }

net=$(vx network create --name "$RUN" --label "$LABEL" --json | made)
boot=$(vx disk from-image docker.io/library/busybox:1.37 --name "$RUN" --label "$LABEL" --json | made)
vx disk wait "$boot" >/dev/null 2>&1
machine=$(vx machine create "$boot" --name "$RUN" --label "$LABEL" --memory "$MEMORY" --net "eth0=$net" \
    --wait --json -- sleep 1000000 2>/dev/null | made)
point=$(vx machine capture "$machine" --label "$LABEL" --json | made)
vx point wait "$point" >/dev/null 2>&1
frozen=$(vx point get "$point" --json | jq -er '.disks[] | select(.name == "boot") | .disk')
# Into a variable first: inside `echo`, a failure would be lost.
now=$(memory) || die "cannot read the memory of the server"
echo "before the forks: $now"

count=1 # the first machine takes room too
while [ "$count" -lt "$MOST" ]; do
    copy=$(vx disk copy "$frozen" --label "$LABEL" --json | made)
    vx disk wait "$copy" >/dev/null 2>&1
    if ! said=$(timeout 15 vx machine create "$copy" --point "$point" --name "$RUN-$count" \
        --label "$LABEL" --net "eth0=$net" --egress eth0=none --wait --json 2>&1); then
        # Any other failure is not an answer to the question.
        [[ $said == *"no worker has room"* ]] || die "$said"
        echo "refused: $said"
        break
    fi
    count=$((count + 1))
done
running=$(ids machine --label "$LABEL" --phase running) || die "cannot count the machines"
sleep 6 # the worker reports the memory in use only every few seconds
now=$(memory) || die "cannot read the memory of the server"
echo "machines of $MEMORY running at once: $(wc -w <<<"$running"); $now"
