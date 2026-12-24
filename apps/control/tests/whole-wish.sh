#!/usr/bin/env bash
# Golden path 1 with everything real except virtax and the AI: `control` in its `live` wiring, a real Postgres for each
# machine with a database, the real class app, and one wish from the sentence to the yes. The answers of the AI are the
# stored ones of evidence/ten-wishes/run/wish-03: whole_wish/stored_answers.py gives them in the place of `claude`, and
# only to the two questions that they were for. Nothing is asked of a real AI.
# Then once more, with everything new and one word of the stored code wrong: that wish must never be ready to try.
# If it fails, it says at which step the wish stands, and why.
# It needs Docker, and opens no port that another computer reaches. However it ends, it removes its containers,
# images and network. The last line says how it ended, and the exit code is 0 only when everything passed.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
RUN=whole-wish-$$-$RANDOM
CASES='right wrong'
cd "$ROOT"

work=$(mktemp -d)
program=''
part='the build'
clean() { # [CODE]: the exit code after a signal
    local code=${1:-$?} left case
    trap '' HUP INT TERM # once it cleans up, nothing stops it
    trap - EXIT
    # Before the rest, or it could still make a container. `timeout` ends its whole group.
    if [ -n "$program" ]; then kill "$program" 2>/dev/null && wait "$program" || true; fi
    left=$(docker ps -aq --filter "name=^$RUN-")
    [ -z "$left" ] || docker rm -fv $left >/dev/null || code=1
    left=$(for case in $CASES; do docker images -q "$RUN-$case"; done | sort -u)
    [ -z "$left" ] || docker image rm -f $left >/dev/null || code=1
    for case in $CASES; do docker network rm "$RUN-$case" >/dev/null 2>&1 || true; done
    rm -r "${work:?}"
    if [ "$code" = 0 ]; then echo "whole wish: passed, $SECONDS s"; else echo "whole wish: FAILED in $part, exit $code, $SECONDS s"; fi
    exit "$code"
}
trap clean EXIT
trap 'clean 130' INT # not `exit 130`: a second ctrl+c just after the first would end it without a cleanup
trap 'clean 143' TERM
trap 'clean 129' HUP

echo "== build"
# Its path, and not `cargo test` again below: that could wait for another build while the time limit runs.
test_program=$(cargo test -q --locked -p control --test whole_wish --no-run --message-format=json-render-diagnostics |
    jq -r 'select(.reason == "compiler-artifact" and .profile.test and .executable).executable')
[ -x "$test_program" ]
docker build -q -t "$RUN-right:plain" infra/images/postgres >/dev/null
# A point is a disk as after a power cut, so each copy recovers first. Postgres then syncs every file on its own, which
# takes 10 seconds and more in a container. This syncs them all at once. Saves reach the disk as before.
printf 'FROM %s\nCMD ["-c", "recovery_init_sync_method=syncfs"]\n' "$RUN-right:plain" |
    docker build -q -t "$RUN-right:postgres" - >/dev/null
docker build -q -t "$RUN-right:plain" guests/class-app >/dev/null
printf 'FROM %s\nENV APP_DATA_URL=http://data:9000\n' "$RUN-right:plain" |
    docker build -q -t "$RUN-right:release-1" - >/dev/null
for image in postgres release-1; do docker tag "$RUN-right:$image" "$RUN-wrong:$image"; done

# The names are invented: the fake of virtax knows which image each one is.
named() { printf '%s@sha256:%s' "$1" "$(printf "$2%.0s" {1..64})"; } # NAME DIGIT
VX_WISH_APP=$(named class-app a)
mkdir "$work/releases"
releases/make --to "$work/releases" --image "release-1=$VX_WISH_APP"
export VX_WISH_APP
export CONTROL_CLAUDE_ADDRESS=nobody@example.test
export CONTROL_VIRTAX_KEY=synthetic CONTROL_DOORMAN_KEY=synthetic-doorman-key-for-tests-0001
export CONTROL_MACHINE_DATABASE_PASSWORD=synthetic-$RANDOM$RANDOM-of-the-machines-0123456789

wish() { # CASE TEST
    local its=$work/$1 code=0
    part="the $1 answers"
    echo "== $part"
    # With a name that it doesn't have, the program would run nothing and end well.
    if [ "$("$test_program" --ignored --exact "$2" --list --format terse)" != "$2: test" ]; then
        echo "there is no test $2" >&2
        return 1
    fi
    export VX_WISH_RUN=$RUN-$1 VX_WISH_PROFILE=$its/live.json VX_WISH_SCRATCH=$its/apps
    # Without a way to the internet, as on virtax.
    docker network create --internal "$VX_WISH_RUN" >/dev/null
    VX_WISH_GATEWAY=$(docker network inspect -f '{{(index .IPAM.Config 0).Gateway}}' "$VX_WISH_RUN")
    export VX_WISH_GATEWAY
    # As evidence/golden-1/live.sh sets it up, but for the program. It is found only by this path.
    mkdir "$its"
    mkdir -m 700 "$its/ai" "$its/ai/scratch" "$its/ai/config"
    echo '{"spent_before_micro_dollars":0}' >"$its/ai/spent.jsonl"
    if [ "$1" = wrong ]; then touch "$its/ai/config/wrong"; fi
    jq --arg its "$its" --arg releases "$work/releases" --arg app "$VX_WISH_APP" \
        --arg database "$(named postgres c)" --arg program "$ROOT/apps/control/tests/whole_wish/stored_answers.py" \
        '.ledger_file = $its + "/ledger.sqlite" | .releases = $releases
        | .app_image = $app | .database_image = $database
        | . + {ai: "claude", ai_model: "claude-opus-5-6", ai_max_answer_tokens: 32000, ai_at_once: 1,
            ai_input_price: 4000000, ai_output_price: 20000000, ai_cap: 5000000, ai_folder: ($its + "/ai"),
            claude_program: $program, claude_scratch: ($its + "/ai/scratch"), claude_config: ($its + "/ai/config")}' \
        apps/control/profiles/live.json >"$its/live.json"
    CARGO_MANIFEST_DIR=$ROOT/apps/control timeout -k 5 800 "$test_program" --ignored --nocapture --exact "$2" &
    program=$!
    wait "$program" || code=$?
    program=''
    return "$code"
}
wish right a_sentence_becomes_an_app_of_ones_own_through_the_live_wiring
wish wrong a_change_that_fails_the_wishs_own_test_is_never_ready_to_try
