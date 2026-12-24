#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../../../.."
if ! command -v docker >/dev/null || ! docker info >/dev/null 2>&1; then
    echo 'ERROR: real-Postgres tests require Docker and access to its daemon; nothing was skipped.' >&2
    exit 2
fi
command -v timeout >/dev/null || { echo 'ERROR: GNU timeout is required for the hang watchdog.' >&2; exit 2; }
ulimit -v 8388608
# The sandbox's normal Cargo registry is read-only. Keep downloaded dependencies in a
# disposable cache when necessary; no credentials or user Cargo configuration are copied.
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
if [[ ! -w "$CARGO_HOME/registry" ]]; then
    export CARGO_HOME="${VX_PG_CARGO_HOME:-$PWD/target/postgres-test-cargo}"
    mkdir -m 700 -p "$CARGO_HOME"
fi
# Resolve the official Postgres 17 image once, then use its immutable manifest digest.
image='postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325'
if ! docker image inspect "$image" >/dev/null 2>&1; then
    docker pull "$image"
fi

# Build once, serially. Only the already-built independent test processes run in parallel.
timeout --foreground 600 nice -n 15 cargo test --locked -j 2 -p yours-adapter-postgres \
    --test live_database --lib --no-run
timeout --foreground 600 nice -n 15 cargo build --locked -j 2 -p yours-adapter-postgres \
    --example postgres_fixture
logs=$(mktemp -d "${TMPDIR:-/tmp}/vx-pg-run.XXXXXX")
printf 'Postgres test logs: %s\n' "$logs"
parts=(preflight data quotas lists concurrency connections contracts port author)
containers=()
pids=()
cleanup() { # [CODE]: the exit code after a signal
    local code=${1:-$?} pid container
    trap '' HUP INT TERM # once it cleans up, nothing stops it
    trap - EXIT
    for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
    for container in "${containers[@]}"; do docker rm -fv "$container" >/dev/null 2>&1 || true; done
    for pid in "${pids[@]}"; do wait "$pid" 2>/dev/null || true; done
    exit "$code"
}
trap cleanup EXIT
trap 'cleanup 130' INT # not `exit 130`: a second ctrl+c just after the first would end it without a cleanup
trap 'cleanup 143' TERM
trap 'cleanup 129' HUP

run_part() (
    local part=$1
    export VX_PG_CONTAINER=$2
    export VX_PG_PORT
    remove_container() { # [CODE], as in `cleanup`
        local code=${1:-$?}
        trap '' HUP INT TERM
        trap - EXIT
        docker rm -fv "$VX_PG_CONTAINER" >/dev/null 2>&1 || true
        exit "$code"
    }
    trap remove_container EXIT
    trap 'remove_container 130' INT
    trap 'remove_container 143' TERM
    trap 'remove_container 129' HUP
    # Keep PID 1 alive across the crash tests; remove this container and its volume on exit.
    docker run --detach --rm --name "$VX_PG_CONTAINER" --label vx-test=data-tests-1 \
        --memory 1g --publish 127.0.0.1::5432 \
        --env POSTGRES_HOST_AUTH_METHOD=trust "$image" \
        sh -c 'docker-entrypoint.sh postgres & exec tail -f /dev/null'
    printf 'Postgres part: %s; container: %s\n' "$part" "$VX_PG_CONTAINER"
    VX_PG_PORT=$(docker port "$VX_PG_CONTAINER" 5432/tcp)
    VX_PG_PORT=${VX_PG_PORT##*:}
    # Readiness/hang watchdogs only; observed database locks decide test ordering.
    timeout 90 bash -c 'until docker exec "$VX_PG_CONTAINER" psql -h 127.0.0.1 -U postgres -Atqc "SELECT 1" >/dev/null 2>&1; do :; done'
    docker exec "$VX_PG_CONTAINER" psql -U postgres -v ON_ERROR_STOP=1 -c \
        'CREATE ROLE vx_live LOGIN; CREATE ROLE vx_test LOGIN;' >/dev/null
    docker exec "$VX_PG_CONTAINER" psql -U postgres -Atqc 'SELECT version()'
    if [[ "$part" == preflight ]]; then
        timeout --foreground 600 nice -n 15 cargo run --locked -j 2 -p yours-adapter-postgres \
            --example postgres_fixture 2>&1 | tee "$logs/$part-tests.log"
        grep -q '^fixture preflight OK:' "$logs/$part-tests.log" || {
            echo 'ERROR: fixture preflight did not finish its assertions.' >&2; exit 1;
        }
        return
    fi
    local selection=(--test live_database)
    local filters=()
    local threads=1
    case "$part" in
        data|quotas|concurrency|connections|contracts) filters=("$part::") ;;
        # Each of its tests has databases of its own, and none stops the server.
        lists) filters=("$part::"); threads=2 ;;
        port) filters=(live_store_and_release_state_port_suite --exact) ;;
        author) selection=(--lib); filters=(--ignored) ;;
        *) echo "ERROR: unknown test part: $part" >&2; exit 2 ;;
    esac
    timeout --foreground 600 nice -n 15 cargo test --locked -j 2 -p yours-adapter-postgres \
        "${selection[@]}" -- "${filters[@]}" --test-threads="$threads" --nocapture 2>&1 | tee "$logs/$part-tests.log"
    # Cargo exits successfully even when a filter matches nothing. That is a failed part.
    grep -Eq '^test result: ok\. [1-9][0-9]* passed; 0 failed;' "$logs/$part-tests.log" || {
        echo "ERROR: $part ran zero tests or has no successful test summary." >&2; exit 1;
    }
)

for part in "${parts[@]}"; do
    container="vx-pg-$$-${RANDOM}-$part"
    containers+=("$container")
    run_part "$part" "$container" >"$logs/$part.log" 2>&1 &
    pids+=("$!")
done
status=0
for index in "${!pids[@]}"; do
    result=0
    wait "${pids[$index]}" || result=$?
    cat "$logs/${parts[$index]}.log"
    printf 'Part %s exited %s\n' "${parts[$index]}" "$result"
    if (( result != 0 )); then status=1; fi
done
# All workers have been reaped. Leave their logs, but never their containers.
pids=()
exit "$status"
