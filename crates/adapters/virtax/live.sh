#!/usr/bin/env bash
# Runs the tests that need a real virtax, in our own VM (infra/README.md), and removes everything
# they made, also when they fail. Nobody else may start machines meanwhile.
#
#     live.sh [FILE...]     for example: live.sh live_suite
set -euo pipefail

cd "$(dirname "$0")/../../.."
. infra/lib.sh

# Before anything is started, so that a mistake in the code costs no time in the VM.
cargo test --locked -p yours-adapter-virtax --no-run

use_our_vm
MARK=live-$(random)
export YOURS_LIVE_MARK=$MARK
IMAGE=class-app:live
docker build -q -t "$VIRTAX_REGISTRY_PUSH/$IMAGE" guests/class-app >/dev/null
docker push -q "$VIRTAX_REGISTRY_PUSH/$IMAGE" >/dev/null
types=application/vnd.oci.image.index.v1+json,application/vnd.oci.image.manifest.v1+json
types+=,application/vnd.docker.distribution.manifest.list.v2+json
types+=,application/vnd.docker.distribution.manifest.v2+json
digest=$(curl -fsSI -H "Accept: $types" \
    "http://$VIRTAX_REGISTRY_PUSH/v2/${IMAGE%%:*}/manifests/${IMAGE##*:}" |
    tr -d '\r' | sed -n 's/^docker-content-digest: //Ip')
[ -n "$digest" ] || die "the registry of the VM has no image $IMAGE"
export YOURS_LIVE_IMAGE=$VIRTAX_REGISTRY/${IMAGE%%:*}@$digest

clean() {
    local code=$? label
    for label in "yours=$MARK" "yours-live-foreign=$MARK"; do
        remove_labelled "$label" || code=1
    done
    [ "$code" != 0 ] || say "nothing of this run is left in the VM"
    exit "$code"
}
trap clean EXIT

# One that was just starting can be back for a moment after the stop, and has to be stopped again.
machine_goes() {
    local said
    for _ in 1 2 3 4 5; do
        vx machine stop "$1" --force --wait >/dev/null 2>&1 || true # one that sleeps cannot stop
        said=$(vx machine remove "$1" 2>&1) && return
    done
    die "still there: $1: $said"
}

# The machines go after each file of tests, or the VM is full for the next one. Their disks stay
# until the end: they keep the image in virtax.
machines_go() {
    local id found pid pids=()
    found=$(ids machine --label "yours=$MARK")
    for id in $found; do
        machine_goes "$id" &
        pids+=($!)
    done
    for pid in "${pids[@]}"; do wait "$pid"; done
}

if [ $# = 0 ]; then set -- live_guest live_stream live_platform live_suite; fi
for file in live_image "$@"; do
    cargo test --locked -p yours-adapter-virtax --test "$file" -- --ignored --nocapture
    machines_go
done
