#!/usr/bin/env bash
# `apps/control/tests/whole-wish.sh package-people` builds everything and starts this: the people of live.sh with APP=team-app in
# Chromium, and the look behind the pages. In the place of virtax and the AI is the stage of whole_wish/ with stored answers.
# So the scripts of the live run are tried here, and nothing is said about virtax.
# With KEEP, a folder, the pictures and what everybody said are kept there.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
[ $# = 3 ] || { echo "apps/control/tests/whole-wish.sh package-people starts this" >&2; exit 2; }
its=$1 test_program=$2 test=$3
. "$ROOT/infra/lib.sh"
. "$ROOT/apps/control/tests/live-helpers.sh"
. "$HERE/helpers.sh"
. "$HERE/behind.sh"
[ -d "$ROOT/evidence/browser/node_modules" ] || die "run npm ci --ignore-scripts in evidence/browser first"
WORDS='Let me tick on a task that I am waiting for it. And give me a page with everything I wait for, what is due first on top.'
RUN=$VX_WISH_RUN AUTHOR=ravi-menonte REFUSER=greta-sommerfeld NAMES=$ROOT/guests/team-app/package/names.json
work=$its/people
mkdir "$work" "$work/shots"
mkfifo "$work/ask" "$work/answer"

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
    if [ -n "${KEEP:-}" ]; then mkdir -p "$KEEP" && cp -r "$work"/{shots,*.said} "$KEEP/" || true; [ ! -e "$its/ai/config/asked" ] || cp "$its/ai/config/asked" "$KEEP/" || true; fi
    exit "$code"
}
trap clean EXIT
trap 'clean 129' HUP
trap 'clean 130' INT
trap 'clean 143' TERM

part "the stage"
export VX_WISH_ANSWERS=$work/answer CARGO_MANIFEST_DIR=$ROOT/apps/control
timeout -k 5 800 "$test_program" --ignored --nocapture --exact "$test" <"$work/ask" >"$work/test.said" 2>"$work/control.said" &
control=$!
exec {ask}>"$work/ask" {answer}<"$work/answer"
hears 300
address=$heard
database=$(asks databases)

part "three people of the second app, and a wish"
COLLEAGUE=emeka-strand PEOPLE="$AUTHOR linnea-croft $REFUSER" start_people 700 "$address" "$WORDS" "Hello, " "$work/shots"
hear_the_people
part "at the end"
echo "            the AI was asked: $(sort "$its/ai/config/asked" | uniq -c | awk '{ printf "%s%s times %s", (NR > 1 ? ", " : ""), $1, $2 }')"
exec {ask}>&-
ask=''
code=0
wait "$control" || code=$?
control=''
expect "the stage ended well" 0 "$code"
red_then_green "$its/ledger.sqlite" "$AUTHOR" "$REFUSER"
the_owners_checks_ran "$its/ledger.sqlite" "$AUTHOR" "$REFUSER"
ends
