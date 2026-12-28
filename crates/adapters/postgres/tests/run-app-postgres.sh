#!/usr/bin/env bash
# The tests of an app package's data on a real Postgres, without Docker: `pgserver` from PyPI brings the server's programs,
# which run as ordinary processes and are reached only over a socket in a new folder. It has Postgres 16.2, and our image
# has 17. With VX_PG_ADMIN set, it uses that server: `host=... user=... password=...`, without a database.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../../.."
program=$(cargo test -q --locked -p yours-adapter-postgres --test app_database --no-run --message-format=json-render-diagnostics |
    jq -r 'select(.reason == "compiler-artifact" and .profile.test and .executable).executable')
[ -x "$program" ]
if [ -n "${VX_PG_ADMIN:-}" ]; then exec "$program" "$@"; fi
folder=$(mktemp -d "${TMPDIR:-/tmp}/vx-app-pg.XXXXXX")
bin=$(uv run --quiet --no-project --python 3.12 --with pgserver==0.1.4 python -c \
    'import importlib.util as u, pathlib; print(pathlib.Path(u.find_spec("pgserver").origin).parent / "pginstall/bin")')
stop() { # The server alone. The folder with its log stays.
    "$bin/pg_ctl" -D "$folder/data" -m immediate -w stop >/dev/null 2>&1 || true
}
trap stop EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
"$bin/initdb" -D "$folder/data" -U postgres -A trust -E UTF8 --no-locale >"$folder/initdb.log"
"$bin/pg_ctl" -D "$folder/data" -l "$folder/server.log" -w \
    -o "-k $folder -c listen_addresses='' -c max_connections=200" start >/dev/null
echo "Postgres $("$bin/postgres" --version | grep -o '[0-9.]*$'), its folder: $folder"
export VX_PG_ADMIN="host=$folder user=postgres"
"$program" "$@"
