#!/usr/bin/env bash
# `apps/control/tests/whole-wish.sh people` or `package-people` builds everything and starts this: the people of live.sh, or of live.sh with APP=team-app, in
# Chromium, and the look behind the pages. The program is the one of the live run, golden-1-live. With `stands` in place of `serve`
# it has containers and a fake for virtax (golden_1/live/stands.rs), and the AI's answers are stored ones. So the scripts and the
# program of the live run are tried here, and nothing is said about virtax and the doorman.
# With SHARED=yes (`whole-wish.sh shared`) they are the people of live.sh with SHARED=yes, and the checks of then-shared.sh that ask virtax itself are left out.
# With WISH=N (`whole-wish.sh ten N`) they are the two people of live.sh with WISH=N, and what that run stores goes to KEEP/ten-N.
# With KEEP, a folder, the pictures and what everybody said are kept there.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
[ $# = 3 ] || { echo "apps/control/tests/whole-wish.sh people or package-people starts this" >&2; exit 2; }
APP=$1 its=$2 program=$3
. "$ROOT/infra/lib.sh"
. "$ROOT/apps/control/tests/live-helpers.sh"
. "$HERE/helpers.sh"
. "$HERE/behind.sh"
. "$HERE/then-shared.sh"
[ -d "$ROOT/evidence/browser/node_modules" ] || die "run npm ci --ignore-scripts in evidence/browser first"
RUN=$VX_WISH_RUN
case $APP in
class-app)
    WORDS='Show me one page with everything for this week.'
    AUTHOR=parent-1 REFUSER=parent-2 STAYS=pupil-3 HELPS=(TEACHER=teacher-1)
    STOPPED=$(<"$HERE/stopped.txt")
    ;;
team-app)
    WORDS='Let me tick on a task that I am waiting for it. And give me a page with everything I wait for, what is due first on top.'
    AUTHOR=ravi-menonte REFUSER=greta-sommerfeld STAYS=linnea-croft HELPS=(COLLEAGUE=emeka-strand)
    STOPPED='' NAMES=$ROOT/guests/team-app/package/names.json
    ;;
*) echo "class-app or team-app" >&2; exit 2 ;;
esac
SHARED=${SHARED:-}
if [ -n "$SHARED" ]; then
    [ "$APP" = class-app ] || die "SHARED is only for the class app"
    REFUSER='' STOPPED='' JOINS=parent-2 OWNER=teacher-2 OTHER_ROLES='teacher-1 pupil-3' NO_VIRTAX=yes
    SPENT=$its/ai/spent.jsonl PROMPTS='wish-okay wish-check wish-code wish-cards'
fi
work=$its/people
WISH=${WISH:-}
if [ -n "$WISH" ]; then
    . "$HERE/one-of-ten.sh"
    who_asks
    REFUSER='' STOPPED='' HELPS=(WISH="$WISH")
    OUT=$its/result SPENT=$its/ai/spent.jsonl
    mkdir "$OUT"
    file_in() { asks file "$1" "$2" | jq -j .; } # MACHINE PATH
fi
mkdir "$work" "$work/shots"

# In the place of `vx`.
asks() { echo "$*" >&"$ask"; hears 60; echo "$heard"; } # WORD...
things() { asks things; }
files_in() { asks files "$1" | jq -r '.[]'; } # MACHINE
sql() { docker exec "$1" psql -U postgres -qAtc "${2//\\\"/\"}" 2>>"$work/sql.said"; } # CONTAINER SQL

clean() { # [CODE]
    local code=${1:-$?}
    trap '' HUP INT TERM
    trap - EXIT
    [ -z "${ask:-}" ] || exec {ask}>&-
    stop_both
    [ "$code" = 0 ] || tail -n 12 "$work"/*.said >&2 || true
    if [ -n "${KEEP:-}" ] && [ -n "$WISH" ]; then cp -r "$work"/{shots,*.said} "$its/ai/spent.jsonl" "$its/ai/config/asked" "$OUT/" && cp -r "$OUT" "$KEEP/ten-$WISH" || true
    elif [ -n "${KEEP:-}" ]; then mkdir -p "$KEEP" && cp -r "$work"/{shots,*.said} "$KEEP/" || true; [ -z "$SHARED" ] || cp "$work"/shared-*.json "$work/ledger.json" "$its/ledger.sqlite" "$KEEP/" || true; [ ! -e "$its/ai/config/asked" ] || cp "$its/ai/config/asked" "$KEEP/" || true; fi
    exit "$code"
}
trap clean EXIT
trap 'clean 129' HUP
trap 'clean 130' INT
trap 'clean 143' TERM

part "the first start of control"
start_program "$program" stands
hears 300
[ "$heard" = ready ] || die "control said '$heard'"
address=$(asks public)
database=$(asks databases)

part "the people of $APP, and a wish"
[ -z "$STOPPED" ] || echo "            $STAYS sends one in the end that has to be stopped. The \"no\" is an answer that we wrote ourselves: \"$STOPPED\""
export "${HELPS[@]}" PEOPLE="$AUTHOR $STAYS${REFUSER:+ $REFUSER}" STOPPED SHARED
start_people 700 "$address" "$WORDS" "Hello, " "$work/shots"
hear_the_people
part "at the end"
echo "            the AI was asked: $(sort "$its/ai/config/asked" | uniq -c | awk '{ printf "%s%s times %s", (NR > 1 ? ", " : ""), $1, $2 }')"
if [ -n "$WISH" ]; then
    if [ "$(jq -r .outcome "$OUT/outcome.json")" = kept ]; then the_ai_was_asked wish-okay wish-check wish-code wish-cards; else the_ai_was_asked wish-okay; AUTHOR=''; fi
fi
stop_control
red_then_green "$its/ledger.sqlite" ${AUTHOR:+"$AUTHOR"} ${REFUSER:+"$REFUSER"}
the_owners_checks_ran "$its/ledger.sqlite" ${AUTHOR:+"$AUTHOR"} ${REFUSER:+"$REFUSER"}
[ -z "$STOPPED" ] || nothing_was_built_for "$its/ledger.sqlite" "$STAYS" "$its/ai/spent.jsonl"
[ "$APP" != class-app ] || the_cards_came "$its/ledger.sqlite" ${AUTHOR:+"$AUTHOR"} ${REFUSER:+"$REFUSER"}
[ -z "$SHARED" ] || shared_at_the_end "$its/ledger.sqlite"
ends
