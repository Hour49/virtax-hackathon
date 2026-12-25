#!/usr/bin/env bash
# Does Postgres end a transaction because its container stood still? Three containers for each length of the pause, all at
# the same time, 15 seconds. The client waits 2 seconds between its two statements, so without a pause it is far below
# our limit. It needs Docker, and makes no network and opens no port: a client shares the network of its server.
# The exit code is 0 only if every pause of 0 and 3 seconds did no harm, and every one of 7 ended the transaction.
set -euo pipefail

cd "$(dirname "$0")/../../.."
IMAGE=$(sed -n 's/^FROM //p' infra/images/postgres/Dockerfile)
# The setting of our own connections.
LIMIT=$(grep -o "SET idle_in_transaction_session_timeout = '5s'" crates/adapters/postgres/src/v1/pool.rs)
RUN=stands-still-$$
work=$(mktemp -d)
tries=()
# Each try is a group of processes, so that all of it can be ended.
set -m
clean() { # [CODE]: the exit code after a signal
    local code=${1:-$?} one left
    trap '' HUP INT TERM # once it cleans up, nothing stops it
    trap - EXIT
    for one in "${tries[@]}"; do kill -- "-$one" 2>/dev/null || true; done
    for one in "${tries[@]}"; do
        for _ in {1..50}; do pgrep -g "$one" >/dev/null || break; sleep 0.1; done
        kill -KILL -- "-$one" 2>/dev/null || true
    done
    left=$(docker ps -aq --filter "name=^$RUN-")
    [ -z "$left" ] || docker rm -fv $left >/dev/null || code=1
    rm -r "${work:?}"
    exit "$code"
}
trap clean EXIT
trap 'clean 130' INT # not `exit 130`: a second ctrl+c just after the first would end it without a cleanup
trap 'clean 143' TERM
trap 'clean 129' HUP

still() { # SECONDS TRY
    local server=$RUN-$1-$2 heard=$work/$1-$2 client said since=$SECONDS
    until docker exec "$server" pg_isready -q -h 127.0.0.1; do
        [ $((SECONDS - since)) -lt 60 ] || { echo "$server does not start"; return 1; }
        sleep 0.3
    done
    printf '%s\n' "$LIMIT;" 'BEGIN READ ONLY;' "SELECT 'first';" '\! sleep 2' "SELECT 'second';" 'COMMIT;' |
        timeout --foreground 60 docker run --rm -i --name "$server-client" --memory 100m --network "container:$server" -e PGPASSWORD=synthetic "$IMAGE" \
            psql -h 127.0.0.1 -U postgres -qAt -v VERBOSITY=verbose >"$heard" 2>&1 &
    client=$!
    until grep -qs '^first$' "$heard"; do kill -0 "$client" 2>/dev/null || break; sleep 0.05; done
    if [ "$1" != 0 ]; then docker pause "$server" >/dev/null; sleep "$1"; docker unpause "$server" >/dev/null; fi
    wait "$client" || true
    said=$(sed -n '2p' "$heard")
    echo "stood still for $1 s, try $2: $said"
    case $1 in 7) [[ $said == *25P03* ]] ;; *) [ "$said" = second ] ;; esac
}

for try in 1 2 3; do for seconds in 0 3 7; do
    docker run -d --name "$RUN-$seconds-$try" --memory 100m --network none -e POSTGRES_PASSWORD=synthetic "$IMAGE" >/dev/null
done; done
for try in 1 2 3; do for seconds in 0 3 7; do still "$seconds" "$try" & tries+=($!); done; done
code=0
for one in "${tries[@]}"; do wait "$one" || code=1; done
[ "$code" = 0 ] && echo "stands still: as expected" || echo "stands still: NOT as expected"
exit "$code"
