#!/usr/bin/env bash
# The first start of the `live` profile with a real Postgres for each machine that has a database, and the
# command `first-database`. Only virtax is a fake. About 15 seconds when built. Needs Docker.
#
#     DATABASE_IMAGE=... live-database.sh    with another image than the official Postgres
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
RUN=live-database-$$-$RANDOM
IMAGE=${DATABASE_IMAGE:-postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325}
PASSWORD=synthetic-$RANDOM$RANDOM$RANDOM-of-the-machines-0123456789

work=$(mktemp -d)
clean() {
    local code=$?
    trap - EXIT
    docker rm -fv "$RUN-1" "$RUN-2" >/dev/null 2>&1 || true
    rm -f "${work:?}"/{said,live.json,ledger.sqlite,ledger.sqlite.first-database}
    rmdir "${work:?}" || code=1
    exit "$code"
}
trap clean EXIT

cd "$HERE/../../.."
(ulimit -v 8388608; nice -n 15 cargo build -q --locked -j 3 -p control --bin first-database
    nice -n 15 cargo test -q --locked -j 3 -p control --test live_database --no-run)
bin=$(cargo metadata --format-version 1 --no-deps | jq -er .target_directory)/debug

# With every statement in its log, so that the password would be seen there.
for name in "$RUN-1" "$RUN-2"; do
    docker run -d --name "$name" --memory 512m -p 127.0.0.1::5432 -e POSTGRES_PASSWORD=starting-password \
        "$IMAGE" -c log_statement=all >/dev/null
done
port() { local at; at=$(docker port "$1" 5432/tcp); printf %s "${at##*:}"; }
# Not at 127.0.0.1: the official image lets everybody in from there.
sql() { # CONTAINER PASSWORD QUERY
    docker exec -e PGPASSWORD="$2" "$1" sh -c 'psql -h "$(hostname -i)" -U postgres -qAtc "$1"' - "$3" 2>&1
}

checks=0 failed=0
expect() { # TEXT WANTED GOT
    checks=$((checks + 1))
    if [ "$2" = "$3" ]; then echo "    ok  $1"
    else echo "FAILED  $1: wanted '$2', got '$3'"; failed=$((failed + 1)); fi
}

jq --arg ledger "$work/ledger.sqlite" '.ledger_file = $ledger | .virtax_api = "127.0.0.2"' \
    apps/control/profiles/live.json >"$work/live.json"
export CONTROL_MACHINE_DATABASE_PASSWORD=$PASSWORD CONTROL_VIRTAX_KEY=synthetic
CONTROL_DOORMAN_KEY=$(printf 'k%.0s' {1..40})
export CONTROL_DOORMAN_KEY

# The databases are still starting now, as in a new machine.
code=0
VX_LIVE_PROFILE=$work/live.json VX_LIVE_PORTS="$(port "$RUN-1") $(port "$RUN-2")" timeout -k 5 100 \
    cargo test -q --locked -p control --test live_database -- --ignored >"$work/said" 2>&1 || code=$?
[ "$code" = 0 ] || cat "$work/said"
expect "the live profile starts, and the next start finds everything" "0 1" \
    "$code $(grep -c '^test result: ok. 1 passed' "$work/said" || true)"
people=$(jq '.people | length' contracts/seed.json)
for name in "$RUN-1" "$RUN-2"; do
    which="the ${name##*-}. database"
    expect "$which has the school, and our password opens it" "$people" \
        "$(sql "$name" "$PASSWORD" 'SELECT count(*) FROM people' || true)"
    expect "$which: the starting password does not" 1 \
        "$(sql "$name" starting-password 'SELECT 1' | grep -c 'password authentication failed' || true)"
    docker logs "$name" >"$work/said" 2>&1
    expect "$which: our password is not in its log" 0 "$(grep -c "$PASSWORD" "$work/said" || true)"
    expect "$which: the statement that sets it is" yes \
        "$(grep -q 'ALTER ROLE CURRENT_USER' "$work/said" && echo yes || echo no)"
done

first() { # CODE TEXT WORDS ARGUMENTS...
    local wanted=$1 text=$2 words=$3 code=0
    shift 3
    timeout 60 "$@" >"$work/said" 2>&1 || code=$?
    expect "$text" "$wanted 1" "$code $(grep -c "$words" "$work/said" || true)"
    expect "$text: without a password" 0 "$(grep -c "$PASSWORD" "$work/said" || true)"
}
command=$bin/first-database
first 1 "first-database without a profile" 'usage: first-database' "$command"
first 1 "with the offline profile" 'only the live profile' "$command" apps/control/profiles/offline.json
first 1 "without virtax" 'no connection to virtax' "$command" "$work/live.json"
first 1 "next to another one" 'another first-database is running' \
    flock "$work/ledger.sqlite.first-database" "$command" "$work/live.json"

echo "$checks checks, $failed failed"
[ "$failed" = 0 ]
