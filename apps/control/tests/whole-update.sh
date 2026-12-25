#!/usr/bin/env bash
# Golden path 2 with everything real except virtax: `control` in its `live` wiring, a real Postgres for each
# machine with a database, both releases of the real class app, three wishes, and one that is built on another wish.
# Three to nine minutes when built, and under 300 MB.
# It needs Docker, and opens no port that another computer reaches. However it ends, it removes its containers,
# images and network. The last line says how it ended, and the exit code is 0 only when everything passed.
#
# With TAKE_FACTS, an empty folder, it is a rehearsal of the film: demo/record/update-take.sh, started beside this with
# the same folder, presses the owner's buttons (take-hooks.sh). Every check is the same.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
die() { echo "whole update: $*" >&2; exit 1; }
. "$ROOT/apps/control/tests/take-hooks.sh"
take_folder_is_empty
RUN=whole-update-$$-$RANDOM
cd "$ROOT"

work=$(mktemp -d)
program=''
part='the build'
clean() { # [CODE]: the exit code after a signal
    local code=${1:-$?} left
    trap '' HUP INT TERM # once it cleans up, nothing stops it
    trap - EXIT
    # Before the rest, or it could still make a container. `timeout` ends its whole group.
    if [ -n "$program" ]; then kill "$program" 2>/dev/null && wait "$program" || true; fi
    # Our page after a failed read says nothing about why, and neither does the log of `control`. Postgres does.
    if [ "$code" != 0 ]; then
        for left in $(docker ps -a --format '{{.Names}}' --filter "name=^$RUN-"); do
            docker logs --timestamps "$left" 2>&1 | grep -E ' (FATAL|PANIC|ERROR): ' | tail -n 20 | sed "s/^/$left: /" >&2 || true
        done
    fi
    left=$(docker ps -aq --filter "name=^$RUN-")
    [ -z "$left" ] || docker rm -fv $left >/dev/null || code=1
    left=$(docker images -q "$RUN" | sort -u)
    [ -z "$left" ] || docker image rm -f $left >/dev/null || code=1
    docker network rm "$RUN" >/dev/null 2>&1 || true
    rm -r "${work:?}"
    take_hears over "$code" || true
    if [ "$code" = 0 ]; then echo "whole update: passed, $SECONDS s"; else echo "whole update: FAILED in $part, exit $code, $SECONDS s"; fi
    exit "$code"
}
trap clean EXIT
trap 'clean 130' INT # not `exit 130`: a second ctrl+c just after the first would end it without a cleanup
trap 'clean 143' TERM
trap 'clean 129' HUP

echo "== build"
# Its path, and not `cargo test` again below: that could wait for another build while the time limit runs.
test_program=$(cargo test -q --locked -p control --test whole_update --no-run --message-format=json-render-diagnostics |
    jq -r 'select(.reason == "compiler-artifact" and .profile.test and .executable).executable')
[ -x "$test_program" ]
docker build -q -t "$RUN:plain" infra/images/postgres >/dev/null
# A point is a disk as after a power cut, so each copy recovers first. Postgres then syncs every file on its own, which
# takes 10 seconds and more in a container. This syncs them all at once. Saves reach the disk as before.
# And its log has each ERROR too, which the image leaves out: after a red run they are printed (see clean).
printf 'FROM %s\nCMD ["-c", "recovery_init_sync_method=syncfs", "-c", "log_min_messages=error"]\n' "$RUN:plain" | docker build -q -t "$RUN:postgres" - >/dev/null
# For a copy, which gets the data of a point.
printf 'FROM %s\nRUN rm -r "$PGDATA"\n' "$RUN:postgres" | docker build -q -t "$RUN:postgres-empty" - >/dev/null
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
# Somebody has to be allowed to press "Begin" on the owner's page.
if is_filmed; then
    jq '.owners = ["teacher-1"]' "$work/live.json" >"$work/with-owner.json"
    mv "$work/with-owner.json" "$work/live.json"
fi

export VX_UPDATE_GATEWAY VX_UPDATE_release_1 VX_UPDATE_release_2
export VX_UPDATE_RUN=$RUN VX_UPDATE_PROFILE=$work/live.json VX_UPDATE_SCRATCH=$work/apps
export CONTROL_VIRTAX_KEY=synthetic CONTROL_DOORMAN_KEY=synthetic-doorman-key-for-tests-0001
export CONTROL_MACHINE_DATABASE_PASSWORD=synthetic-$RANDOM$RANDOM-of-the-machines-0123456789

cd apps/control
echo "== the stand-in's points"
part="the stand-in's points"
CARGO_MANIFEST_DIR=$PWD timeout -k 5 120 "$test_program" --ignored --nocapture points:: &
program=$!
wait "$program"
echo "== the update"
part='the update'
CARGO_MANIFEST_DIR=$PWD timeout -k 5 "$(is_filmed && echo 2400 || echo 1000)" "$test_program" --ignored --nocapture --skip points:: &
program=$!
code=0
wait "$program" || code=$?
program=''
exit "$code"
