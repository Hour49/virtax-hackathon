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
export VX_PG_CONTAINER="vx-pg-$$-${RANDOM}"
container_id=''
cleanup() { if [[ -n "$container_id" ]]; then docker rm -fv "$container_id" >/dev/null 2>&1 || true; fi; }
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# PID 1 remains alive across an immediate PostgreSQL stop, so the crash test can restart
# the same durable data directory. --rm and the trap remove its anonymous volume too.
container_id=$(docker run --detach --rm --name "$VX_PG_CONTAINER" --label vx-test=data-tests-1 \
    --memory 1g --publish 127.0.0.1::5432 \
    --env POSTGRES_HOST_AUTH_METHOD=trust postgres:16-alpine \
    sh -c 'docker-entrypoint.sh postgres & exec tail -f /dev/null')
printf 'Postgres test container: %s (%s)\n' "$VX_PG_CONTAINER" "$container_id"
export VX_PG_PORT
VX_PG_PORT=$(docker port "$VX_PG_CONTAINER" 5432/tcp)
VX_PG_PORT=${VX_PG_PORT##*:}

# Readiness only; watchdogs never decide a concurrency assertion or advance domain time.
timeout 90 bash -c 'until docker exec "$VX_PG_CONTAINER" psql -h 127.0.0.1 -U postgres -Atqc "SELECT 1" >/dev/null 2>&1; do :; done'
docker exec "$VX_PG_CONTAINER" psql -U postgres -v ON_ERROR_STOP=1 -c \
    'CREATE ROLE vx_live LOGIN; CREATE ROLE vx_test LOGIN;' >/dev/null
docker exec "$VX_PG_CONTAINER" psql -U postgres -Atqc 'SELECT version()'
docker image inspect postgres:16-alpine --format '{{.Id}}'

# Preflight validates fixture SQL, lock observation, a real lost socket during COMMIT,
# and immediate crash/recovery before any adapter assertion can fail at its stub.
timeout --foreground 600 nice -n 15 cargo run --locked -j 2 -p yours-adapter-postgres --example postgres_fixture
timeout --foreground 600 nice -n 15 cargo test --locked -j 2 -p yours-adapter-postgres --test live_database -- --test-threads=1 --nocapture
