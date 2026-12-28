#!/usr/bin/env bash
# Planted faults and harmless changes in front of the real detectors, in containers. README.md says what it means.
#
#     evidence/faults/run.sh              all lines of lines.json
#     evidence/faults/run.sh F01 H03      only these, and their wishes without a fault
#     OLD_LABEL=1 evidence/faults/run.sh  the same with a release 2 that has not renamed the label "Deadline"
#     ASK_ABOUT_NAMES=1 evidence/faults/run.sh  the same without the rule about names, so F13 and F14 ask a person and are not stopped
#     KEEP=FILE evidence/faults/run.sh H10  also writes FILE, the recording of the page "Try to get a mistake past us" (spec 09)
#
# It needs Linux, Docker, git, uv, jq, Rust and a C compiler, and no virtax, no key and no AI. Each wish has a network of its own without a way out, so
# AT_ONCE of them (3) run side by side. It opens no port. However it ends, it removes its containers, networks and images.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
RUN=faults-$$-$RANDOM
export HERE ROOT RUN LABEL=faults=$RUN
cd "$ROOT"

# These come before minutes of building.
stop() { printf '%s\n' "$@" >&2; exit 2; }
[ "$(uname -s)" = Linux ] || stop "This runs on Linux only, and this is $(uname -s): it builds a program here and starts it in a container."
missing=$(for one in docker git uv jq cargo cc; do command -v "$one" >/dev/null || printf ' %s' "$one"; done)
[ -z "$missing" ] || stop "Missing here:$missing" \
    "docker: https://docs.docker.com/engine/install, uv: https://docs.astral.sh/uv, cargo (Rust): https://rustup.rs, cc: a C compiler"
why=$(timeout 20 docker version 2>&1 >/dev/null) ||
    stop "Docker does not answer. ${why##*$'\n'}" "Start it, and check that \`docker version\` works without sudo."
git rev-parse --verify HEAD >/dev/null || stop "This needs a clone made with git, because the result names its commit."

not_committed() { git status --porcelain -- apps crates contracts guests releases evidence/faults ':!evidence/faults/results' | head -1; }
KEEP=${KEEP:-}
if [ -n "$KEEP" ]; then
    [ $# = 0 ] || [[ " $* " == *" H10 "* ]] || { echo "KEEP needs the line H10" >&2; exit 2; }
    [ -z "$(not_committed)" ] || { echo "KEEP: a recording names its commit, so commit the changes first" >&2; exit 2; }
fi
export KEEP

work=$(mktemp -d)
export work
# The containers and networks with this label. By name, because Docker refuses a "prune" while another one
# runs, and the wishes run side by side.
remove() { # LABEL
    docker ps -aq --filter "label=$1" | xargs -r docker rm -f >/dev/null
    docker network ls -q --filter "label=$1" | xargs -r docker network rm >/dev/null
}
remove_images() { # LABEL
    docker images -q --filter "label=$1" | sort -u | xargs -r docker rmi -f >/dev/null
}
export -f remove
clean() { # [CODE]: the exit code after a signal
    local code=${1:-$?} containers
    trap '' INT TERM HUP
    trap - EXIT
    set +e
    remove "$LABEL"
    remove_images "$LABEL"
    if ! containers=$(docker ps -aq --filter "label=$LABEL"); then
        echo "NOBODY KNOWS if there are still containers with the label $LABEL: docker gave no answer" >&2
        code=1
    elif [ -n "$containers" ]; then
        echo "STILL THERE: containers with the label $LABEL" >&2
        code=1
    fi
    exit "$code"
}
trap clean EXIT
trap 'clean 130' INT # not `exit 130`: a second ctrl+c just after the first would end it without a cleanup
trap 'clean 143' TERM
trap 'clean 129' HUP

echo "== build. The first time, this compiles our server and downloads PHP: some minutes. Raw output: $work"
# Whose entry the checks get their new label from: the one of release 2 if its owner has signed it, else one that versions.py makes up.
labels=$(uv run -q "$HERE/versions.py" "$work" "$@")
echo "== new labels: $labels"
program=$(cargo test --locked -p control --test faults --no-run --message-format json-render-diagnostics |
    jq -r 'select(.reason == "compiler-artifact" and .target.name == "faults") | .executable // empty')
[ -x "$program" ] || { echo "no test program" >&2; exit 1; }
export program
for one in "1 class-app" "2 class-app-v2"; do
    read -r number guest <<<"$one"
    docker build -q --label "$LABEL" -t "$RUN:$number" "guests/$guest" >/dev/null &
    builds+=($!)
done
for build in "${builds[@]}"; do wait "$build"; done

# One wish: its apps, and the detectors beside them, where they are "data".
one_wish() { # WISH
    set -euo pipefail
    local name=$RUN-$1 plan=$work/plan-$1.json app number
    jq --argjson wish "$1" 'map(select(.wish == $wish))' "$work/plan.json" >"$plan"
    docker network create --internal --label "$LABEL" --label "wish=$name" "$name" >/dev/null
    local apps
    mapfile -t apps < <(jq -r '["old", "new"] + [.[] | .old_with_wish, .new, .new_with_wish] | unique[]' "$plan")
    for app in "${apps[@]}"; do
        case $app in old*) number=1 ;; *) number=2 ;; esac
        docker create --name "$name-$app" --label "$LABEL" --label "wish=$name" --network "$name" --network-alias "$app" --memory 256m \
            -e APP_DATA_URL=http://data:9000 "$RUN:$number" >/dev/null
        docker cp -q "$work/apps/$app/." "$name-$app:/var/www/html/"
        docker start "$name-$app" >/dev/null
    done
    for app in "${apps[@]}"; do
        for _ in $(seq 150); do
            if docker exec "$name-$app" php -r 'exit(@file_get_contents("http://127.0.0.1/health") ? 0 : 1);'; then continue 2; fi
            sleep 0.2
        done
        echo "$app does not start: $(docker exec "$name-$app" php -r 'echo file_get_contents("http://127.0.0.1/health", false, stream_context_create(["http" => ["ignore_errors" => true]]));')" >&2
        return 1
    done
    mkdir "$work/said-$1"
    docker run --rm --name "$name-tests" --label "$LABEL" --network "$name" --network-alias data --memory 1g \
        --user "$(id -u):$(id -g)" -v "$ROOT:$ROOT:ro" -v "$program:$program:ro" -v "$plan:/plan.json:ro" -v "$work/said-$1:/said" \
        -e OLD_LABEL="${OLD_LABEL:-}" -e ASK_ABOUT_NAMES="${ASK_ABOUT_NAMES:-}" -e FAULTS_PLAN=/plan.json -e FAULTS_SAID=/said/lines -e FAULTS_KEPT="${KEEP:+/said}" -w "$ROOT/apps/control" \
        --entrypoint "$program" "$RUN:1" --ignored --nocapture >"$work/tests-$1" 2>&1 ||
        { echo "wish $1 failed:" >&2; tail -20 "$work/tests-$1" >&2; return 1; }
    echo "wish $1: $(wc -l <"$work/said-$1/lines") lines"
    # Nobody needs its apps any more, and all wishes together have about seventy.
    remove "wish=$name"
}
export -f one_wish

echo "== the detectors, after $SECONDS s"
jq -r 'map(.wish) | unique[]' "$work/plan.json" | xargs -P "${AT_ONCE:-3}" -I{} bash -c 'one_wish {}'

mkdir -p "$HERE/results"
file=$HERE/results/$(date -u +%F-%H%M%S).json
changed=$(not_committed)
command="${OLD_LABEL:+OLD_LABEL=$OLD_LABEL }${ASK_ABOUT_NAMES:+ASK_ABOUT_NAMES=$ASK_ABOUT_NAMES }evidence/faults/run.sh${*:+ $*}" date=$(date -u +%FT%TZ)
commit="$(git rev-parse HEAD)${changed:+ with changes that are not committed}"
cat "$work"/said-*/lines | jq -s --arg command "$command" --arg date "$date" --arg commit "$commit" --arg labels "$labels" \
    '{command: $command, commit: $commit, date: $date, virtax: "none, a fake", new_labels: $labels, lines: sort_by(.id)}' >"$file"
echo "${file#"$ROOT"/}, after $SECONDS s"
if [ -n "$KEEP" ]; then
    [ -z "$changed" ] || { echo "KEEP: something was changed during the run, so there is no recording" >&2; exit 1; }
    # Of H10 only its last world is another one.
    jq -n --arg command "KEEP=${KEEP#"$ROOT"/} $command" --arg date "$date" --arg commit "$commit" \
        --slurpfile right "$work/said-1/kept-W01.json" --slurpfile harmless "$work/said-1/kept-H10.json" \
        '{command: $command, date: $date, commit: $commit, said: {W01: $right[0].said, H10: $harmless[0].said}}
            + $right[0].kept + {harmless: $harmless[0].kept.b_plus}' >"$work/recorded.json"
    mkdir -p "$(dirname "$KEEP")"
    cp "$work/recorded.json" "$KEEP"
    echo "$KEEP"
fi
