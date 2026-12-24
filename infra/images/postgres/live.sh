#!/usr/bin/env bash
# Tries the image on real virtax, in the VM of infra/: start, clean stop, power cut, and a fork with its
# memory while four clients save. About a minute. It removes everything it made, also after a failure.
#
# The times are of a nested VM and not for publishing.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../../lib.sh"

use_our_vm
RUN=postgres-$(random)
LABEL=postgres-live=$RUN
IMAGE=postgres:live
CLIENTS=4
answers=$(mktemp -d)
tunnel=''
clean() {
    local code=$?
    trap - EXIT
    clients_end
    [ -z "$tunnel" ] || kill "$tunnel" 2>/dev/null || true
    remove_labelled "$LABEL" || code=1
    rm -f "${answers:?}"/{tunnel,errors,1,2,3,4}
    rmdir "${answers:?}" || code=1
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
clients_end() {
    local n
    for n in $(seq "$CLIENTS"); do docker rm -f "$RUN-$n" >/dev/null 2>&1 || true; done
}
trap clean EXIT

checks=0 failed=0
expect() { # TEXT WANTED GOT
    checks=$((checks + 1))
    if [ "$2" = "$3" ]; then echo "    ok  $1: wanted and got '$3'"; else echo "FAILED  $1: wanted '$2', got '$3'"; failed=$((failed + 1)); fi
}
ms() { date +%s%3N; }
took() { printf '%7d ms  %s\n' $(($(ms) - $1)) "$2"; } # SINCE TEXT
sql() { vx machine exec "$1" --no-terminal --timeout 10s -- su postgres -c "psql -qAtc \"$2\""; } # MACHINE SQL
answers_soon() { # MACHINE
    for _ in $(seq 100); do
        if [ "$(sql "$1" 'SELECT 1' 2>/dev/null)" = 1 ]; then return; fi
        sleep 0.05
    done
    die "the database of $1 does not answer"
}
memory() { vx machine exec "$1" --no-terminal --timeout 10s -- free -m | awk '/^Mem:/ { print $3 " MiB used of " $2 }'; }
log() { vx machine logs "$1" 2>&1; }
answered() { # how many saves each client has an answer for, by now
    local n
    for n in $(seq "$CLIENTS"); do grep -c . "$answers/$n" || true; done
}

docker build -q -t "$VIRTAX_REGISTRY_PUSH/$IMAGE" "$HERE" >/dev/null
docker push -q "$VIRTAX_REGISTRY_PUSH/$IMAGE" >/dev/null
echo "virtax: $(vx version)"

since=$(ms)
disk=$(vx disk from-image "$VIRTAX_REGISTRY/$IMAGE" --name "$RUN" --label "$LABEL" --json | made)
vx disk wait "$disk" >/dev/null
took "$since" "disk made from the image (virtax may know the image already)"
network=$(vx network create --name "$RUN" --label "$LABEL" --json | made)

since=$(ms)
# `--wait` alone would wait for ever for a machine whose program has ended.
machine=$(timeout 60 vx machine create "$disk" --name "$RUN" --label "$LABEL" --cpus 1 --memory 512M \
    --net "eth0=$network" --egress eth0=none --wait --json | made)
took "$since" "first start: the machine runs"
answers_soon "$machine"
took "$since" "first start: the first answer"
echo "            $(memory "$machine")"
sql "$machine" 'CREATE TABLE saves (client int, n int, PRIMARY KEY (client, n))'

echo "== clean stop, while somebody is connected"
sql "$machine" 'INSERT INTO saves VALUES (0, 1)'
sql "$machine" 'SELECT pg_sleep(60)' >/dev/null 2>&1 &
for _ in $(seq 50); do
    sleeping=$(sql "$machine" "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep'")
    if [ "$sleeping" = 1 ]; then break; fi
    sleep 0.1
done
expect "somebody is connected" 1 "$sleeping"
since=$(ms)
vx machine stop "$machine" --wait >/dev/null
took "$since" "stopped"
since=$(ms)
timeout 60 vx machine start "$machine" --wait >/dev/null
answers_soon "$machine"
took "$since" "second start: the first answer"
log=$(log "$machine")
expect "it says that it was shut down" yes "$(grep -q 'database system was shut down at' <<<"$log" && echo yes)"
expect "and needed no recovery" "" "$(grep -E 'not properly shut down|was interrupted' <<<"$log" || true)"
expect "what was saved is there" 1 "$(sql "$machine" 'SELECT count(*) FROM saves WHERE client = 0')"

echo "== power cut, right after an answered save"
sql "$machine" 'INSERT INTO saves VALUES (0, 2)'
vx machine stop "$machine" --force --wait >/dev/null
timeout 60 vx machine start "$machine" --wait >/dev/null
answers_soon "$machine"
expect "it says that it was not shut down" yes "$(log "$machine" | grep -q 'not properly shut down' && echo yes)"
expect "what was saved is there all the same" 2 "$(sql "$machine" 'SELECT count(*) FROM saves WHERE client = 0')"

echo "== a fork with its memory, while $CLIENTS clients save"
vx machine tunnel "$machine" 5432 --listen 127.0.0.1:0 >"$answers/tunnel" 2>&1 &
tunnel=$!
for _ in $(seq 50); do
    port=$(grep -oE '127\.0\.0\.1:[0-9]+' "$answers/tunnel" | head -1 | cut -d : -f 2 || true)
    if [ -n "$port" ]; then break; fi
    sleep 0.1
done
[ -n "$port" ] || die "no tunnel: $(cat "$answers/tunnel")"
for n in $(seq "$CLIENTS"); do
    # One save after the other, each a transaction of its own. A line is an answer.
    printf '%s\n' "SELECT format('INSERT INTO saves VALUES ($n, %s) RETURNING n', n) FROM generate_series(1, 1000000) AS n \\gexec" |
        docker run --rm -i --name "$RUN-$n" --network host -e PGPASSWORD=starting-password \
            --entrypoint psql "$VIRTAX_REGISTRY_PUSH/$IMAGE" \
            -h 127.0.0.1 -p "$port" -U postgres -qAt -v ON_ERROR_STOP=1 >"$answers/$n" 2>>"$answers/errors" &
done
for _ in $(seq 100); do
    if [ "$(answered | awk '$1 >= 100' | wc -l)" = "$CLIENTS" ]; then saving=yes; break; fi
    sleep 0.1
done
[ "${saving:-}" = yes ] || die "the clients do not save: $(answered | xargs). $(tail -3 "$answers/errors")"

before=$(answered)
since=$(ms)
point=$(vx machine capture "$machine" --name "$RUN" --label "$LABEL" --json | made)
took "$since" "point taken"
after=$(answered)
vx point wait "$point" >/dev/null
took "$since" "point ready"
since=$(ms)
frozen=$(vx point get "$point" --json | jq -er '.disks[] | select(.name == "boot") | .disk')
copy=$(vx disk copy "$frozen" --name "$RUN-fork" --label "$LABEL" --json | made)
vx disk wait "$copy" >/dev/null
fork=$(timeout 60 vx machine create "$copy" --point "$point" --name "$RUN-fork" --label "$LABEL" \
    --net "eth0=$network" --egress eth0=none --wait --json | made)
took "$since" "fork: the machine runs"
answers_soon "$fork"
took "$since" "fork: the first answer"
echo "            $(memory "$fork")"
sleep 1 # so that the original goes on visibly
clients_end

per_client="FROM saves WHERE client > 0 GROUP BY client ORDER BY client"
in_fork=$(sql "$fork" "SELECT max(n) $per_client")
in_source=$(sql "$machine" "SELECT max(n) $per_client")
echo "            answered before the point: $(xargs <<<"$before")"
echo "            in the fork:               $(xargs <<<"$in_fork")"
echo "            answered after the point:  $(xargs <<<"$after")"
echo "            in the original, later:    $(xargs <<<"$in_source")"
compare() { paste <(echo "$1") <(echo "$2") | awk "$3" | wc -l; } # how many clients pass
expect "every save that was answered before the point is in the fork" "$CLIENTS" "$(compare "$before" "$in_fork" '$1 > 0 && $2 >= $1')"
expect "none is missing in between" "$CLIENTS" "$(sql "$fork" "SELECT client FROM saves WHERE client > 0 GROUP BY client HAVING count(*) = max(n)" | wc -l)"
expect "the original went on, and the fork did not" "$CLIENTS" "$(compare "$in_fork" "$in_source" '$2 > $1')"
expect "the fork did not start again: it has the memory of the original" \
    "$(sql "$machine" 'SELECT pg_postmaster_start_time()')" "$(sql "$fork" 'SELECT pg_postmaster_start_time()')"
sql "$fork" 'INSERT INTO saves VALUES (0, 3)'
expect "one can save in the fork" 3 "$(sql "$fork" 'SELECT count(*) FROM saves WHERE client = 0')"
expect "and the original does not see it" 2 "$(sql "$machine" 'SELECT count(*) FROM saves WHERE client = 0')"

echo "$checks checks, $failed failed"
[ "$failed" = 0 ]
