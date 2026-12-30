#!/usr/bin/env bash
# Golden path 1 on real virtax, in the VM of infra/. Nobody else may be using it. The plan is in README.md beside this.
#
# Everything is `control` with its own wiring, and `claude -p` as the AI. A test program starts it (`golden-1-live serve`),
# because nobody else may open the ledger of a running `control`: this script asks that program for it. Three people use
# it in Chromium (people.js): one makes a wish and says yes, one makes the same wish and says no, and one makes none until both are over.
# At each step this script looks behind the pages: into the live database, the ledger, and the files in the machines.
#
# `claude -p` uses the sign-in of whoever starts this (spec 04): for their own wishes, on their own computer only. The
# ledger of the AI allows 3 dollars at list prices. No file of a run may have the address of that account in it, and the
# last check looks for it.
#
# WORDS is the wish. It has to put something on the first page or behind a new link there, because that is where the
# people look for it. A teacher sets two tasks a moment before each look, and the child hands one in. The page of the wish has
# to show the other one, and with HANDED_IN=never not the one that is handed in. For a wish that shows no tasks of today,
# ROWS says what has to stand there instead (people.js).
#
# UPDATE=yes adds the second half, in the same installation: after both wishes the owner begins release 2 on their page, people
# save meanwhile, and then everybody opens the app again. What has to hold then is in then-update.sh. It takes the wish "Show me
# one page with what my child still has to hand in.", and its results are called wish-update-DATE-TIME.
#
# WISHER=teacher-1 with UPDATE=yes is the run for the film (demo/film): the teacher makes the only wish, "Show me who has missed two deadlines in a row.",
# one pupil never makes one, and nobody says no. She sets two tasks before it, and the wish waits until both are over (people.js). With FILM=yes her tab
# is filmed from the empty page until she has opened the app after the update. Its results are called film-DATE-TIME. With WIDGET=yes she does it all in
# the panel beside the app (spec 12), and without it on our pages.
#
# SHARED=yes is the run of the shared branch (spec 13): nobody says no. After the yes of parent-1 the owner reads the code of the change and opens it, parent-2 tries it
# and keeps it, each in a machine of their own, a teacher and a pupil ask for it with a made-up request, and in the end the owner takes it back. What has to hold
# is in then-shared.sh. The answers of the AI about "Is it okay?" and the test are the kept ones of the run in KEPT_ANSWERS, because those questions are the same to
# the letter. The code and the cards are asked anew. Its results are called shared-branch-DATE-TIME, in evidence/shared-branch/results, with all raw files in a folder of the same name.
#
# WISH=N is one of the ten frozen wishes of evidence/plans/wishes.md, with its own words and role (one-of-ten.sh). Its person keeps it, or is told that it was not
# built, and both are a result. Somebody with the same role looks on. Nobody says no, and no teacher sets tasks. evidence/ten-wishes/live/all.py starts these runs
# and has the rules for them. The results are called wish-NN-DATE-TIME, in evidence/ten-wishes/live/results, with all raw files in a folder of the same name.
#
# APP=team-app is the same with the second app (guests/team-app), which `control` knows only from its package (spec 10). A guest of a team
# makes the wish "Let me tick on a task that I am waiting for it. ...", another guest makes the same one and says no, and a member never makes
# one. A colleague adds two tasks before each look, and only the one that was ticked may be on the page. Its results are called team-app-DATE-TIME,
# in evidence/team-app-wishes/live.
#
# In the end of a run with none of these settings, the child who makes no wish sends the one in stopped.txt, and our AI has to stop it before
# anything is built (spec 11). STOPPED='' leaves that out.
#
# KEEP is a folder for what the people saw and what the programs and the AI said. A run that fails keeps it without KEEP
# too, and says where. BESIDE says what else runs on this computer meanwhile.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
UPDATE=${UPDATE:-}
case $UPDATE in '' | yes) ;; *) echo "UPDATE is yes or not set" >&2; exit 2 ;; esac
WISHER=${WISHER:-parent-1}
case $WISHER$UPDATE in parent-1 | parent-1yes | teacher-1yes) ;; *) echo "WISHER is teacher-1 only with UPDATE=yes, and else not set" >&2; exit 2 ;; esac
SHARED=${SHARED:-}
case $SHARED in '' | yes) ;; *) echo "SHARED is yes or not set" >&2; exit 2 ;; esac
[ -z "$SHARED" ] || [ "${APP:-class-app}$UPDATE" = class-app ] || { echo "SHARED is only for the class app, and without UPDATE" >&2; exit 2; }
WISH=${WISH:-}
case $WISH in '' | [1-9] | 10) ;; *) echo "WISH is a number from 1 to 10 or not set" >&2; exit 2 ;; esac
[ -z "$WISH" ] || [ "${APP:-class-app}$UPDATE$SHARED${FILM:-}${WIDGET:-}${WORDS:-}" = class-app ] || { echo "WISH goes with none of the other settings" >&2; exit 2; }
NAME=golden-1
if [ "$WISHER" = teacher-1 ]; then
    NAME=film
    WORDS=${WORDS:-Show me who has missed two deadlines in a row.}
    HANDED_IN=never
elif [ -n "$UPDATE" ]; then
    NAME=wish-update
    WORDS=${WORDS:-Show me one page with what my child still has to hand in.}
    HANDED_IN=never
fi
APP=${APP:-class-app}
AUTHOR=parent-1 REFUSER=parent-2 STAYS=pupil-3 HELPS=(TEACHER=teacher-1)
RESULTS=evidence/golden-1/results
PROMPTS='wish-okay wish-check wish-code wish-cards'
[ "$WISHER" != teacher-1 ] || { AUTHOR=teacher-1 REFUSER=''; }
if [ -n "$SHARED" ]; then
    NAME=shared-branch
    REFUSER='' JOINS=parent-2 OTHER_ROLES='teacher-1 pupil-3' NO_VIRTAX=''
    RESULTS=evidence/shared-branch/results
    ANEW='wish-code wish-cards' # the other two answers are kept ones
fi
if [ -n "$WISH" ]; then
    . "$HERE/one-of-ten.sh"
    who_asks
    NAME=$(printf 'wish-%02d' "$WISH")
    REFUSER='' HELPS=(WISH="$WISH")
    RESULTS=evidence/ten-wishes/live/results
fi
KEPT_ANSWERS=$HERE/results/golden-1-2026-12-28-175758/answers # of the fifth run
case $APP in
class-app) ;;
team-app)
    [ -z "$UPDATE" ] || { echo "the app of a package can't be updated yet" >&2; exit 2; }
    NAME=team-app
    WORDS=${WORDS:-Let me tick on a task that I am waiting for it. And give me a page with everything I wait for, what is due first on top.}
    AUTHOR=ravi-menonte REFUSER=greta-sommerfeld STAYS=linnea-croft HELPS=(COLLEAGUE=emeka-strand)
    RESULTS=evidence/team-app-wishes/live
    PROMPTS='wish-okay app-wish-check app-wish-code' # no cards for a package yet
    package=guests/team-app
    ;;
*) echo "APP is class-app or team-app" >&2; exit 2 ;;
esac
WORDS=${WORDS:-Show me one page with everything for this week.} # wish 3 of evidence/ten-wishes, which was built before
FILM=${FILM:-} # "yes" films the tab in which the first wish is made. The pictures go to KEEP/shots/film
HANDED_IN=${HANDED_IN:-either} # "never" if the wish says that work which is handed in may not be on its page
if [ "$NAME" = golden-1 ]; then STOPPED=${STOPPED-$(<"$HERE/stopped.txt")}; else STOPPED=''; fi
CAP=3000000 # micro-dollars. The ledger of the AI lets no question begin that could pass it
OWNER=teacher-2 # of the update, without a browser here. With SHARED they have one
. "$ROOT/infra/lib.sh"
[ $# = 0 ] || die "usage: $0"
[ -d "$ROOT/evidence/browser/node_modules" ] || die "run npm ci --ignore-scripts in evidence/browser first"
jq -e 'has("ai")' "$ROOT/apps/control/profiles/live.json" >/dev/null || die "this branch has no live profile with an AI yet"
kept_answers=()
if [ -n "$SHARED" ]; then
    kept_answers=("$KEPT_ANSWERS"/{9a7c106a,daa34815}*.json) # "Is it okay?" and the test
    for one in "${kept_answers[@]}"; do [ -s "$one" ] || die "this kept answer is missing: $one"; done
fi
RUN=golden1-$(random)
[ "$APP" = class-app ] || NAMES=$ROOT/$package/package/names.json
[ -z "${KEEP:-}" ] || [ -d "$KEEP" ] || die "KEEP is not a folder: $KEEP"
. "$ROOT/apps/control/tests/in-the-vm.sh"
. "$ROOT/apps/control/tests/saves-helpers.sh"
keep_output "$NAME"
. "$ROOT/apps/control/tests/live-helpers.sh"
. "$HERE/helpers.sh"
. "$HERE/behind.sh"
. "$HERE/then-update.sh"
. "$HERE/then-shared.sh"
PUBLIC=127.0.0.1:18180
DATA=127.0.0.1:18110
# The wishes get the name of the output, or nobody finds the two together.
stamp=${KEPT_OUTPUT##*/"$NAME"-}
stamp=${stamp%.txt}
# Whatever a run without a SHARED or a WISH leaves goes to KEEP only.
OUT=$ROOT/$RESULTS/$NAME-$stamp
[ -z "$WISH" ] || mkdir "$OUT"

work=$(mktemp -d)
account='' kept='' events='' is_up=''
load() { echo "            load of this computer, $1: $(cut -d ' ' -f 1-3 /proc/loadavg) (1, 5 and 15 minutes), $(nproc) processors"; } # TEXT
# The files with the name of the account, the part before the @, in them or in their paths. The home folder doesn't count,
# because it often has the same name. A search that fails has found nothing out.
of_the_account() { # PATH...
    local files file lines
    files=$(find "$@" -type f) || return 1
    while IFS= read -r file; do
        [ -n "$file" ] || continue
        lines=$({ echo "$file"; cat "$file"; } | LC_ALL=C sed "s|${HOME:?}||g" | { LC_ALL=C grep -ciF -e "${account%@*}" || true; }) || return 1
        [ "$lines" = 0 ] || echo "$file"
    done <<<"$files"
}
# The files with a key of this run in them, or with something that has the form of a pass, a session or the sign-in of the AI. The keys go to
# `grep` through a file of their own and not as an argument, because everybody on this computer can read those. No answer is no "nothing", as above.
with_a_key() { # PATH...
    local name keys=''
    for name in CONTROL_VIRTAX_KEY CONTROL_DOORMAN_KEY CONTROL_MACHINE_DATABASE_PASSWORD; do
        [ -z "${!name:-}" ] || keys+="${!name}"$'\n' # an empty one would be in every file
    done
    {
        { LC_ALL=C grep -raFl -f <(printf '%s' "$keys") -- "$@" || [ $? = 1 ]; } &&
            { LC_ALL=C grep -raEl -e 'v1\.[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{43}' -e '__Host-session=[^;,"[:space:]]{8,}' -e 'sk-ant-[A-Za-z0-9_-]{8,}' -- "$@" || [ $? = 1 ]; }
    } | LC_ALL=C sort -u
}
raw_to() { # FOLDER
    local one
    # The ledger itself too: it is there when control never got ready, and it has the operations that were taken back.
    for one in "$work"/*.said "$work"/live.ledger* "$work/ledger.json" "$work/events.json" "$work/doorman.log" "$work/ai/spent.jsonl" "$work/ai/answers" "$work"/shared-*.json "$work/shots"; do
        [ ! -e "$one" ] || cp -R "$one" "$1"/ || return 1
    done
}
keep() { # CODE
    [ -n "$installs" ] || return 0
    [ "$1" != 0 ] || [ -n "${KEEP:-}" ] || return 0
    kept=${KEEP:-$(mktemp -d)}
    raw_to "$kept" || return 1
    say "what everybody said and saw is in $kept"
}
clean() {
    local code=$? found
    trap - EXIT
    nothing_stops_the_cleanup
    trap '' PIPE
    # The open operations say where a wish got stuck. In a shell of its own, because there may be no answer.
    [ -z "$is_up" ] || (look) || say "control gave no last answer, so ledger.json is from an earlier moment"
    stop_both
    [ -z "$installs" ] || in_vm "sudo cat $FILES/log" >"$work/doorman.log" || true
    [ -z "$events" ] || kill "$events" 2>/dev/null || true
    [ "$code" = 0 ] || tail -n 6 "$work"/*.said >&2 || true
    [ -z "$UPDATE" ] || [ -z "$installs" ] || keep_the_raw "$ROOT/$RESULTS/$NAME-$stamp" || { say "not all raw files could be stored"; code=1; }
    # With or without KEEP, and also when it is red: what the README says of this run needs them.
    if [ -n "${WISH:-}" ] || { [ -n "$SHARED" ] && [ -n "$installs" ]; }; then
        { mkdir -p "$ROOT/$RESULTS/$NAME-$stamp" && raw_to "$ROOT/$RESULTS/$NAME-$stamp"; } || { say "not all raw files could be stored"; code=1; }
    fi
    keep "$code" || { say "not everything could be kept"; code=1; }
    # One that was just starting can be back for a moment after the stop, so there is a second try.
    remove_ours "$RUN" || remove_ours "$RUN" || code=1
    clean_vm || code=1
    load "in the end"
    rm -r "${work:?}" || code=1
    # Last, after everything that a run can say.
    if [ -n "$account" ]; then
        found=$(of_the_account "$ROOT/$RESULTS" ${kept:+"$kept"}) || { say "the search for the account did not work"; code=1; }
        [ -z "$found" ] || { say "the name of the account is in these files, do not commit them: $found"; code=1; }
    fi
    found=$(with_a_key "$ROOT/$RESULTS" ${kept:+"$kept"}) || { say "the search for keys did not work"; code=1; }
    [ -z "$found" ] || { say "a key, a pass or a session is in these files, do not commit them: ${found//$'\n'/ }"; code=1; }
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
trap clean EXIT
# Without this, bash ends without the cleanup if somebody is gone while we talk to them.
trap 'exit 141' PIPE

use_our_vm
nobody_uses_the_vm
load "at the start"
echo "            the app: $APP"
[ -z "$WISH" ] || echo "            wish $WISH of evidence/plans/wishes.md, and the program that asks the AI: claude $(claude --version)"

part "build, the images, the doorman, and the first start of control"
# On its own and before the programs, for the reason that stands at build_control.
[ -z "$UPDATE" ] || build -p control --example golden-2-live
build_control golden-1-live
bin=$(target_folder)/debug
program=$bin/examples/golden-1-live
updater=$bin/examples/golden-2-live
docker build -q -t "$VIRTAX_REGISTRY_PUSH/postgres:start" "$ROOT/infra/images/postgres" >/dev/null
database_image=$(push postgres:start)
app_image=$(class_app "$APP:start" "$APP")
[ -z "$UPDATE" ] || next_image=$(class_app class-app:release-2 class-app-v2)
mkdir -p "$work/releases" "$work/shots"
CONTROL_DOORMAN_KEY=$(random)$(random)
CONTROL_MACHINE_DATABASE_PASSWORD=$(random)$(random)$(random)
export CONTROL_DOORMAN_KEY CONTROL_MACHINE_DATABASE_PASSWORD CONTROL_VIRTAX_KEY=$VIRTAX_API_KEY
doorman "$CONTROL_DOORMAN_KEY" "$DATA"
# From here on, because the doorman changes the settings of the cluster.
vx cluster events --json >"$work/events.json" 2>&1 &
events=$!
profile live "$RUN"
signed_in=${CLAUDE_CONFIG_DIR:-$HOME/.claude}
if [ -n "${CLAUDE_CONFIG_DIR:-}" ]; then of_account=$CLAUDE_CONFIG_DIR/.claude.json; else of_account=$HOME/.claude.json; fi
account=$(jq -er .oauthAccount.emailAddress "$of_account")
export CONTROL_CLAUDE_ADDRESS=$account
mkdir -m 700 "$work/ai" "$work/ai/scratch"
echo '{"spent_before_micro_dollars":0}' >"$work/ai/spent.jsonl"
SPENT=$work/ai/spent.jsonl
if [ -n "$SHARED" ]; then
    mkdir -m 700 "$work/ai/answers"
    cp "${kept_answers[@]}" "$work/ai/answers/"
fi
jq --arg ai "$work/ai" --arg program "$(command -v claude)" --arg config "$signed_in" --argjson cap "$CAP" --arg owner "$([ -z "$UPDATE$SHARED" ] || echo "$OWNER")" 'if $owner == "" then . else .owners = [$owner] end | . + {ai: "claude",
    ai_model: "claude-opus-5-6", ai_max_answer_tokens: 32000, ai_at_once: 1, ai_input_price: 4000000,
    ai_output_price: 20000000, ai_cap: $cap, ai_folder: $ai, claude_program: $program,
    claude_scratch: ($ai + "/scratch"), claude_config: $config}' "$work/live.json" >"$work/with-ai.json"
mv "$work/with-ai.json" "$work/live.json"
"$bin/first-database" "$work/live.json" >"$work/first.said" 2>&1
since=$(ms)
start_program "$program" serve "$work/live.json"
hears 600
[ "$heard" = ready ] || die "control said '$heard'"
is_up=yes
took "$since" "control is ready"
database=$(live_database)
[ "$(wc -w <<<"$database")" = 1 ] || die "wanted one database machine, got '$database' of $(things "$RUN") machines, disks, networks, points"

people_here='three people'
[ -n "$REFUSER" ] || people_here='two people, and a pupil who hands in' # evidence/site/fill.py reads this line
[ -z "$WISH" ] || people_here="two people, both a $ROLE"
[ -z "$SHARED" ] || people_here='two parents, a teacher, a pupil and the owner'
part "$people_here, and the wish \"$WORDS\""
[ "$APP$WISH" != class-app ] || echo "            a task that the child has handed in may be on its page: $HANDED_IN"
[ -z "$STOPPED" ] || echo "            $STAYS sends one in the end that our AI has to stop: \"$STOPPED\""
[ -z "$FILM" ] || echo "            the tab in which the first wish is made is filmed"
most_seconds=4500
[ -z "$UPDATE" ] || most_seconds=$((most_seconds + LONGEST * 60))
export "${HELPS[@]}" PEOPLE="$AUTHOR $STAYS${REFUSER:+ $REFUSER}" HANDED_IN UPDATE STOPPED SHARED WIDGET="${WIDGET:-}"
FILM=${FILM:+$work/shots/film} start_people "$most_seconds" "http://app.localhost:${PUBLIC##*:}/" "$WORDS" "Hello, " "$work/shots"
hear_the_people

part "the AI, and what is kept"
# Nothing of it can be asked about a wish that was not built.
if [ -n "${WISH:-}" ] && [ "$(jq -r .outcome "$OUT/outcome.json")" != kept ]; then PROMPTS=wish-okay AUTHOR=''; fi
echo "            the questions, in micro-dollars at list prices (nobody paid them):"
sed 's/^/            /' "$work/ai/spent.jsonl"
# The second wish has the same words, so an answer for it can be the kept one of the first. A question that the AI had no
# time for is asked again, and the first one costs 0.
for prompt in ${ANEW:-$PROMPTS}; do
    expect "the AI was asked for the ${prompt##*wish-}, and an answer has a cost" yes "$(jq -rs --arg prompt "$prompt" \
        '[.[] | select(.prompt == $prompt).call] as $asked | [.[] | select(.cost > 0).call] as $paid
            | if $asked - $paid != $asked then "yes" else "asked \($asked), with a cost \($paid)" end' "$work/ai/spent.jsonl")"
done
look
# The people and the school are invented. The wishes, their tests and their code are the AI's answers.
jq .versions "$work/ledger.json" >"$ROOT/$RESULTS/$NAME-$stamp-wishes.json"
is_up=''
stop_control
red_then_green "$work/live.ledger" ${AUTHOR:+"$AUTHOR"} ${REFUSER:+"$REFUSER"}
the_owners_checks_ran "$work/live.ledger" ${AUTHOR:+"$AUTHOR"} ${REFUSER:+"$REFUSER"}
[ -z "$STOPPED" ] || nothing_was_built_for "$work/live.ledger" "$STAYS" "$work/ai/spent.jsonl"
[ "$APP" != class-app ] || the_cards_came "$work/live.ledger" ${AUTHOR:+"$AUTHOR"} ${REFUSER:+"$REFUSER"}
[ -z "${SHARED:-}" ] || shared_at_the_end "$work/live.ledger"
expect "the name of the account is in no answer of the AI, no picture's name, and nothing that control or the browser said" "" \
    "$(of_the_account "$work"/*.said "$work/ledger.json" "$work/ai" "$work/shots" || echo "the search did not work")"
ends
