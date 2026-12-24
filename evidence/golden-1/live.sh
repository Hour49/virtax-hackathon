#!/usr/bin/env bash
# Golden path 1 on real virtax, in the VM of infra/. Nobody else may be using it. The plan is in README.md beside this.
#
# Everything is `control` with its own wiring, and `claude -p` as the AI. A test program starts it (`golden-1-live serve`),
# because nobody else may open the ledger of a running `control`: this script asks that program for it. Three people use
# it in Chromium (people.js): one makes a wish and says yes, one makes the same wish and says no, and one never makes any.
# At each step this script looks behind the pages: into the live database, the ledger, and the files in the machines.
#
# `claude -p` uses the sign-in of whoever starts this (spec 04): for their own wishes, on their own computer only. The
# ledger of the AI allows 5 dollars at list prices. No file of a run may have the address of that account in it, and the
# last check looks for it.
#
# WORDS is the wish. It has to put something on the first page or behind a new link there, because that is where the
# people look for it.
#
# KEEP is a folder for what the people saw and what the programs and the AI said. A run that fails keeps it without KEEP
# too, and says where. BESIDE says what else runs on this computer meanwhile.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
WORDS=${WORDS:-Show me one page with everything for this week.} # wish 3 of evidence/ten-wishes, which was built before
CAP=5000000 # micro-dollars
FOLDER=/var/www/html # of the app in its machine, as in apps/control/src/wiring/live.rs
. "$ROOT/infra/lib.sh"
[ $# = 0 ] || die "usage: $0"
[ -d "$ROOT/evidence/browser/node_modules" ] || die "run npm ci --ignore-scripts in evidence/browser first"
jq -e 'has("ai")' "$ROOT/apps/control/profiles/live.json" >/dev/null || die "this branch has no live profile with an AI yet"
RUN=golden1-$(random)
RESULTS=evidence/golden-1/results
[ -z "${KEEP:-}" ] || [ -d "$KEEP" ] || die "KEEP is not a folder: $KEEP"
. "$ROOT/apps/control/tests/in-the-vm.sh"
. "$ROOT/apps/control/tests/saves-helpers.sh"
keep_output golden-1
. "$ROOT/apps/control/tests/live-helpers.sh"
. "$HERE/helpers.sh"
PUBLIC=127.0.0.1:18180
DATA=127.0.0.1:18110
stamp=$(date -u +%F-%H%M%S)

work=$(mktemp -d)
account='' kept=''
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
keep() { # CODE
    local one
    [ -e "$work/first.said" ] || return 0
    [ "$1" != 0 ] || [ -n "${KEEP:-}" ] || return 0
    kept=${KEEP:-$(mktemp -d)}
    for one in "$work"/*.said "$work/ledger.json" "$work/ai/spent.jsonl" "$work/ai/answers" "$work/shots"; do
        [ ! -e "$one" ] || cp -R "$one" "$kept"/ || return 1
    done
    say "what everybody said and saw is in $kept"
}
clean() {
    local code=$? found
    trap - EXIT
    nothing_stops_the_cleanup
    trap '' PIPE
    stop_both
    [ "$code" = 0 ] || tail -n 6 "$work"/*.said >&2 || true
    keep "$code" || { say "not everything could be kept"; code=1; }
    # One that was just starting can be back for a moment after the stop, so there is a second try.
    remove_ours "$RUN" || remove_ours "$RUN" || code=1
    clean_vm || code=1
    load "in the end"
    rm -r "${work:?}"
    # Last, after everything that a run can say.
    if [ -n "$account" ]; then
        found=$(of_the_account "$ROOT/$RESULTS" ${kept:+"$kept"}) || { say "the search for the account did not work"; code=1; }
        [ -z "$found" ] || { say "the name of the account is in these files, do not commit them: $found"; code=1; }
    fi
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
trap clean EXIT
# Without this, bash ends without the cleanup if somebody is gone while we talk to them.
trap 'exit 141' PIPE

# --- behind the pages
rows() { sql "$database" "SELECT concat_ws(' ', person, version, coalesce(trial_version, '-')) FROM access ORDER BY person"; }
others() { rows | grep -v "^$1 "; }                                                   # PERSON
row() { sql "$database" "SELECT concat_ws(' ', version, epoch, coalesce(trial_version, '-'), coalesce(trial_epoch, 0)) FROM access WHERE person = '$1'"; } # PERSON
machine_of() { # PERSON VERSION EPOCH
    local found
    found=$(jq -r --arg who "$1" --arg version "$2" --argjson epoch "$3" '[.machines[] | select(.world == "live")
        | select(.purpose | objects | .app | objects | .kind == "private" and .person == $who and .version == $version and .epoch == $epoch)
        | .id] | join(" ")' "$work/ledger.json")
    [ "$(wc -w <<<"$found")" = 1 ] || die "wanted one machine of $1 with version $2 and epoch $3, got '$found'. The ledger has:
$(jq -c '.machines[] | [.id, .state, .world, .purpose]' "$work/ledger.json")"
    echo "$found"
}
# Every file of the app in this machine, with its hash. One that sleeps wakes up for it.
files_in() { vx machine exec "$1" --no-terminal --timeout 30s -- sh -c "cd $FOLDER && find . -type f | LC_ALL=C sort | xargs sha256sum"; } # MACHINE
# The changed files in this list have the hashes that the ledger has for the build.
are_the_tested_ones() { # PERSON LIST
    local wanted path hash
    wanted=$(of_wish "$1" '.build.files | to_entries[] | "\(.value)  ./\(.key)"')
    [ -n "$wanted" ] || { echo "no files in the ledger"; return; }
    while read -r hash path; do
        grep -qxF "$hash  $path" "$2" || { echo "$path is another file"; return; }
    done <<<"$wanted"
    echo yes
}
before_the_wishes() {
    before=$(rows)
    expect "everybody is on the main app, and nobody tries anything" 0 "$(grep -vc ' main -$' <<<"$before" || true)"
    echo "            machines, disks, networks, points: $(things "$RUN")"
}
can_try() { # PERSON: a line for the people
    local version epoch trial trial_epoch
    look
    read -r version epoch trial trial_epoch <<<"$(row "$1")"
    expect "$1 still uses the main app, and tries exactly their wish" "main $(of_wish "$1" .id)" "$version $trial" >&2
    expect "nobody else's row has changed" "$(others_then "$1")" "$(others "$1")" >&2
    marks_of "$1"
}
# What the others' rows said before this wish.
others_then() { grep -v "^$1 " <<<"$before"; } # PERSON
is_tried() { # PERSON
    local version epoch trial trial_epoch machine
    look
    read -r version epoch trial trial_epoch <<<"$(row "$1")"
    machine=$(machine_of "$1" "$trial" "$trial_epoch")
    files_in "$machine" >"$work/tried-$1"
    expect "$1 tries the files that passed the test ($(of_wish "$1" '.build.files | keys | join(", ")'))" yes "$(are_the_tested_ones "$1" "$work/tried-$1")"
    of_wish "$1" '[.id, .build.hash, .build.clean_point] | join(" ")' >"$work/build-$1"
    expect "the AI wrote it" claude-opus-5-6 "$(of_wish "$1" .build.made_by.model)"
    expect "during the trial nobody uses another app than before" "$(cut -d ' ' -f 1,2 <<<"$before")" "$(rows | cut -d ' ' -f 1,2)"
}
said_yes() { # PERSON
    local version epoch trial trial_epoch machine
    look
    read -r version epoch trial trial_epoch <<<"$(row "$1")"
    expect "$1 uses the version that they tried, and tries nothing" "$(cut -d ' ' -f 1 "$work/build-$1") -" "$version $trial"
    expect "nothing was built again: the same build and the same clean point" "$(<"$work/build-$1")" "$(of_wish "$1" '[.id, .build.hash, .build.clean_point] | join(" ")')"
    expect "the ledger says accepted" accepted "$(of_wish "$1" .state)"
    machine=$(machine_of "$1" "$version" "$epoch")
    files_in "$machine" >"$work/used-$1"
    expect "all $(wc -l <"$work/used-$1") files in the machine of their app are those of the trial, to the byte" yes "$(cmp -s "$work/tried-$1" "$work/used-$1" && echo yes)"
    expect "nobody else's row has changed" "$(others_then "$1")" "$(others "$1")"
    before=$(rows)
}
said_no() { # PERSON
    look
    expect "all rows are as before the wish" "$before" "$(rows)"
    expect "the ledger says refused, and the wish has no build" "refused null" "$(of_wish "$1" '"\(.state) \(.build)"')"
    expect "no machine of the wish is left" 0 "$(jq --arg wish "$(of_wish "$1" .id)" '[.machines[] | select(.purpose | tojson | contains($wish))] | length' "$work/ledger.json")"
}

use_our_vm
nobody_uses_the_vm
load "at the start"

part "build, the images, the doorman, and the first start of control"
build -p control --bins --example golden-1-live
bin=$(target_folder)/debug
program=$bin/examples/golden-1-live
docker build -q -t "$VIRTAX_REGISTRY_PUSH/postgres:start" "$ROOT/infra/images/postgres" >/dev/null
database_image=$(push postgres:start)
app_image=$(class_app class-app:start)
mkdir -p "$work/releases" "$work/shots"
CONTROL_DOORMAN_KEY=$(random)$(random)
CONTROL_MACHINE_DATABASE_PASSWORD=$(random)$(random)$(random)
export CONTROL_DOORMAN_KEY CONTROL_MACHINE_DATABASE_PASSWORD CONTROL_VIRTAX_KEY=$VIRTAX_API_KEY
doorman "$CONTROL_DOORMAN_KEY" "$DATA"
profile live "$RUN"
signed_in=${CLAUDE_CONFIG_DIR:-$HOME/.claude}
if [ -n "${CLAUDE_CONFIG_DIR:-}" ]; then of_account=$CLAUDE_CONFIG_DIR/.claude.json; else of_account=$HOME/.claude.json; fi
account=$(jq -er .oauthAccount.emailAddress "$of_account")
export CONTROL_CLAUDE_ADDRESS=$account
mkdir -m 700 "$work/ai" "$work/ai/scratch"
echo '{"spent_before_micro_dollars":0}' >"$work/ai/spent.jsonl"
jq --arg ai "$work/ai" --arg program "$(command -v claude)" --arg config "$signed_in" --argjson cap "$CAP" '. + {ai: "claude",
    ai_model: "claude-opus-5-6", ai_max_answer_tokens: 32000, ai_at_once: 1, ai_input_price: 4000000,
    ai_output_price: 20000000, ai_cap: $cap, ai_folder: $ai, claude_program: $program,
    claude_scratch: ($ai + "/scratch"), claude_config: $config}' "$work/live.json" >"$work/with-ai.json"
mv "$work/with-ai.json" "$work/live.json"
"$bin/first-database" "$work/live.json" >"$work/first.said" 2>&1
since=$(ms)
start_program "$program" serve "$work/live.json"
hears 600
[ "$heard" = ready ] || die "control said '$heard'"
took "$since" "control is ready"
database=$(live_database)
[ "$(wc -w <<<"$database")" = 1 ] || die "wanted one database machine, got '$database' of $(things "$RUN") machines, disks, networks, points"

part "three people, and the wish \"$WORDS\""
start_people 4500 "http://app.localhost:${PUBLIC##*:}/" "$WORDS" "Hello, " "$work/shots"
while IFS= read -r line <&"$from"; do
    case $line in
    "@ before") before_the_wishes; echo >&"$to" ;;
    "@ ready "*) can_try "${line##* }" >"$work/marks" 2>"$work/checks.said"
        cat "$work/checks.said"
        # They ran in this shell, so they are counted.
        echo "            only the wish has: $(<"$work/marks")"
        cat "$work/marks" >&"$to" ;;
    "@ tried "*) is_tried "${line##* }"; echo >&"$to" ;;
    "@ yes "*) said_yes "${line##* }"; echo >&"$to" ;;
    "@ no "*) said_no "${line##* }"; echo >&"$to" ;;
    *) echo "$line" ;;
    esac
done
code=0
wait "$people" || code=$?
people=''
expect "the people in Chromium saw what they had to" 0 "$code"

part "the AI, and what is kept"
echo "            the questions, in micro-dollars at list prices (nobody paid them):"
sed 's/^/            /' "$work/ai/spent.jsonl"
# The second wish has the same words, so an answer for it can be the kept one of the first. A question that the AI had no
# time for is asked again, and the first one costs 0.
for prompt in wish-check wish-code; do
    expect "the AI was asked for the ${prompt#wish-}, and an answer has a cost" yes "$(jq -rs --arg prompt "$prompt" \
        '[.[] | select(.prompt == $prompt).call] as $asked | [.[] | select(.cost > 0).call] as $paid
            | if $asked - $paid != $asked then "yes" else "asked \($asked), with a cost \($paid)" end' "$work/ai/spent.jsonl")"
done
look
# The people and the school are invented. The wishes, their tests and their code are the AI's answers.
jq .versions "$work/ledger.json" >"$ROOT/$RESULTS/golden-1-$stamp-wishes.json"
stop_control
expect "the name of the account is in no answer of the AI, no picture's name, and nothing that control or the browser said" "" \
    "$(of_the_account "$work"/*.said "$work/ledger.json" "$work/ai" "$work/shots" || echo "the search did not work")"
ends
