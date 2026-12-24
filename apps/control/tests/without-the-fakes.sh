#!/usr/bin/env bash
# The program as somebody installs it: built without the feature `offline`. It has no fakes, so it refuses the
# offline profile and gives the whole command to copy. `cargo test` can't see this: the tests turn the feature on.
#
# Run it after `cargo test`, never beside it: both write target/debug/control, and tests/program.rs starts that file.
set -euo pipefail
cd "$(dirname "$0")/../../.."
: "${CARGO_TARGET_DIR:=$PWD/target}"
# Nothing else in this command: an example or a test would turn the feature on for the program too.
cargo build -q --locked -p control --bin control
profile=apps/control/profiles/offline.json
command="cargo run -p control --features offline -- $profile"
code=0
said=$(env -i timeout -k 5 20 "$CARGO_TARGET_DIR/debug/control" "$profile" 2>&1) || code=$?
# 124 and more: it was still running, or a signal ended it.
if [ "$code" -eq 0 ] || [ "$code" -ge 124 ] || [[ $said == *"ready public="* ]]; then
    echo "FAILED: it started with the offline profile, exit $code"
    exit 1
fi
if [[ $said != *"$command"* ]]; then
    echo "FAILED: exit $code, but without the command to copy: $said"
    exit 1
fi
echo "ok: refused with exit $code, and it names the command"
