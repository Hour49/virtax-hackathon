#!/usr/bin/env bash
# Golden path 2 with everything real except virtax: `control` in its `live` wiring, a real Postgres for each
# machine with a database, both releases of the real class app, and two wishes. Three to seven minutes when built,
# and under 300 MB.
# It needs Docker, and opens no port that another computer reaches. However it ends, it removes its containers,
# images and network.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
RUN=whole-update-$$-$RANDOM
cd "$ROOT"

work=$(mktemp -d)
program=''
clean() {
    local code=$? left
    trap - EXIT
    # First of all, or it could still make a container. `timeout` ends its whole group.
    if [ -n "$program" ]; then kill "$program" 2>/dev/null && wait "$program" || true; fi
    left=$(docker ps -aq --filter "name=^$RUN-")
    [ -z "$left" ] || docker rm -fv $left >/dev/null || code=1
    left=$(docker images -q "$RUN" | sort -u)
    [ -z "$left" ] || docker image rm -f $left >/dev/null || code=1
    docker network rm "$RUN" >/dev/null 2>&1 || true
    rm -r "${work:?}"
    exit "$code"
}
trap clean EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

echo "== build"
cargo test -q --locked -p control --test whole_update --no-run
docker build -q -t "$RUN:postgres" infra/images/postgres >/dev/null
for release in "release-1 class-app" "release-2 class-app-v2"; do
    read -r id guest <<<"$release"
    docker build -q -t "$RUN:plain" "guests/$guest" >/dev/null
    printf 'FROM %s\nENV APP_DATA_URL=http://data:9000\n' "$RUN:plain" | docker build -q -t "$RUN:$id" - >/dev/null
done

# Without a way to the internet, as on virtax.
docker network create --internal "$RUN" >/dev/null
VX_UPDATE_GATEWAY=$(docker network inspect -f '{{(index .IPAM.Config 0).Gateway}}' "$RUN")

# The names are invented: the fake of virtax knows which image each one is.
named() { printf '%s@sha256:%s' "$1" "$(printf "$2%.0s" {1..64})"; } # NAME DIGIT
VX_UPDATE_release_1=$(named class-app a)
VX_UPDATE_release_2=$(named class-app b)
mkdir "$work/releases"
releases/make --to "$work/releases" --image "release-1=$VX_UPDATE_release_1" --image "release-2=$VX_UPDATE_release_2"
jq --arg work "$work" --arg app "$VX_UPDATE_release_1" --arg database "$(named postgres c)" \
    '.ledger_file = $work + "/ledger.sqlite" | .releases = $work + "/releases"
    | .app_image = $app | .database_image = $database' apps/control/profiles/live.json >"$work/live.json"

export VX_UPDATE_GATEWAY VX_UPDATE_release_1 VX_UPDATE_release_2
export VX_UPDATE_RUN=$RUN VX_UPDATE_PROFILE=$work/live.json VX_UPDATE_SCRATCH=$work/apps
export CONTROL_VIRTAX_KEY=synthetic CONTROL_DOORMAN_KEY=synthetic-doorman-key-for-tests-0001
export CONTROL_MACHINE_DATABASE_PASSWORD=synthetic-$RANDOM$RANDOM-of-the-machines-0123456789

echo "== the update"
timeout -k 5 1000 cargo test -q --locked -p control --test whole_update -- --ignored --nocapture &
program=$!
code=0
wait "$program" || code=$?
program=''
exit "$code"
