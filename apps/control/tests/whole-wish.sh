#!/usr/bin/env bash
# Golden path 1 with everything real except virtax and the AI: `control` in its `live` wiring, a real Postgres for each
# machine with a database, the real class app, and one wish from the sentence to the yes. The answers of the AI are the
# stored ones of evidence/ten-wishes about wish 3: whole_wish/stored_answers.py gives them in the place of `claude`, and
# only to the three questions that they were for. Nothing is asked of a real AI.
# Then once more, with everything new and one word of the stored code wrong: that wish must never be ready to try.
# If it fails, it says at which step the wish stands, and why.
#
# `whole-wish.sh update` is the rehearsal of evidence/golden-1/live.sh with UPDATE=yes: the people in Chromium make a wish, and then
# the owner begins release 2. Twice, with everything new: with the stored version of the wish, which has to be built again
# because release 2 has renamed what it reads, and with one that collides with release 2 and that nobody can build again. It needs `npm ci --ignore-scripts` in evidence/browser.
#
# `whole-wish.sh film` is the rehearsal of evidence/golden-1/live.sh with WISHER=teacher-1, UPDATE=yes and FILM=yes: one wish, of the teacher, whose tab is
# filmed from the empty page until she has opened the app after release 2. Its stored answers are those to wish 1 of evidence/ten-wishes. It also needs `npm ci --ignore-scripts`.
#
# `whole-wish.sh people` is the rehearsal of evidence/golden-1/live.sh as it is without any setting: the people of that run in Chromium, and in the end
# the wish that has to be stopped (spec 11). The "no" to it is an answer that we wrote ourselves. It needs `npm ci --ignore-scripts` too.
#
# `whole-wish.sh shared` is the rehearsal of evidence/golden-1/live.sh with SHARED=yes: one parent keeps a wish, the owner opens it to others, the other
# parent keeps it too, and then the owner takes it back (spec 13). The three checks that ask virtax itself are left out, and it says so. It needs `npm ci --ignore-scripts` too.
#
# `whole-wish.sh ten N...` is the rehearsal of evidence/golden-1/live.sh with WISH=N, for each of these numbers: one of the ten wishes of evidence/plans/wishes.md,
# with the stored answers of evidence/ten-wishes and the cap of the live run. "Is it okay?" has our own answers for wishes 4 to 10. It needs `npm ci --ignore-scripts` too.
#
# `whole-wish.sh package` starts the same `control` with the app of guests/team-app and its package (spec 10), in place of
# the class app: people work in their teams, and then a wish goes from the sentence to the yes, with the
# answers of the AI in evidence/team-app-wishes. Then the same with one word of the stored code wrong.
# `whole-wish.sh package-people` is the rehearsal of evidence/golden-1/live.sh with APP=team-app: the people of that run in Chromium, on the
# second app, with the same stored answers. It needs `npm ci --ignore-scripts` in evidence/browser too.
#
# `whole-wish.sh package-update`: three people of the team app have a wish, and its owner begins release 2, which has contract 2
# (guests/team-app-v2). One wish comes along. The other two don't fit the new contract, which has another name for one field, and
# are built again with the AI's stored answers to that. Then the same without those answers: one of
# them stays on the old version, on the new tables, and the other one gets the main app. Somebody saves all the time. With VX_WISH_ONLY=next or kept, only one of the
# two, so that both can run at the same moment. VX_WISH_PAGES names a folder for the pages that the owner is asked about.
#
# `whole-wish.sh many`: all 60 people of the team app, 16 of them in a version of their own, press at the same moments.
# At least five saves have to be open at the same time. Nothing may be lost,
# there twice, or seen by another team. VX_WISH_RAW names a file for its raw output, one line for each save,
# and VX_WISH_STATEMENTS one for how long each statement of Postgres took meanwhile. With VX_WISH_SHORT, only three have a version: to try the test itself.
#
# It needs Docker, and opens no port that another computer reaches. However it ends, it removes its containers,
# images and network. The last line says how it ended, and the exit code is 0 only when everything passed.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
RUN=whole-wish-$$-$RANDOM
CASES='right wrong'
case "$#$*" in 0) ;; 1update) CASES='comes stays' ;; 1film) CASES=film ;; 1people) CASES=class ;; 1shared) CASES=shared ;; 1package) CASES='package waiting-for unlike' ;; 1package-people) CASES=people ;; 1package-update) CASES='next kept' ;; 1many) CASES='many' ;; [2-9]ten\ * | 1[01]ten\ *) shift; CASES=$(printf 'ten-%s ' "$@"); CASES=${CASES% } ;; *) echo "usage: $0 [update | film | people | shared | package | package-people | package-update | many | ten N...]" >&2; exit 2 ;; esac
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

first=${CASES%% *}
echo "== build"
# Its path, and not `cargo test` again below: that could wait for another build while the time limit runs.
test_program=$(cargo test -q --locked -p control --test whole_wish --no-run --message-format=json-render-diagnostics |
    jq -r 'select(.reason == "compiler-artifact" and .profile.test and .executable).executable')
[ -x "$test_program" ]
docker build -q -t "$RUN-$first:plain" infra/images/postgres >/dev/null
# A point is a disk as after a power cut, so each copy recovers first. Postgres then syncs every file on its own, which
# takes 10 seconds and more in a container. This syncs them all at once. Saves reach the disk as before.
printf 'FROM %s\nCMD ["-c", "recovery_init_sync_method=syncfs"]\n' "$RUN-$first:plain" |
    docker build -q -t "$RUN-$first:postgres" - >/dev/null
# For a copy, which gets the data of a point.
printf 'FROM %s\nRUN rm -r "$PGDATA"\n' "$RUN-$first:postgres" | docker build -q -t "$RUN-$first:postgres-empty" - >/dev/null
NEXT_APP=
case $first in package | people | many) APP=guests/team-app ;; next) APP=guests/team-app NEXT_APP=guests/team-app-v2 ;; comes | film) APP=guests/class-app NEXT_APP=guests/class-app-v2 ;; *) APP=guests/class-app ;; esac
docker build -q -t "$RUN-$first:plain" "$APP" >/dev/null
printf 'FROM %s\nENV APP_DATA_URL=http://data:9000\n' "$RUN-$first:plain" |
    docker build -q -t "$RUN-$first:release-1" - >/dev/null
if [ -n "$NEXT_APP" ]; then
    docker build -q -t "$RUN-$first:plain" "$NEXT_APP" >/dev/null
    printf 'FROM %s\nENV APP_DATA_URL=http://data:9000\n' "$RUN-$first:plain" | docker build -q -t "$RUN-$first:release-2" - >/dev/null
fi
for image in $(docker images --format '{{.Tag}}' "$RUN-$first"); do
    for other in ${CASES#* }; do docker tag "$RUN-$first:$image" "$RUN-$other:$image"; done
done

# The names are invented: the fake of virtax knows which image each one is.
named() { printf '%s@sha256:%s' "$1" "$(printf "$2%.0s" {1..64})"; } # NAME DIGIT
VX_WISH_APP=$(named "${APP#guests/}" a)
mkdir "$work/releases"
VX_WISH_NEXT_APP=$(named class-app b)
if [ -n "$NEXT_APP" ]; then export VX_WISH_NEXT_APP; else VX_WISH_NEXT_APP=; fi
OF_PACKAGE=() PACKAGES='[]' OWNER=teacher-2
if [ "$APP" = guests/team-app ]; then
    OWNER=ilse-marrow
    for one in "$APP" $NEXT_APP; do OF_PACKAGE+=(--package "$one"); done
    PACKAGES=$(jq -nc --arg root "$ROOT" '[$ARGS.positional[] | "\($root)/\(.)/package"]' --args "$APP" $NEXT_APP)
fi
releases/make --to "$work/releases" "${OF_PACKAGE[@]}" --image "release-1=$VX_WISH_APP" ${VX_WISH_NEXT_APP:+--image "release-2=$VX_WISH_NEXT_APP"}
export VX_WISH_APP
export CONTROL_CLAUDE_ADDRESS=nobody@example.test
export CONTROL_VIRTAX_KEY=synthetic CONTROL_DOORMAN_KEY=synthetic-doorman-key-for-tests-0001
export CONTROL_MACHINE_DATABASE_PASSWORD=synthetic-$RANDOM$RANDOM-of-the-machines-0123456789

wish() { # CASE TEST. For `update`, `film`, `people`, `shared` and `package-people` no test: the program of the live run
    local its=$work/$1 code=0
    part="the $1 answers"
    echo "== $part"
    # With a name that it doesn't have, the program would run nothing and end well.
    if [ $# = 2 ] && [ "$("$test_program" --ignored --exact "$2" --list --format terse)" != "$2: test" ]; then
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
    case $1 in wrong | unlike) touch "$its/ai/config/wrong" ;; stays) touch "$its/ai/config/collides" ;; kept) touch "$its/ai/config/unanswered" ;; esac
    # The cap: `update` has no stored answer about the cards, and both of its wishes ask for one. A question that gets no answer counts with all
    # that was reserved for it, about 2 dollars. With a cap of 5, the update could not ask for the code any more, and would wait for ever.
    # `many` asks for 16 wishes, and each stored answer counts with its price. On a busy computer they take many minutes.
    local cap=10000000 at_once=1 longest=800
    [ "$first" != next ] || { cap=20000000; longest=1500; } # as in `update`, and it asks again and again for a wish that has no answer
    [[ $first != ten-* ]] || cap=3000000 # as in the live run
    [ "$first" != many ] || { cap=40000000; at_once=4; longest=2400; }
    jq --arg its "$its" --argjson cap "$cap" --argjson at_once "$at_once" --arg releases "$work/releases" --arg app "$VX_WISH_APP" \
        --arg database "$(named postgres c)" --arg program "$ROOT/apps/control/tests/whole_wish/stored_answers.py" \
        --arg owner "$([ -z "$VX_WISH_NEXT_APP" ] && [ "$first" != shared ] || echo "$OWNER")" --argjson package "$PACKAGES" \
        '.ledger_file = $its + "/ledger.sqlite" | .releases = $releases
        | .app_image = $app | .database_image = $database
        | if $owner == "" then . else .owners = [$owner] end
        | if $package == [] then . else del(.school) | .package = $package end
        | . + {ai: "claude", ai_model: "claude-opus-5-6", ai_max_answer_tokens: 32000, ai_at_once: $at_once,
            ai_input_price: 4000000, ai_output_price: 20000000, ai_cap: $cap, ai_folder: ($its + "/ai"),
            claude_program: $program, claude_scratch: ($its + "/ai/scratch"), claude_config: ($its + "/ai/config")}' \
        apps/control/profiles/live.json >"$its/live.json"
    case $first in comes | film | class | shared | people | ten-*) # for the program of the live run: the system chooses its two ports
        jq '.public_address = "127.0.0.1:0" | .data_address = "127.0.0.1:0"' "$its/live.json" >"$its/free.json"
        mv "$its/free.json" "$its/live.json" ;;
    esac
    if [ "$first" = comes ] || [ "$first" = film ]; then
        "$ROOT/evidence/golden-1/rehearse-update.sh" "$1" "$its" "$live_program" "$updater" &
    elif [ "$first" = people ]; then
        "$ROOT/evidence/golden-1/rehearse-people.sh" team-app "$its" "$live_program" &
    elif [[ $1 == ten-* ]]; then
        WISH=${1#ten-} "$ROOT/evidence/golden-1/rehearse-people.sh" class-app "$its" "$live_program" &
    elif [ "$first" = shared ]; then
        SHARED=yes "$ROOT/evidence/golden-1/rehearse-people.sh" class-app "$its" "$live_program" &
    elif [ "$first" = class ]; then
        "$ROOT/evidence/golden-1/rehearse-people.sh" class-app "$its" "$live_program" &
    else
        CARGO_MANIFEST_DIR=$ROOT/apps/control timeout -k 5 "$longest" "$test_program" --ignored --nocapture --exact "$2" &
    fi
    program=$!
    wait "$program" || code=$?
    program=''
    return "$code"
}
example() { # NAME: its path
    local path
    path=$(cargo build -q --locked -p control --example "$1" --message-format=json-render-diagnostics |
        jq -r --arg name "$1" 'select(.reason == "compiler-artifact" and .target.name == $name and .executable).executable')
    [ -x "$path" ] && echo "$path"
}
case $first in comes | film | class | shared | people | ten-*) live_program=$(example golden-1-live) ;; esac
if [ "$first" = comes ] || [ "$first" = film ]; then
    updater=$(example golden-2-live)
    for case in $CASES; do wish "$case"; done
    exit
fi
if [[ $first == ten-* ]]; then
    for case in $CASES; do wish "$case"; done
    exit
fi
if [ "$first" = people ] || [ "$first" = class ] || [ "$first" = shared ]; then
    wish "$first"
    exit
fi
if [ "$first" = package ]; then
    wish package the_second_app_runs_from_its_package_through_the_live_wiring
    wish waiting-for a_sentence_becomes_an_app_of_ones_own_in_the_second_app
    wish unlike a_change_of_the_second_app_that_fails_its_own_test_is_never_ready_to_try
    exit
fi
if [ "$first" = next ]; then
    case ${VX_WISH_ONLY:-both} in both | next | kept) ;; *) echo "VX_WISH_ONLY is next or kept" >&2; exit 2 ;; esac
    [ "${VX_WISH_ONLY:-}" = kept ] || wish next an_update_of_the_second_app_carries_a_wish_over_and_builds_another_one_again
    [ "${VX_WISH_ONLY:-}" = next ] || wish kept an_update_of_the_second_app_keeps_an_old_version_that_nobody_could_build_again
    exit
fi
if [ "$first" = many ]; then
    export VX_WISH_RAW=${VX_WISH_RAW:-$work/raw.jsonl}
    wish many sixty_people_in_many_versions_save_at_once
    exit
fi
wish right a_sentence_becomes_an_app_of_ones_own_through_the_live_wiring
wish wrong a_change_that_fails_the_wishs_own_test_is_never_ready_to_try
