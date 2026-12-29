#!/usr/bin/env bash
# Every attack that needs no virtax, with one command. It needs Linux, Docker, git, Rust, a C compiler, jq, Python 3, Node and the browsers of
# evidence/browser (README.md there), and nothing else may be busy with the ports or the database. About two minutes after the build. The result is in results/offline-DATE-TIME.json,
# and at the end as a table (./show).
#
#     evidence/attacks/run.sh            builds optimised, because one part measures waiting times
#     PROFILE=dev evidence/attacks/run.sh   the quick build. The times say less then
#
# It fails if an attack works that has to be stopped, or if one is stopped that has to work.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
PROFILE=${PROFILE:-release}
POSTGRES=postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325
RUN=attacks-$$-$RANDOM
cd "$ROOT"

# These come before minutes of building.
stop() { printf '%s\n' "$@" >&2; exit 1; }
[ "$(uname -s)" = Linux ] || stop "This runs on Linux only, and this is $(uname -s)."
missing=$(for one in docker git jq python3 node cargo cc; do command -v "$one" >/dev/null || printf ' %s' "$one"; done)
[ -z "$missing" ] || stop "Missing here:$missing" \
    "docker: https://docs.docker.com/engine/install, node: https://nodejs.org, cargo (Rust): https://rustup.rs, cc: a C compiler"
why=$(timeout 20 docker version 2>&1 >/dev/null) ||
    stop "Docker does not answer. ${why##*$'\n'}" "Start it, and check that \`docker version\` works without sudo."
[ -d evidence/browser/node_modules ] || stop "first, in evidence/browser: npm ci --ignore-scripts && npx playwright-core install chromium firefox"
# The browsers are the last part, and one can miss a library of the system. So each starts once.
timeout 60 node --input-type=module -e 'import { BROWSERS } from "./evidence/browser/browsers.js";
    for (const start of Object.values(BROWSERS)) await (await start()).close();' ||
    stop "A browser does not start, see above. In evidence/browser: npx playwright-core install chromium firefox" \
        "If shared libraries are missing, there too: npx playwright-core install-deps chromium firefox"

work=$(mktemp -d)
clean() {
    local code=$?
    trap - EXIT
    docker rm -fv "$RUN-db" >/dev/null 2>&1 || true
    rm -f "${work:?}"/{offline,containers,postgres,browsers,rows,measured,built}
    rmdir "${work:?}"
    exit "$code"
}
trap clean EXIT

changed=$(git status --porcelain -- apps crates evidence/attacks/offline evidence/browser guests | head -1)
commit=$(git rev-parse HEAD)${changed:+ with changes that are not committed}
since=$(date +%s)

echo "== build ($PROFILE). The first time, this takes some minutes"
builds() { # Only a build has this limit: a browser reserves more than that, and uses little of it.
    ([ -n "${CI:-}" ] || ulimit -v 8388608; exec nice -n 15 cargo "$@")
}
builds test --locked --profile "$PROFILE" -j "${JOBS:-3}" -p control --test attacks --no-run \
    --message-format json-render-diagnostics >"$work/built"
program=$(jq -r 'select(.reason == "compiler-artifact" and .target.name == "attacks") | .executable // empty' "$work/built")
[ -x "$program" ] || { echo "no test program" >&2; exit 1; }
builds build --locked --profile "$PROFILE" -j "${JOBS:-3}" -p control --bin load-school

echo "== the database"
password=$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')
docker run -d --rm --name "$RUN-db" --memory 1g -p 127.0.0.1::5432 -e POSTGRES_PASSWORD="$password" "$POSTGRES" >/dev/null
export PGPASSWORD=$password
for _ in $(seq 100); do
    if docker exec -e PGPASSWORD "$RUN-db" psql -h 127.0.0.1 -U postgres -qAtc 'SELECT 1' >/dev/null 2>&1; then ready=yes; break; fi
    sleep 0.2
done
[ "${ready:-}" = yes ] || { echo "Postgres did not start" >&2; exit 1; }
port=$(docker port "$RUN-db" 5432/tcp)
export ATTACKS_DATABASE_URL=postgres://postgres:$password@127.0.0.1:${port##*:}/postgres
folder=$(dirname "$program")
while [ ! -x "$folder/load-school" ]; do
    folder=$(dirname "$folder")
    [ "$folder" != / ] || { echo "no load-school" >&2; exit 1; }
done
CONTROL_DATABASE_URL=$ATTACKS_DATABASE_URL "$folder/load-school"

failed=0
part() { # NAME COMMAND...
    echo "== $1"
    if ! timeout 180 "${@:2}" >"$work/$1" 2>&1; then failed=1; cat "$work/$1"; fi
    grep -E '^(test result:|FAILED)' "$work/$1" || true
}
# One after another: the last one measures times.
part offline "$program" --show-output
part containers guests/hostile/full/test
part postgres "$program" --ignored --show-output postgres::
part browsers "$program" --ignored --show-output pupil_text::

sed -n 's/^row //p' "$work"/{offline,containers,postgres,browsers} >"$work/rows"
sed -n 's/^measured //p' "$work/postgres" >"$work/measured"
rows=$(wc -l <"$work/rows") measured=$(wc -l <"$work/measured")
browsers=$(sed -n 's/^browsers //p' "$work/browsers" | sort -u)
[ "$(wc -l <<<"$browsers")" = 1 ] && jq -e 'keys == ["chromium", "firefox"]' <<<"$browsers" >/dev/null ||
    { echo "it is not clear which browsers these were: $browsers" >&2; failed=1; browsers='{}'; }
# An empty run must not look like a good one.
[ "$rows" -gt 0 ] && [ "$measured" -gt 0 ] || { echo "a part said nothing" >&2; failed=1; }
if jq -e 'select(.expected != .seen)' "$work/rows" >/dev/null; then failed=1; fi

mkdir -p "$HERE/results"
result=$HERE/results/offline-$(date -u +%F-%H%M).json
jq -n --arg command "${PROFILE:+PROFILE=$PROFILE }evidence/attacks/run.sh" --arg date "$(date -u +%FT%TZ)" \
    --arg commit "$commit" --arg rust "$(rustc --version)" --arg docker "$(docker version --format '{{.Server.Version}}')" \
    --arg system "$(uname -sr)" --arg processor "$(sed -n 's/^model name\t: //p' /proc/cpuinfo | head -1)" \
    --arg load "$(cut -d ' ' -f 1-3 /proc/loadavg)" --arg postgres "$POSTGRES" --argjson passed "$((1 - failed))" --argjson browsers "$browsers" \
    --argjson seconds "$(($(date +%s) - since))" --slurpfile rows "$work/rows" --slurpfile measured "$work/measured" '
    {command: $command, date: $date, commit: $commit, passed: ($passed == 1), seconds: $seconds,
     versions: ({rust: $rust, docker: $docker, postgres: $postgres, system: $system} + $browsers),
     computer: {processor: $processor, load_at_the_end: $load, note: "a busy desktop: the times are not for publishing"},
     virtax: "a fake, so this says nothing about it", rows: $rows, measured: $measured}' >"$result"
echo "$rows runs, $measured measurements"
echo
"$HERE/show" "${result#"$ROOT"/}" || failed=1
echo
[ "$failed" = 0 ] && echo "all as expected" || { echo "NOT as expected, see above" >&2; exit 1; }
