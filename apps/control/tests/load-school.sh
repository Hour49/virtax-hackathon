#!/usr/bin/env bash
# `load-school` and the start of the `live` profile, on a real Postgres. About 5 seconds when built.
# Needs Docker.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
RUN=load-school-$$-$RANDOM
POSTGRES=postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325
PASSWORD=synthetic-$RANDOM$RANDOM

work=$(mktemp -d)
clean() {
    local code=$?
    trap - EXIT
    docker rm -fv "$RUN" >/dev/null 2>&1 || true
    rm -f "${work:?}"/{said,before,after,live.json,ledger.sqlite,ledger.sqlite.in-use}
    rmdir "${work:?}"
    exit "$code"
}
trap clean EXIT

cd "$HERE/../../.."
(ulimit -v 8388608; nice -n 15 cargo build -q --locked -j 3 -p control --bins)
bin=$(cargo metadata --format-version 1 --no-deps | jq -er .target_directory)/debug

docker run -d --rm --name "$RUN" --memory 512m -p 127.0.0.1::5432 -e POSTGRES_PASSWORD="$PASSWORD" \
    "$POSTGRES" >/dev/null
db() { docker exec -i -e PGPASSWORD="$PASSWORD" "$RUN" "$@"; }
sql() { db psql -h 127.0.0.1 -U postgres -qAt -v ON_ERROR_STOP=1 "$@"; }
for _ in $(seq 100); do
    if sql -c 'SELECT 1' >/dev/null 2>&1; then ready=yes; break; fi
    sleep 0.2
done
[ "${ready:-}" = yes ] || { echo "Postgres did not start" >&2; exit 1; }
port=$(docker port "$RUN" 5432/tcp)
url() { printf 'postgres://postgres:%s@127.0.0.1:%s/%s' "$PASSWORD" "${port##*:}" "$1"; }
# Everything in it, without the random word that pg_dump puts around its text.
dump() { db pg_dump -h 127.0.0.1 -U postgres "$1" | sed '/^\\\(un\)\?restrict /d'; }
load() { CONTROL_DATABASE_URL=$(url "$1") "$bin/load-school" >"$work/said" 2>&1; }

checks=0 failed=0
expect() { # TEXT WANTED GOT
    checks=$((checks + 1))
    if [ "$2" = "$3" ]; then echo "    ok  $1: wanted and got '$3'"
    else echo "FAILED  $1: wanted '$2', got '$3'"; failed=$((failed + 1)); fi
}
refused() { # DATABASE TEXT: the exit code and the words are right, and nothing changed
    local code=0
    dump "$1" >"$work/before"
    load "$1" || code=$?
    dump "$1" >"$work/after"
    expect "$2: refused" 1 "$code"
    expect "$2: it says why" 1 "$(grep -c 'not empty' "$work/said" || true)"
    expect "$2: unchanged" same "$(cmp -s "$work/before" "$work/after" && echo same || echo changed)"
}

sql -c 'CREATE DATABASE filled' -c 'CREATE DATABASE other' -c 'CREATE DATABASE half'
code=0; load filled || { code=$?; cat "$work/said"; }
expect "an empty database is filled" 0 "$code"
counts=$(sql -d filled 2>&1 <<'SQL' || true
SELECT concat_ws(' ', (SELECT count(*) FROM people), (SELECT count(*) FROM classes), (SELECT count(*) FROM parents),
    (SELECT count(*) FROM assignments), (SELECT count(*) FROM submissions), (SELECT count(*) FROM messages),
    (SELECT count(*) FROM extras), (SELECT count(*) FROM access WHERE version = 'main'), (SELECT release FROM release));
SQL
)
wanted=$(jq -r '[(.people, .classes, .parents, .assignments, .submissions, .messages, .extras, .people | length),
    "release-1"] | join(" ")' contracts/seed.json)
expect "with everything from the seed" "$wanted" "$counts"
next=$(sql -d filled 2>&1 -c "SELECT nextval(pg_get_serial_sequence('messages', 'id')) - max(id) FROM messages" || true)
expect "the next message gets a new number" 1 "$next"
refused filled "a school that is there already"

# One of ours, and one that we know nothing about.
sql -d half -c 'CREATE TABLE people (id text)' -c "INSERT INTO people VALUES ('somebody')"
refused half "one table with a name of ours"
sql -d other -c 'CREATE SCHEMA shop' -c 'CREATE TABLE shop.orders (id text)'
refused other "somebody else's tables"

code=0; CONTROL_DATABASE_URL=$(url nowhere) "$bin/load-school" >"$work/said" 2>&1 || code=$?
expect "a database that is not there is an error" 1 "$code"
expect "the password is never shown" 0 "$(grep -c "$PASSWORD" "$work/said" || true)"

# Nothing listens at this address of our own computer.
jq --arg ledger "$work/ledger.sqlite" '.ledger_file = $ledger | .virtax_api = "127.0.0.2"
    | .public_address = "127.0.0.1:0" | .data_address = "127.0.0.1:0"' \
    apps/control/profiles/live.json >"$work/live.json"
code=0
CONTROL_MACHINE_DATABASE_PASSWORD=$(printf 'p%.0s' {1..40}) CONTROL_VIRTAX_KEY=synthetic \
    CONTROL_DOORMAN_KEY=$(printf 'k%.0s' {1..40}) \
    timeout 60 "$bin/control" "$work/live.json" >"$work/said" 2>&1 || code=$?
expect "control live without virtax does not start" 1 "$code"
expect "and names it" 1 "$(grep -c 'no connection to virtax' "$work/said" || true)"
expect "it was never ready" 0 "$(grep -c '^ready' "$work/said" || true)"

echo "$checks checks, $failed failed"
[ "$failed" = 0 ]
