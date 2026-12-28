#!/usr/bin/env bash
# How much memory does the comparison of the plain new app with itself take, with 2,000 steps and pages up to the limit in both worlds?
# Four cases, each in a process of its own: all bytes in the page, or most of them in its style file, and each of these with one page
# that can be our own silence. The recorder and the comparison are the real ones, the pages come from memory. It needs no container.
set -euo pipefail
cd "$(dirname "$0")/../.."
program=$(cargo test -q --locked -p yours-updates --test record_more --no-run --message-format=json-render-diagnostics |
    jq -r 'select(.reason == "compiler-artifact" and .profile.test and .executable).executable')
[ -x "$program" ]
echo "$(date -u +%FT%TZ), commit $(git rev-parse --short HEAD)$(git diff --quiet HEAD || echo ' and changes'), $(nproc) threads, load $(cut -d' ' -f1 /proc/loadavg), not optimized"
case_of() { # SHAPE SILENT
    local said code=0
    said=$(cd crates/updates && env VX_SHAPE="$1" ${2:+VX_SILENT=1} timeout 280 "$program" --ignored --nocapture --exact how_much_memory_the_owners_part_takes 2>&1) || code=$?
    echo "$1${2:+, one silent page}: $(grep ' steps, ' <<<"$said" || echo "no answer, exit $code: $(grep -A1 panicked <<<"$said" | tr '\n' ' ')")"
    return "$code"
}
jobs=()
for shape in rows styles; do for silent in '' 1; do case_of "$shape" "$silent" & jobs+=($!); done; done
code=0; for job in "${jobs[@]}"; do wait "$job" || code=1; done; exit "$code"
