#!/usr/bin/env bash
# A whole wish on the app of a package, without virtax: tests/package_wish/main.rs says what is real and what is not.
#
#     package-wish.sh stage           without the AI: the three wishes that we wrote by hand (guests/team-app/wishes)
#     package-wish.sh ai FOLDER WISH  one attempt with the real AI, through `claude -p`. Up to half an hour. WISH is a folder in
#                                     guests/team-app/wishes: only who asks and the words are read
#
#     package-wish.sh again FOLDER WISH FAILURE.json
#                                     the real AI builds the stored code of that wish (evidence/team-app-wishes) again on release 2, as an
#                                     update asks it: tests/package_wish/again.rs. FAILURE is what the wish's check said about the old code
#                                     there. It is one question, and it needs no container
#
# `ai` and `again` need CLAUDE_PROGRAM, CLAUDE_CONFIG_DIR and CLAUDE_ADDRESS (docs/specs/04-wish-builder.md), and cost a part of the plan
# of that account. All attempts with one FOLDER share its ledger, client/spent.jsonl, with a cap of PACKAGE_WISH_CAP
# micro-dollars of list price, or 5 dollars. A person writes its first line.
# PACKAGE_WISH_PROGRAM is the built test program, if there is one.
#
# The app runs in a container without a way out, and it is removed however this ends.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
RUN=package-wish-$$-$RANDOM
case ${1:-} in
    stage) test=the_wishes_that_we_wrote_by_hand_go_through limit=300 ;;
    ai | again)
        test=a_wish_through_claude_p limit=2400
        [ "$1" = ai ] || {
            test=again::a_wish_is_built_again_through_claude_p
            PACKAGE_WISH_FAILURE=$(realpath "${4:?the failure of the old code}")
            export PACKAGE_WISH_FAILURE
        }
        PACKAGE_WISH_FOLDER=$(realpath "${2:?a folder}") PACKAGE_WISH=${3:?a wish}
        export PACKAGE_WISH_FOLDER PACKAGE_WISH PACKAGE_WISH_CAP=${PACKAGE_WISH_CAP:-5000000}
        : "${CLAUDE_PROGRAM:?}" "${CLAUDE_CONFIG_DIR:?}" "${CLAUDE_ADDRESS:?}"
        ;;
    *) echo "usage: $0 stage | ai FOLDER WISH | again FOLDER WISH FAILURE.json" >&2; exit 2 ;;
esac
cd "$ROOT"

clean() {
    local code=$?
    trap - EXIT
    if [ "$code" != 0 ]; then
        docker inspect -f 'the container: {{.State.Status}}, exit {{.State.ExitCode}}, out of memory: {{.State.OOMKilled}}' "$RUN" || true
        docker logs --tail 20 "$RUN" || true
    fi
    docker rm -fv "$RUN" >/dev/null 2>&1 || true
    docker network rm "$RUN" >/dev/null 2>&1 || true
    docker image rm "$RUN" >/dev/null 2>&1 || true
    exit "$code"
}
trap clean EXIT

program=${PACKAGE_WISH_PROGRAM-}
if [ -z "$program" ]; then
    program=$(cargo test --locked -p control --test package_wish --no-run --message-format=json-render-diagnostics |
        jq -r 'select(.reason == "compiler-artifact" and .target.name == "package_wish") | .executable // empty')
fi
[ -x "$program" ] || { echo "no test program" >&2; exit 1; }
if [ "$1" = again ]; then
    trap - EXIT
    exec timeout "$limit" "$program" --ignored --exact "$test" --nocapture
fi
docker build -q -t "$RUN" guests/team-app >/dev/null

# The test program runs beside the container, because the AI needs the network. `--internal` leaves the app only the way
# to the address of this computer in its own network, and there only the data endpoint listens for it.
docker network create --internal "$RUN" >/dev/null
gateway=$(docker network inspect -f '{{(index .IPAM.Config 0).Gateway}}' "$RUN")
docker run -d --name "$RUN" --network "$RUN" --memory 512m -e "APP_DATA_URL=http://$gateway:9000" "$RUN" >/dev/null
CLASS_APP_HOST=$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$RUN")
export CLASS_APP_HOST CLASS_APP_NAME=$RUN CLASS_APP_DATA=$gateway:9000
for _ in $(seq 100); do
    curl -s -m 2 -o /dev/null "http://$CLASS_APP_HOST/health" && break
    sleep 0.2
done
timeout "$limit" "$program" --ignored --exact "$test" --test-threads 1 --nocapture
