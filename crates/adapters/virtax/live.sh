#!/usr/bin/env bash
# Runs the tests that need a real virtax, in our own VM (infra/README.md), and removes everything
# they made, also when they fail. Nobody else may start machines meanwhile.
#
#     live.sh [CARGO TEST ARGUMENTS]     for example: live.sh --test live_suite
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

tests() { cargo test --locked -p yours-adapter-virtax "$@" -- --ignored --nocapture; }
tests --test live_image
if [ $# = 0 ]; then set -- --test live_guest --test live_platform --test live_suite; fi
tests "$@"
