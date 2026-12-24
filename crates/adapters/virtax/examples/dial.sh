#!/usr/bin/env bash
# Runs dial.rs in our VM, prints lowest, middle and highest in milliseconds, and removes what it
# made. The raw values go into the file that is given. Nobody else may use the VM meanwhile.
#
#     dial.sh RAW_FILE
set -euo pipefail

raw=$(realpath "$1")
cd "$(dirname "$0")/../../../.."
. infra/lib.sh

use_our_vm
RUN=dial-$(random)
remove_at_exit "yours-dial=$RUN"
cargo build -q --release --locked -p yours-adapter-virtax --example dial
program=${CARGO_TARGET_DIR:-target}/release/examples/dial
infra/vm.sh ssh "cat >/tmp/$RUN && chmod +x /tmp/$RUN" <"$program"
# The key goes in through the input, so that no list of processes shows it.
infra/vm.sh ssh "read -r VIRTAX_API_KEY; export VIRTAX_API_KEY VIRTAX_API=10.0.2.15 DIAL_RUN=$RUN DIAL_IMAGE=$VIRTAX_REGISTRY/class-app:live; code=0; timeout 100 /tmp/$RUN || code=\$?; rm -f /tmp/$RUN; exit \$code" \
    <<<"$VIRTAX_API_KEY" >"$raw"
jq -Rrn '[inputs | split(" ") | {what: .[0], ms: (last | tonumber)}] | group_by(.what)[]
    | (map(.ms) | sort) as $ms
    | "\(.[0].what): n=\($ms | length), lowest \($ms[0]), middle \($ms[($ms | length - 1) / 2 | floor]), highest \($ms[-1])"' "$raw"
