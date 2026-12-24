#!/usr/bin/env bash
# The program as somebody installs it: built without the feature `offline`. It has no fakes, so it refuses the
# offline profile, and says why. `cargo test` can't see this, because the tests turn the feature on.
set -euo pipefail
cd "$(dirname "$0")/../../.."
: "${CARGO_TARGET_DIR:=$PWD/target}"
# Nothing else in this command: an example or a test would turn the feature on for the program too.
cargo build -q --locked -p control --bin control
code=0
said=$(env -i timeout -k 5 20 "$CARGO_TARGET_DIR/debug/control" apps/control/profiles/offline.json 2>&1) || code=$?
if [ "$code" -eq 0 ] || [ "$code" -ge 124 ]; then
    echo "FAILED: it started with the offline profile, exit $code"
    exit 1
fi
case "$said" in
    *"built without the offline profile"*) echo "ok: refused, exit $code" ;;
    *) echo "FAILED: it does not say why: $said"; exit 1 ;;
esac
