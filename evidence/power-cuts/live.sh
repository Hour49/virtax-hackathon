#!/usr/bin/env bash
# "The power goes out" at eight moments while four clients save, and the running database never notices.
#
# A point has the memory and the disk of one instant. We start new machines from the DISK ALONE: that is what is left
# when the machine dies right then. Each one has to recover by itself, and to have every save that was answered before.
#
#     evidence/power-cuts/live.sh       in the VM of infra/, alone. 1 machine of 512 MiB, then 4 more at a time
#
# The rule for "no save is missing" is in `judge`, and evidence/test_live_run.py shows that it finds a missing one.
set -euo pipefail

CUTS=8 AT_ONCE=4 CLIENTS=4

# judge BEFORE AFTER: files with a line for each client. BEFORE: its last answered save. AFTER: "last|how many" in the
# machine after the cut. A client is right if nothing answered is missing, and nothing in between.
judge() { [ "$(paste -d '|' "$1" "$2" | awk -F '|' '$1 > 0 && $2 >= $1 && $2 == $3' | wc -l)" = "$CLIENTS" ]; }
[ "${1:-}" != judge ] || { judge "$2" "$3"; exit; }

. "$(dirname "$0")/../live-run.sh"
begin power-cuts
IMAGE=postgres:power-cuts

sql() { v machine exec "$1" --no-terminal --timeout 10s -- su postgres -c "psql -qAtc \"$2\""; } # MACHINE SQL
answers() { [ "$(sql "$1" 'SELECT 1')" = 1 ]; }
born() { sql "$1" 'SELECT pg_postmaster_start_time()'; }
answered() { local n; for n in $(seq "$CLIENTS"); do grep -c . "$WORK/client-$n" || true; done; }
all_save() { [ "$(answered | awk '$1 >= 50' | wc -l)" = "$CLIENTS" ]; }

docker build -q -t "$VIRTAX_REGISTRY_PUSH/$IMAGE" "$ROOT/infra/images/postgres" >/dev/null
docker push -q "$VIRTAX_REGISTRY_PUSH/$IMAGE" >/dev/null
disk=$(disk_of live "$VIRTAX_REGISTRY/$IMAGE")
network=$(network_of all)
start() { machine_of "$1" "$2" "$network" --cpus 1 --memory 512M; } # NAME DISK: from a disk alone, never from a point
live=$(start live "$disk")
until_yes 200 "the live database does not answer" answers "$live"
sql "$live" 'CREATE TABLE saves (client int, n int, PRIMARY KEY (client, n))'
born=$(born "$live")

tunnel_to "$live" 5432
saves() { # CLIENT: one save after the other, each a transaction of its own. A line is an answer
    printf '%s\n' "SELECT format('INSERT INTO saves VALUES ($1, %s) RETURNING n', n) FROM generate_series(1, 1000000) AS n \\gexec" |
        docker run --rm -i --init --label "$LABEL" --network host -e PGPASSWORD=starting-password --entrypoint psql \
            "$VIRTAX_REGISTRY_PUSH/$IMAGE" -h 127.0.0.1 -p "${address##*:}" -U postgres -qAt -v ON_ERROR_STOP=1
}
for n in $(seq "$CLIENTS"); do in_background saves "$n" >"$WORK/client-$n" 2>>"$WORK/client-errors"; done
until_yes 200 "the clients do not save" all_save

echo "== $CUTS cuts, while $CLIENTS clients save"
points=()
for cut in $(seq "$CUTS"); do
    answered >"$WORK/before-$cut"
    points+=("$(point_of "cut-$cut" "$live")")
done
answered >"$WORK/after-the-last-cut"

look() { # CUT POINT
    local copy machine wrong=''
    copy=$(disk_in "cut-$1" "$2")
    machine=$(start "cut-$1" "$copy")
    until_yes 200 "cut $1: the database does not come back" answers "$machine"
    sql "$machine" "SELECT coalesce(max(n), 0), count(n) FROM generate_series(1, $CLIENTS) AS c LEFT JOIN saves ON client = c GROUP BY c ORDER BY c" >"$WORK/after-$1"
    v machine logs "$machine" >"$WORK/log-$1" 2>&1
    grep -q 'not properly shut down' "$WORK/log-$1" || wrong+=' NO-RECOVERY-IN-ITS-LOG'
    [ "$(born "$machine")" != "$born" ] || wrong+=' IT-HAS-THE-OLD-MEMORY'
    judge "$WORK/before-$1" "$WORK/after-$1" || wrong+=' A-SAVE-IS-MISSING'
    echo "cut $1: last answered before it: $(xargs <"$WORK/before-$1"), last there after it: $(cut -d '|' -f 1 "$WORK/after-$1" | xargs), how many: $(cut -d '|' -f 2 "$WORK/after-$1" | xargs):${wrong:- ok}"
    remove_machine "$machine"
    [ -z "$wrong" ]
}
failed=0
for from in $(seq 1 "$AT_ONCE" "$CUTS"); do
    looks=()
    for cut in $(seq "$from" $((from + AT_ONCE - 1))); do
        [ "$cut" -le "$CUTS" ] || continue
        in_background look "$cut" "${points[$((cut - 1))]}"
        looks+=($!)
    done
    for one in "${looks[@]}"; do wait "$one" || failed=$((failed + 1)); done
done

answered >"$WORK/at-the-end"
[ "$(born "$live")" = "$born" ] || { echo "FAILED: the live database has started again"; failed=$((failed + 1)); }
[ "$(paste "$WORK/after-the-last-cut" "$WORK/at-the-end" | awk '$2 > $1' | wc -l)" = "$CLIENTS" ] || { echo "FAILED: somebody could not go on saving"; failed=$((failed + 1)); }
echo "the live database: last answered at the end: $(xargs <"$WORK/at-the-end")"
echo "$CUTS cuts, $failed failed"
[ "$failed" = 0 ]
