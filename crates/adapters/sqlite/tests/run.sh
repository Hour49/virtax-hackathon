#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
ulimit -v 8388608
nice -n 15 cargo build -j 2 -p yours-adapter-sqlite --example ledger-worker
# This is a deadlock watchdog only: tests order events by pipe handshakes, never time.
timeout --signal=TERM --kill-after=2s 55s \
  nice -n 15 cargo test -j 2 -p yours-adapter-sqlite --no-fail-fast -- --test-threads=8
