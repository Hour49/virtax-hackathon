#!/usr/bin/env bash
# One case of `apps/control/tests/whole-wish.sh update`, which builds everything and starts this: the people of golden path 1 in
# Chromium, the owner and those who save, as in live.sh with UPDATE=yes. The program is the one of the live run, golden-1-live. With
# `stands` in place of `serve` it has containers and a fake for virtax (golden_1/live/stands.rs), and the AI's answers are stored
# ones. So the scripts and the program of the live run are tried here, and nothing is said about virtax and the doorman.
#
# In the case `comes` git moves the wish, its page is an error because release 2 has renamed a field, and then it is built again, with an
# answer that we wrote ourselves (stored_answers.py). In `stays` git can't move it, and nobody builds it again: its person keeps the old version.
# With KEEP, a folder, the pictures and what everybody said are kept there.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
[ $# = 4 ] || { echo "apps/control/tests/whole-wish.sh update starts this" >&2; exit 2; }
case=$1 its=$2 program=$3 updater=$4
. "$ROOT/infra/lib.sh"
. "$ROOT/apps/control/tests/live-helpers.sh"
. "$ROOT/apps/control/tests/saves-helpers.sh"
. "$HERE/helpers.sh"
. "$HERE/behind.sh"
. "$HERE/then-update.sh"
[ -d "$ROOT/evidence/browser/node_modules" ] || die "run npm ci --ignore-scripts in evidence/browser first"
WORDS='Show me one page with what my child still has to hand in.'
OWNER=teacher-2 RUN=$VX_WISH_RUN LONGEST=15 STORED=yes UPDATE=yes
work=$its/people
mkdir "$work" "$work/shots"

# In the place of `vx`.
asks() { echo "$*" >&"$ask"; hears 60; echo "$heard"; } # WORD...
things() { asks things; }
live_database() { asks databases | tr ' ' '\n'; }
files_in() { asks files "$1" | jq -r '.[]'; } # MACHINE
sql() { docker exec "$1" psql -U postgres -qAtc "${2//\\\"/\"}" 2>>"$work/sql.said"; } # CONTAINER SQL

clean() { # [CODE]
    local code=${1:-$?}
    trap '' HUP INT TERM
    trap - EXIT
    [ -z "${ask:-}" ] || exec {ask}>&-
    stop_both
    [ "$code" = 0 ] || tail -n 12 "$work"/*.said >&2 || true
    if [ -n "${KEEP:-}" ]; then mkdir -p "$KEEP/$case" && { keep_the_raw "$KEEP/$case/the"; cp -r "$work"/{shots,*.said} "$its/ai/config/asked" "$KEEP/$case/"; } || true; fi
    exit "$code"
}
trap clean EXIT
trap 'clean 129' HUP
trap 'clean 130' INT
trap 'clean 143' TERM

part "$case: the first start of control"
start_program "$program" stands
hears 300
[ "$heard" = ready ] || die "control said '$heard'"
address=$(asks public)
PUBLIC=127.0.0.1:$(sed 's/.*:\([0-9]*\).*/\1/' <<<"$address")
database=$(live_database)

part "$case: three people, a wish, and release 2"
TEACHER=teacher-1 HANDED_IN=never UPDATE=$UPDATE start_people 2000 "$address" "$WORDS" "Hello, " "$work/shots"
hear_the_people
part "$case: at the end"
echo "            the AI was asked: $(sort "$its/ai/config/asked" | uniq -c | awk '{ printf "%s%s times %s", (NR > 1 ? ", " : ""), $1, $2 }')"
# Not the same as a card that failed: nobody had an answer to give. Each of the two wishes asks once.
expect "neither of the two wishes has cards, because their stored run was before them" 2 \
    "$(grep -c '^REFUSED wish-cards-1: the stored run of this sentence was before the cards' "$its/ai/config/asked")"
case $case in comes) wanted='rebuilt by the AI' ;; *) wanted='the old version is kept' ;; esac
expect "the wish ended as it has to with these answers" "$wanted" "$became"
stop_control
red_then_green "$its/ledger.sqlite" parent-1 parent-2
ends
