#!/usr/bin/env bash
# Runs query.rs in our VM, prints lowest, middle, 99 of 100 and highest in milliseconds, and removes
# what it made. The raw values go into the file that is given. Nobody else may use the VM meanwhile.
#
#     query.sh RAW_FILE
set -euo pipefail

raw=$(realpath "$1")
cd "$(dirname "$0")/../../../.."
. infra/lib.sh

POSTGRES=postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325
cargo build -q --release --locked -p yours-adapter-virtax --example query
program=${CARGO_TARGET_DIR:-target}/release/examples/query
use_our_vm
RUN=query-$(random)
remove_at_exit "yours=$RUN"
# An adapter's machine gets no variables, so the password is in this throwaway image.
printf 'FROM %s\nENV POSTGRES_PASSWORD=measure\n' "$POSTGRES" |
    docker build -q -t "$VIRTAX_REGISTRY_PUSH/postgres:measure" - >/dev/null
docker push -q "$VIRTAX_REGISTRY_PUSH/postgres:measure" >/dev/null
types=application/vnd.oci.image.index.v1+json,application/vnd.oci.image.manifest.v1+json
types+=,application/vnd.docker.distribution.manifest.list.v2+json
types+=,application/vnd.docker.distribution.manifest.v2+json
digest=$(curl -fsSI -H "Accept: $types" "http://$VIRTAX_REGISTRY_PUSH/v2/postgres/manifests/measure" |
    tr -d '\r' | sed -n 's/^docker-content-digest: //Ip')
[ -n "$digest" ] || die "the registry of the VM has no image"
infra/vm.sh ssh "cat >/tmp/$RUN && chmod +x /tmp/$RUN" <"$program"
# The key goes in through the input, so that no list of processes shows it.
infra/vm.sh ssh "read -r VIRTAX_API_KEY; export VIRTAX_API_KEY VIRTAX_API=10.0.2.15 QUERY_RUN=$RUN QUERY_IMAGE=$VIRTAX_REGISTRY/postgres@$digest; code=0; timeout 300 /tmp/$RUN || code=\$?; rm -f /tmp/$RUN; exit \$code" \
    <<<"$VIRTAX_API_KEY" >"$raw"
jq -Rrn '[inputs | split(" ") | {what: .[0], ms: (last | tonumber)}] | group_by(.what)[]
    | (map(.ms) | sort) as $ms | ($ms | length) as $n
    | "\(.[0].what): n=\($n), lowest \($ms[0]), middle \($ms[($n - 1) / 2 | floor]), 99 of 100 \($ms[$n * 99 / 100 | floor]), highest \($ms[-1])"' "$raw"
