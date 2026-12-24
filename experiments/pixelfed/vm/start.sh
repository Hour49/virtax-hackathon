#!/usr/bin/env bash
# Puts Pixelfed v0.15.2 with people and pictures into one virtax machine and waits for its first page. See README.md.
#   ./start.sh           build the image, bring it to the registry, start the machine. An earlier one is removed first.
#   ./start.sh remove    remove everything that start.sh made
# MEMORY=1G ./start.sh makes a smaller machine. WISH=bakery ./start.sh puts a user's change into both releases, from ../wish.
set -euo pipefail
. "$(dirname "$0")/shared.sh"
MEMORY=${MEMORY:-2G}
IMAGE=pixelfed-vm:$(date +%Y%m%d-%H%M%S)

step() { # TEXT COMMAND...
  local text=$1 from; shift
  from=$(now)
  "$@"
  printf '%8d ms  %s\n' $(($(now) - from)) "$text" >&2
}

remove_labelled "$MACHINE_LABEL"
[ "${1:-}" != remove ] || { say "removed"; exit 0; }
[ $# = 0 ] || die "usage: start.sh [remove]"
remove_label=$MACHINE_LABEL # until everything works

step "image built" docker build -q -f Dockerfile --build-arg "WISH=${WISH:-}" -t "$VIRTAX_REGISTRY_PUSH/$IMAGE" .. >/dev/null
step "image in the registry" docker push -q "$VIRTAX_REGISTRY_PUSH/$IMAGE" >/dev/null
net=$(vx network create --name pixelfed --label "$MACHINE_LABEL" --json | made)
boot=$(vx disk from-image "$VIRTAX_REGISTRY/$IMAGE" --name pixelfed-boot --label "$MACHINE_LABEL" --json | made)
step "disk made from the image" vx disk wait "$boot" >/dev/null
detail vx disk get "$boot"

from=$(now)
machine=$(vx machine create "$boot" --name pixelfed --label "$MACHINE_LABEL" --cpus 2 --memory "$MEMORY" \
  --net "eth0=$net" --egress eth0=none --wait --json | made)
running=$(($(now) - from))
machines=("$machine")
vx machine logs "$machine" --follow >>"$RAW" 2>&1 & # virtax keeps no log of a machine that has stopped
tunnel "$machine" 18081
first_page "$machine" "$ADDRESS" 18081
first=$(($(now) - from))
state=$(inside "$machine" state)
grep -qx 'release 0.15.2' <<<"$state" || die "not the old release: $state"

remove_label=
echo
row "machine" "$machine, 2 processors, $MEMORY"
[ -z "${WISH:-}" ] || row "with the wish" "$WISH"
row "running after" "$running ms"
row "first page after" "$first ms"
row "memory in use" "$(sed -n 's/^memory //p' <<<"$state") MiB"
row "raw output" "$PWD/$RAW"
echo
echo "To look at it:  vx machine tunnel $machine 8080 --listen 18081   and then $ADDRESS in a browser"
echo "Its login:      vx machine exec $machine -- pixelfed login"
echo "Next: ./try.sh"
