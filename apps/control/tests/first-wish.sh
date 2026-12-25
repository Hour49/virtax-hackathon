#!/usr/bin/env bash
# A whole wish on the real class app, without virtax: tests/first_wish/main.rs says what is real and what is not.
#
#     first-wish.sh stage           without the AI: does a right change pass, and a wrong one not? Under a minute
#     first-wish.sh ai FOLDER [N]   one attempt with the real AI, through `claude -p`. Up to half an hour. N is the number
#                                   of a wish in evidence/plans/wishes.md: only its role and its words are read
#     first-wish.sh cards FOLDER N WHO   one question about wish N of evidence/ten-wishes: what did the words leave open?
#                                   WHO is writer or reader (evidence/ten-wishes/cards), or product: the text of the builder
#
# `ai` and `cards` need CLAUDE_PROGRAM, CLAUDE_CONFIG_DIR and CLAUDE_ADDRESS (docs/specs/04-wish-builder.md), and cost a part of
# the plan of that account. All attempts with one FOLDER share its ledger, client/spent.jsonl, with a cap of
# FIRST_WISH_CAP micro-dollars of list price, or 5 dollars. A person writes its first line.
# FIRST_WISH_PROGRAM is the built test program, if there is one.
#
# The app runs in a container without a way out. It opens no port on this computer to anybody else, and it is removed
# however this ends.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
RUN=first-wish-$$-$RANDOM
what=${1:-}
case $what in
    stage)
        tests=(the_stage_tells_a_right_change_from_a_wrong_one cards::a_stored_check_is_shown_only_with_its_change)
        limit=300
        ;;
    ai | cards)
        tests=(a_wish_through_claude_p) limit=4200
        if [ "$what" = cards ]; then
            tests=(cards::the_cards_of_a_stored_wish)
            export FIRST_WISH_ASKED=${4:?writer, reader or product}
        fi
        FIRST_WISH_FOLDER=$(realpath "${2:?a folder}")
        export FIRST_WISH_FOLDER
        [ -z "${3:-}" ] || export FIRST_WISH_NUMBER=$3
        export FIRST_WISH_CAP=${FIRST_WISH_CAP:-5000000}
        : "${CLAUDE_PROGRAM:?}" "${CLAUDE_CONFIG_DIR:?}" "${CLAUDE_ADDRESS:?}"
        ;;
    *) echo "usage: $0 stage | ai FOLDER [N] | cards FOLDER N writer|reader|product" >&2; exit 2 ;;
esac
cd "$ROOT"

clean() {
    local code=$?
    trap - EXIT
    docker rm -fv "$RUN" >/dev/null 2>&1 || true
    docker network rm "$RUN" >/dev/null 2>&1 || true
    docker image rm "$RUN" >/dev/null 2>&1 || true
    exit "$code"
}
trap clean EXIT

program=${FIRST_WISH_PROGRAM-}
if [ -z "${FIRST_WISH_PROGRAM+set}" ]; then
    program=$(cargo test --locked -p control --test first_wish --no-run --message-format=json-render-diagnostics |
        jq -r 'select(.reason == "compiler-artifact" and .target.name == "first_wish") | .executable // empty')
fi
[ -x "$program" ] || { echo "no test program" >&2; exit 1; }
docker build -q -t "$RUN" guests/class-app >/dev/null

# The test program runs on this computer, because the AI needs the network. `--internal` leaves the app only the way
# to the address of this computer in its own network, and there only the data endpoint listens for it.
docker network create --internal "$RUN" >/dev/null
gateway=$(docker network inspect -f '{{(index .IPAM.Config 0).Gateway}}' "$RUN")
docker run -d --name "$RUN" --network "$RUN" --memory 512m -e "APP_DATA_URL=http://$gateway:9000" "$RUN" >/dev/null
CLASS_APP_HOST=$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$RUN")
export CLASS_APP_HOST CLASS_APP_NAME=$RUN CLASS_APP_DATA=$gateway:9000
for _ in $(seq 100); do
    curl -sf -m 2 -o /dev/null "http://$CLASS_APP_HOST/health" && break
    sleep 0.2
done
timeout "$limit" "$program" --ignored --exact "${tests[@]}" --test-threads 1 --nocapture
