#!/usr/bin/env bash
# Golden path 1 with everything real except virtax and the AI: `control` in its `live` wiring, a real Postgres for each
# machine with a database, the real class app, and one wish from the sentence to the yes. The answers of the AI are the
# stored ones of evidence/ten-wishes/run/wish-03: whole_wish/stored_answers.py gives them in the place of `claude`, and
# only to the two questions that they were for. Nothing is asked of a real AI.
# If it fails, it says at which step the wish stands, and why.
# It needs Docker, and opens no port that another computer reaches. However it ends, it removes its containers,
# images and network. The last line says how it ended, and the exit code is 0 only when everything passed.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
RUN=whole-wish-$$-$RANDOM
cd "$ROOT"

work=$(mktemp -d)
program=''
part='the build'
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
    if [ "$code" = 0 ]; then echo "whole wish: passed, $SECONDS s"; else echo "whole wish: FAILED in $part, exit $code, $SECONDS s"; fi
    exit "$code"
}
trap clean EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

echo "== build"
# Its path, and not `cargo test` again below: that could wait for another build while the time limit runs.
test_program=$(cargo test -q --locked -p control --test whole_wish --no-run --message-format=json-render-diagnostics |
    jq -r 'select(.reason == "compiler-artifact" and .profile.test and .executable).executable')
[ -x "$test_program" ]
docker build -q -t "$RUN:plain" infra/images/postgres >/dev/null
# A point is a disk as after a power cut, so each copy recovers first. Postgres then syncs every file on its own, which
# takes 10 seconds and more in a container. This syncs them all at once. Saves reach the disk as before.
printf 'FROM %s\nCMD ["-c", "recovery_init_sync_method=syncfs"]\n' "$RUN:plain" |
    docker build -q -t "$RUN:postgres" - >/dev/null
docker build -q -t "$RUN:plain" guests/class-app >/dev/null
printf 'FROM %s\nENV APP_DATA_URL=http://data:9000\n' "$RUN:plain" | docker build -q -t "$RUN:release-1" - >/dev/null

# Without a way to the internet, as on virtax.
docker network create --internal "$RUN" >/dev/null
VX_WISH_GATEWAY=$(docker network inspect -f '{{(index .IPAM.Config 0).Gateway}}' "$RUN")

# The names are invented: the fake of virtax knows which image each one is.
named() { printf '%s@sha256:%s' "$1" "$(printf "$2%.0s" {1..64})"; } # NAME DIGIT
VX_WISH_APP=$(named class-app a)
mkdir "$work/releases"
releases/make --to "$work/releases" --image "release-1=$VX_WISH_APP"
# As evidence/golden-1/live.sh sets it up, but for the program. It is found only by this path.
mkdir -m 700 "$work/ai" "$work/ai/scratch" "$work/ai/config"
echo '{"spent_before_micro_dollars":0}' >"$work/ai/spent.jsonl"
jq --arg work "$work" --arg app "$VX_WISH_APP" --arg database "$(named postgres c)" \
    --arg program "$ROOT/apps/control/tests/whole_wish/stored_answers.py" \
    '.ledger_file = $work + "/ledger.sqlite" | .releases = $work + "/releases"
    | .app_image = $app | .database_image = $database
    | . + {ai: "claude", ai_model: "claude-opus-5-6", ai_max_answer_tokens: 32000, ai_at_once: 1,
        ai_input_price: 4000000, ai_output_price: 20000000, ai_cap: 5000000, ai_folder: ($work + "/ai"),
        claude_program: $program, claude_scratch: ($work + "/ai/scratch"), claude_config: ($work + "/ai/config")}' \
    apps/control/profiles/live.json >"$work/live.json"

export VX_WISH_APP VX_WISH_GATEWAY
export VX_WISH_RUN=$RUN VX_WISH_PROFILE=$work/live.json VX_WISH_SCRATCH=$work/apps
export CONTROL_CLAUDE_ADDRESS=nobody@example.test
export CONTROL_VIRTAX_KEY=synthetic CONTROL_DOORMAN_KEY=synthetic-doorman-key-for-tests-0001
export CONTROL_MACHINE_DATABASE_PASSWORD=synthetic-$RANDOM$RANDOM-of-the-machines-0123456789

echo "== the wish"
part='the wish'
cd apps/control
CARGO_MANIFEST_DIR=$PWD timeout -k 5 800 "$test_program" --ignored --nocapture &
program=$!
code=0
wait "$program" || code=$?
program=''
exit "$code"
