#!/usr/bin/env bash
# Golden path 2 on real virtax, in the VM of infra/. Nobody else may be using it.
#
# The class app is updated from release 1 to release 2 while people use it. Four of them have a version, with
# code and checks from evidence/. What each check here would show if something were broken is in
# docs/specs/05-update-tester.md, "Golden path 2 on virtax".
#
# Everything is `control` with its own wiring, and nothing stands in for a part of it. A test program starts it
# (golden_2/live/desk.rs), so that the script can look into its ledger. The owner presses "Begin" and "It is fine" on
# their real pages, over HTTP (golden_2/live/owner.rs). The script keeps everything it says in evidence/golden-2/results. The times are of a nested
# VM and not for publishing.
#
# AI=claude sets up `claude -p` with the sign-in of whoever starts this (spec 04). That is for their own wishes and
# their own computer only, and it uses their plan. Its ledger allows 3 dollars at list prices.
#
# COMES has the wishes that have to come along ("missed-deadlines put-away"). Git alone
# can move only handed-in.
#
# PLANTED has the wishes whose first answer of the AI is one that we made wrong on purpose (evidence/golden-2/planted,
# with one mistake that only the comparison can see). It needs AI=claude: the AI gets the reason and one more try.
#
# TAKE_FACTS is an empty folder, for a run that is filmed: demo/record/update-take.sh, started beside this with the same
# folder, presses "Begin" and "It is fine" with a pointer in a browser (take-hooks.sh).
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
COMES=${COMES:-} AI=${AI:-off} PLANTED=${PLANTED:-}
case $AI in off | claude) ;; *) echo "AI is off or claude" >&2; exit 2 ;; esac
. "$ROOT/infra/lib.sh"
[ $# = 0 ] || die "usage: $0"
[ -z "$PLANTED" ] || [ "$AI" = claude ] || die "PLANTED needs AI=claude"
RUN=golden2-$(random)
RESULTS=evidence/golden-2/results
. "$HERE/in-the-vm.sh"
. "$HERE/live-helpers.sh"
. "$HERE/saves-helpers.sh"
. "$HERE/take-hooks.sh"
take_folder_is_empty
keep_output golden-2
LONGEST=120 # minutes for the update. The longest so far took 35
PUBLIC=127.0.0.1:18180
OWNER=teacher-2 # has no version, so nothing else about them is different
DATA=127.0.0.1:18110

work=$(mktemp -d)
control='' desk='' savers='' watcher='' waits='' probe='' to_probe=''
clean() {
    local code=$? pid
    trap - EXIT
    nothing_stops_the_cleanup
    # These also hold the input of the program open.
    for pid in $savers $watcher $waits; do kill -9 "$pid" 2>/dev/null || true; done
    [ -z "$desk" ] || [ -z "${to_desk:-}" ] || exec {to_desk}>&-
    [ -z "$control" ] || kill -TERM "$control" 2>/dev/null || true
    ends_by_itself 30 $control $desk
    stop_probe || true
    [ "$code" = 0 ] || tail -n 6 "$work"/*.said >&2 || true
    # One that was just starting can be back for a moment after the stop, so there is a second try.
    remove_ours "$RUN" || remove_ours "$RUN" || code=1
    clean_vm || code=1
    if [ -n "${KEEP:-}" ]; then cp "$work"/{*.said,saves,seen,memory,found,steps,machines,people,live.ledger,waits,reads,looks,got} "$KEEP"/ || true; fi
    if [ -n "${KEEP:-}" ] && [ -d "$work/ai/answers" ]; then cp -r "$work/ai/"{answers,spent.jsonl} "$KEEP"/ || true; fi
    rm -r "${work:?}"
    take_hears over "$code" || true
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
trap clean EXIT

# --- the program that takes the place of `control`: it gets one line and answers with one
start_desk() {
    mkfifo "$work/desk.in" "$work/desk.out"
    "$program" "$work/live.json" serves "$work/steps" \
        <"$work/desk.in" >"$work/desk.out" 2>"$work/desk.said" &
    desk=$!
    exec {to_desk}>"$work/desk.in" {from_desk}<"$work/desk.out"
    HEARS=600 hears ready
}
heard=''
hears() { # WORDS: the next line has to have them
    IFS= read -r -t "${HEARS:-180}" heard <&"$from_desk" || die "no answer from the program: $(tail -3 "$work/desk.said")"
    [[ "$heard" == *"$1"* ]] || die "wanted '$1', got '$heard'"
}
desk() { echo "$*" >&"$to_desk"; hears ''; } # WORDS...

# --- the people
save_with() { # PAUSE FROM TO AT_ONCE PERSON...
    rm -f "$work/saves.stop"
    "$program" saves "$PUBLIC" "$work/saves" "$@" 2>>"$work/savers.said" &
    savers=$!
}
# One after the other, so far apart that they last this long. test_savers_last.py works it out for each group here.
save_for() { save_with "$(($1 * 60000 / (($3 - $2 + 1) * ($# - 3)) + 1))" "$2" "$3" 1 "${@:4}"; } # MINUTES FROM TO PERSON...
last_seen() { awk -v who="$1" '$3 == who { seen = $4 " " $5 } END { print seen }' "$work/seen"; }           # PERSON
sees() { [ "$(last_seen "$1")" = "page $2" ]; }                                                             # PERSON WHAT
# How often somebody saw something since then, without the last line, which may be half there.
seen_since() { awk -v since="$1" -v who="${2:-}" '$1 >= since && (who == "" || $3 == who) { print $4, $5 }' "$work/seen"; } # SINCE [PERSON]
# How many of the looks since then were anything but these. Without a single look it says so, and not 0.
others_since() { # SINCE KINDS
    local seen
    seen=$(seen_since "$1")
    if [ -z "$seen" ]; then echo "no look at all"; else grep -cvE "^($2) " <<<"$seen" || true; fi
}
# What the people who save got instead of a page, but not these.
others_got() { awk '{ print $4, $5 }' "$work/got" | grep -cvE "^($1) " || true; } # KINDS
kinds() { sort | uniq -c | awk '{ printf "%s%s %s: %d", (NR > 1 ? ", " : ""), $2, $3, $1 }'; }
# "old" and "new" in the order in which this person had them, each change once.
order() { seen_since 0 "$1" | sed -n 's/^page \(old\|new\)-.*/\1/p' | uniq | paste -sd ' '; } # PERSON

# The page of each of the five, with its style sheet, beside the result: evidence/ and the front page show them.
keeps_the_pages() { # WHEN
    local folder=${KEPT_OUTPUT%.txt}-shown lines
    mkdir -p "$folder"
    lines=$("$program" shows "$PUBLIC" "$folder" "$1" 2>&1 || true)
    sed 's/^/            /' <<<"$lines"
    expect "the page and the style sheet of each person are kept, $1 the update" 5 "$(grep -c '^kept ' <<<"$lines" || true)"
}

# --- the memory of the server, each second: when, MiB in use, MiB that forks hold, MiB of virtax's storage
LOOKS=$(cat <<'REMOTE'
while :; do
    used=$(awk '/^MemTotal/ { t = $2 } /^MemAvailable/ { a = $2 } END { print int((t - a) / 1024) }' /proc/meminfo)
    held=$(sudo ~/live/bin/virtax-module-look held 2>/dev/null | sed 's/.*"in_memory":\([0-9]*\).*/\1/')
    store=$(ps -o rss= -p "$(systemctl show -p MainPID --value virtax-storage)")
    echo "$(date +%s%3N) $used $((${held:-0} / 1048576)) $((store / 1024))"
    # Until the other end goes away.
    code=0
    read -r -t 1 _ || code=$?
    [ "$code" -gt 128 ] || break
done
REMOTE
)
start_probe() {
    exec {to_probe}> >(in_vm "$LOOKS" >"$work/memory" 2>"$work/probe.said")
    probe=$!
}
stop_probe() { if [ -n "$probe" ]; then exec {to_probe}>&-; wait "$probe" 2>/dev/null || true; probe=''; fi; }
memory() { # TEXT: what virtax gave, and what is really in use
    local given machines
    sleep 3
    given=$(vx node get worker-0 --json | jq -er '.memoryGiven / 1048576 | floor')
    machines=$(vx machine list --json | jq '[.[] | arrays | .[] | select(.phase == "running")] | length')
    echo "            memory, $1: $machines machines with $given MiB declared; $(tail -1 "$work/memory" |
        awk '{ printf "in use on the server %d MiB, of that held by machines and points %d, by virtax'"'"'s storage %d", $2, $3, $4 }')"
}

load() { echo "            load of this computer, $1: $(cut -d ' ' -f 1-3 /proc/loadavg) (1, 5 and 15 minutes), $(nproc) processors"; } # TEXT
row() { sql "$1" "SELECT concat_ws(' ', (SELECT release FROM release), (SELECT open FROM gate),
    (SELECT count(*) FROM information_schema.columns WHERE table_name = 'messages' AND column_name = 'teacher_only'),
    (SELECT count(*) FROM information_schema.columns WHERE table_name = 'assignments' AND column_name = 'deadline'))"; } # MACHINE
of_wish() { jq -r --arg wish "$1" ".versions[\$wish] | $2" "$work/found" || true; } # WISH FILTER

use_our_vm
nobody_uses_the_vm

part "build, the images, the doorman, and the first start of control"
build -p control --bins --example golden-2-live
bin=$(target_folder)/debug
program=$bin/examples/golden-2-live
docker build -q -t "$VIRTAX_REGISTRY_PUSH/postgres:start" "$ROOT/infra/images/postgres" >/dev/null
database_image=$(push postgres:start)
app_image=$(class_app class-app:start)
next_image=$(class_app class-app:release-2 class-app-v2)
mkdir "$work/releases"
touch "$work/seen" "$work/got"
CONTROL_DOORMAN_KEY=$(random)$(random)
CONTROL_MACHINE_DATABASE_PASSWORD=$(random)$(random)$(random)
export CONTROL_DOORMAN_KEY CONTROL_MACHINE_DATABASE_PASSWORD CONTROL_VIRTAX_KEY=$VIRTAX_API_KEY
doorman "$CONTROL_DOORMAN_KEY" "$DATA"
start_probe
memory "before anything of ours is there"
profile live "$RUN"
jq --arg owner "$OWNER" '.owners = [$owner]' "$work/live.json" >"$work/with-owner.json"
mv "$work/with-owner.json" "$work/live.json"
if [ "$AI" = claude ]; then
    signed_in=${CLAUDE_CONFIG_DIR:-$HOME/.claude}
    account=$HOME/.claude.json
    [ -z "${CLAUDE_CONFIG_DIR:-}" ] || account=$CLAUDE_CONFIG_DIR/.claude.json
    CONTROL_CLAUDE_ADDRESS=$(jq -er .oauthAccount.emailAddress "$account")
    export CONTROL_CLAUDE_ADDRESS
    mkdir -m 700 "$work/ai" "$work/ai/scratch"
    echo '{"spent_before_micro_dollars":0}' >"$work/ai/spent.jsonl"
    mkdir "$work/ai/answers"
    # Kept answers, as if the AI had been asked before. So nothing stands in for a part of `control`.
    for wish in $PLANTED; do cp "$ROOT/evidence/golden-2/planted/$wish"/*.json "$work/ai/answers/"; done
    jq --arg ai "$work/ai" --arg program "$(command -v claude)" --arg config "$signed_in" '. + {ai: "claude",
        ai_model: "claude-opus-5-6", ai_max_answer_tokens: 32000, ai_at_once: 1, ai_input_price: 4000000,
        ai_output_price: 20000000, ai_cap: 3000000, ai_folder: $ai, claude_program: $program,
        claude_scratch: ($ai + "/scratch"), claude_config: $config}' "$work/live.json" >"$work/with-ai.json"
    mv "$work/with-ai.json" "$work/live.json"
fi
echo "            the AI: $AI, wishes that have to come along: ${COMES:-none}, wishes with a planted mistake: ${PLANTED:-none}"
"$bin/first-database" "$work/live.json" >"$work/first.said" 2>&1
start_control
ready
stop_control

part "four people have a version, and one has none"
"$program" "$work/live.json" wishes "$ROOT/evidence" 2>"$work/wishes.said"
start_desk
"$program" watches "$PUBLIC" "$work/seen" 2>"$work/watcher.said" &
watcher=$!
for who in teacher-1 parent-1 parent-2 pupil-3; do soon 60 sees "$who" old-with-wish-says-nothing; done
soon 60 sees teacher-2 old-plain-says-nothing
echo "            each sees the old release, four with their wish and one without"
take_gets_ready
save_with 3000 1 25 4 teacher-1 pupil-1 pupil-2 teacher-2
away=save-pupil-1-1
is_saved() { grep -q " $away saved\$" "$work/saves" 2>/dev/null; }
soon 60 is_saved
expect "the parent puts a message away with their version" "put away" "$("$program" puts-away "$PUBLIC" "$work/saves" "$away")"
some_saves 4
keeps_the_pages before
before=$(things "$RUN")
echo "            machines, disks, networks, points: $before"
memory "before the update"

part "the owner begins the update"
# What a page waited for, if it waited long. The database is asked through virtax, as `control` does it.
python3 "$HERE/control_waits.py" "$desk" "$work/live.ledger" "$work/waits" \
    vx machine exec "$(live_database)" --no-terminal --timeout 10s -- su postgres -c 'psql -qAtc "SELECT 1"' 2>"$work/waits.said" &
waits=$!
load "when the update begins"
begun=$(ms) stands='' copied='' asked='' switching='' switches='' quick='' slow_again='' mistaken='' refused=''
if ! pointer_begins; then
    begins=$("$program" owner-begins "$PUBLIC" "$OWNER" release-2 2>>"$work/owner.said") || die "the owner could not begin"
    expect "the owner presses \"Begin\" on their page" "begun: 200 Updates · Wishtree" "$begins"
fi
end=$(($(ms) + LONGEST * 60 * 1000))
while :; do
    [ "$(ms)" -lt "$end" ] || die "the update takes longer than $LONGEST minutes: $stands"
    desk stands
    if [ "$heard" != "$stands" ]; then
        stands=$heard
        took "$begun" "$stands"
        load "then"
    fi
    case "$stands" in Switching* | Done*) switches=${switches:-$(ms)} ;; esac
    # Many saves for the switch alone. The state before it comes some seconds earlier.
    case "$stands" in VersionsTested* | Ready* | Switching* | Done*) if [ -z "$quick" ]; then
        quick=yes
        stop_savers
        save_with 1500 26 48 4 teacher-1 pupil-1 pupil-2 teacher-2
    fi ;; esac
    case "$stands" in Done*) if [ -z "$slow_again" ]; then
        slow_again=yes
        some_saves 6
        stop_savers
        save_for 10 31 48 pupil-4 pupil-5 pupil-6
    fi ;; esac
    case "$stands" in
    Planned* | '') ;;
    *) if [ -z "$copied" ]; then
        copied=$(ms)
        some_saves 4
        stop_savers
        echo "            a save during the copy waited $(longest "$begun")"
        expect "nobody who saved during the copy was refused" 0 "$(not_saved "$begun")"
        # Somebody saves now and then while the versions are tested.
        save_for "$LONGEST" 1 30 pupil-4 pupil-5 pupil-6
    fi ;;
    esac
    case "$stands" in
    *" asks-the-owner "*)
        # After a no to a planted mistake the version is built again, so there can be a question about the next build.
        [ -z "$asked" ] || [ -n "$mistaken" ] || die "it asks a second time: $stands"
        asked=$stands
        for who in teacher-1 parent-1 parent-2 pupil-3; do expect "$who still sees their old version" "page old-with-wish-says-nothing" "$(last_seen "$who")"; done
        desk found
        echo "$heard" >"$work/found"
        switching=$(ms)
        # The safety net: nobody says yes to a mistake that we planted. It must never be what catches it (below).
        read -ra questions <<<"${asked##* asks-the-owner }"
        finds_mistaken "${questions[@]}"
        refused+=$mistaken
        # A filmed run looks at everything in the same way, and leaves only the press to the pointer.
        by_pointer='' does=owner-answers
        if pointer_can_press && [ -z "$mistaken" ]; then by_pointer=yes does=owner-looks; fi
        # shellcheck disable=SC2086 # each wish is a word
        "$program" "$does" "$PUBLIC" "$OWNER" $mistaken >"$work/yes" 2>>"$work/owner.said" || die "the owner could not answer"
        sed 's/^/            /' "$work/yes"
        expect "the owner opens each question, with its pairs of pages if it has any, and answers there" \
            "$(tr ' ' '\n' <<<"${asked##* asks-the-owner }" | sort | paste -sd ' ')" "$(cut -d : -f 1 "$work/yes" | sort | paste -sd ' ')"
        # If the pointer did not get to all of them, the next round asks the test program about the rest.
        [ -z "$by_pointer" ] || pointer_says_yes "${questions[@]}" || asked=''
        ;;
    *" over "*) break ;;
    esac
    sleep 0.3
done
take_hears_the_switch
expect "it has switched, and everything is cleared up" "Done over Switched" "$stands"
echo "            the owner was asked: ${asked:-never}"
some_saves 3
# Without a question to the owner nobody marked the moment of the switch.
switching=${switching:-$begun}
echo "            a save during the switch waited $(longest "$switching")"
stop_savers

part "what became of the four versions"
desk found
echo "$heard" >"$work/found"
jq -c . "$work/found"
echo "            each change of a version's row: when (ms since the program was ready), which one, and why the last try failed"
jq -R -r 'capture("^(?<at>[0-9]+) (?<version>[^ ]+) (?<row>.*)$") | (.row | fromjson) as $row
    | "            \(.at) \(.version): try \($row.tries.number // 0), \($row.tries.last | if type == "object" then .built.found else . end | tojson), old one \($row.old_version.safety // "not tested"), last failure \($row.last_failure | tojson)"' "$work/steps"
# The page of the planted mistake. A renamed label also makes the comparison stop a version, so "failed" is not enough.
declare -A mistake_on=([missed-deadlines]=/messages [put-away]=/upcoming)
# The reasons for each try that every other test let through and that the comparison refused.
only_the_comparison_saw() { # WISH
    jq -R -r --arg wish "$1" 'capture("^[0-9]+ (?<version>[^ ]+) (?<row>.*)$") | select(.version == $wish) | .row | fromjson
        | (.tries.last | objects | .built.found) as $found
        | select($found.own_check == "passed" and $found.owner_checks == "passed" and $found.comparison == "failed")
        | .last_failure.other_test.why // "no reason"' "$work/steps" | sort -u
}
for wish in $PLANTED; do
    why=$(only_the_comparison_saw "$wish")
    echo "            $wish: only the comparison refused it: ${why:-never}"
    expect "$wish: the owner was never asked about the build with the planted mistake" yes "$([[ " $refused" == *" $wish "* ]] && echo "no, they had to refuse it" || echo yes)"
    expect "$wish: the reason names the page of the planted mistake" yes "$([[ "$why" == *", on ${mistake_on[$wish]}: "* ]] && echo yes)"
done
database=$(live_database)
version_of() { sql "$database" "SELECT version FROM access WHERE person = '$1'"; } # PERSON
declare -A shows
stands_for() { # WISH PERSON: did it come along or not as it had to, and is its person where that puts them?
    local wish=$1 who=$2 wanted=no came=no new place
    [[ " $COMES " != *" $wish "* ]] || wanted=yes
    new=$(version_of "$who")
    [ -n "$new" ] || new='no answer from the database'
    [ "$new" != "$(of_wish "$wish" '.tries.last | objects | .built.version')" ] || came=yes
    expect "$wish: did it come along" "$wanted" "$came"
    [ "$(of_wish "$wish" '.tries.last | objects | .built.found.own_check')" != looks_different ] ||
        echo "            $wish: its check does not show whether it works with the new release"
    if [ "$came" = yes ]; then
        expect "$wish: each of its tests has an answer that allows it" true "$(of_wish "$wish" '.tries.last.built
            | (.owner.is_fine == true) as $yes | .found.owner_checks == "passed"
            and all(.found.own_check, .found.comparison; . == "passed" or (. == "looks_different" and $yes))')"
        shows[$who]=new-with-wish-says-nothing
        return
    fi
    place=$(of_wish "$wish" '.old_version.safety')
    echo "            the old build of $wish, with the new data beside the new app: $place"
    case "$place" in
    safe) place=$wish shows[$who]=old-with-wish-says-nothing ;;
    unsafe) place=main shows[$who]=new-plain-says-why ;;
    *) place='what the test of the old version says' shows[$who]=nothing-known ;;
    esac
    expect "$who is where the test of the old version says" "$place" "$new"
}
stands_for missed-deadlines teacher-1
stands_for put-away parent-1
stands_for this-week parent-2
stands_for handed-in pupil-3
expect "handed-in: git moved it, and nobody asked the AI" "carried_over 1" "$(of_wish handed-in '"\(.tries.last.built.how) \(.tries.number)"')"
expect "teacher-2 is on the main app" main "$(version_of teacher-2)"

part "what people see"
switched=$(ms)
sleep 10
shows[teacher-2]=new-plain-says-nothing
for who in teacher-1 parent-1 parent-2 pupil-3 teacher-2; do
    page=${shows[$who]}
    # In a shell of its own: the checks after it have to run also if this one fails.
    (soon 60 sees "$who" "$page") || true
    expect "$who sees" "page $page" "$(last_seen "$who")"
    case "$page" in old-*) wanted=old ;; *) wanted='old new' ;; esac
    expect "$who had each release once, in this order" "$wanted" "$(order "$who")"
done
# On the main app nothing can be put away.
case "${shows[parent-1]}" in *-with-wish-*) wanted=away ;; *) wanted='the wish is not there' ;; esac
expect "the message is still away for whoever has the wish, and the others are there" "$wanted" "$("$program" still-away "$PUBLIC" "$away")"
keeps_the_pages after
touch "$work/seen.stop" "$work/waits.stop"
wait "$watcher"
wait "$waits"
waits=''
echo "            each page that took over 2 s, was broken or said that it is slow, and what control waited for meanwhile (up to a second later):"
awk 'NR == FNR { at[NR] = $1; what[NR] = $2; ms[NR] = $3; n = NR; next }
    $2 - $1 > 2000 || $4 == "broken" || $4 == "told-it-is-slow" { disk = cpu = late = asked = many = longest = reads = read = 0
        for (i = 1; i <= n; i++) if (at[i] >= $1 && at[i] <= $2 + 1000) {
            if (what[i] == "disk") disk += 100; else if (what[i] == "cpu") cpu += ms[i]
            else if (what[i] == "late") late += ms[i]; else if (what[i] == "commit") { many++; if (ms[i] > longest) longest = ms[i] }
            else if (what[i] == "read") { reads++; if (ms[i] > read) read = ms[i] }
            else if (ms[i] > asked) asked = ms[i] }
        printf "            %s %s %s, %d ms: %d commits into the ledger, the longest %d ms, %d looks into the ledger, the longest %d ms, its thread on the disk %d ms, no processor %d ms (all threads), this computer late %d ms, the database asked beside it %d ms\n",
            $3, $4, $5, $2 - $1, many, longest, reads, read, disk, cpu, late, asked }' <(cat "$work/waits" "$work/reads") "$work/seen"
watcher=''
echo "            in the whole run: $(seen_since 0 | kinds)"
echo "            since the owner's yes: $(seen_since "$switching" | kinds)"
echo "            the longest wait for a page was $(awk '$2 - $1 > most { most = $2 - $1 } END { print most }' "$work/seen") ms"
echo "            the commits into the ledger, by journal: $(awk '$2 == "commit" { print $3 }' "$work/waits" | sort -n |
    awk '{ ms[NR] = $1 } END { if (!NR) print "none seen"; else printf "%d, middle %d ms, 99%% under %d ms, longest %d ms", NR, ms[int((NR + 1) / 2)], ms[int(NR * 0.99 + 0.99)], ms[NR] }'), at most $(
    awk '$2 == "commit" { n[int($1 / 1000)]++ } END { for (s in n) if (n[s] > most) most = n[s]; print most + 0 }' "$work/waits") in one second"
echo "            our looks into the ledger, in the same queue as the data requests: $(awk '$2 == "read" { print $3 }' "$work/reads" | sort -g |
    awk '{ ms[NR] = $1 } END { if (!NR) print "none"; else printf "%d, middle %.2f ms, 99%% under %.2f ms, longest %.2f ms", NR, ms[int((NR + 1) / 2)], ms[int(NR * 0.99 + 0.99)], ms[NR] }')"
echo "            the people who save got instead of a page: $(awk '{ print $4, $5 }' "$work/got" | kinds)"
no_broken='page|asked-to-wait|asked-to-open-again|told-of-the-update'
expect "nobody saw a broken page: of those who look, and of those who save" "0 0" "$(others_since 0 "$no_broken") $(others_got "$no_broken|given-back|refused")"
expect "no save was refused in the whole run" 0 "$(awk '$4 == "refused"' "$work/saves" | wc -l)"
expect "each page with messages that the parent saw is a line in looks" "$(awk '$3 == "parent-1" && $4 == "page"' "$work/seen" | wc -l)" \
    "$(jq -s '[.[] | select(.who == "parent-1" and has("saves"))] | length' "$work/looks")"
# Whoever has the app open at the switch hears of it at the next click, once (spec 03, status 409).
echo "            told of the update in the page that was open: $(awk '$4 == "told-of-the-update" { printf "%s after %d ms, ", $3, $2 - since }' since="$switches" "$work/seen")"
expect "nobody was told of the update twice, or before the switch" 0 "$(awk -v since="$switches" \
    '$4 == "told-of-the-update" && ($2 < since || n[$3]++) { wrong++ } END { print wrong + 0 }' "$work/seen")"
expect "after the switch, nobody was asked to wait or to open it again" 0 "$(others_since "$switched" page)"

take_is_over
part "the database, and what is left"
expect "there is one database: no test world is left" 1 "$(wc -w <<<"$database")"
expect "release 2 is live, its gate is open, and its change was done" "release-2 t 1 0" "$(row "$database")"
nothing_lost "$database" "at the end"
nobody_sent_too_much "$database"
# At a switch everybody gets a new epoch, and a machine for an older one lets nobody in any more. The switch takes
# them away in its last step, which can wait up to 30 seconds for the pages that are still open there.
old_machines() {
    desk machines
    echo "$heard" >"$work/machines"
    jq '[.[].purpose | objects | .app | select(.kind == "private")]
        | group_by(.person) | map((map(.epoch) | max) as $now | map(select(.epoch < $now)) | length) | add // 0' "$work/machines"
}
no_old_machine() { [ "$(old_machines)" = 0 ]; }
(soon 40 no_old_machine) || true
expect "no machine is left that nobody can use any more" 0 "$(old_machines)"
# Without a list from virtax it says "no-answer". The next check is red then, and the rest of the run is still kept.
after=$(things "$RUN") || true
expect "virtax gave every list" yes "$([[ $after == *no-answer* ]] || echo yes)"
echo "            machines, disks, networks, points: $after, before the update $before"
desk machines
echo "$heard" >"$work/machines"
jq -r '.[] | "            \(.world | tojson) \(.purpose | tojson)"' "$work/machines"
count=$(jq length "$work/machines")
expect "virtax has the machines of the ledger, each with one disk and one network" "$count $count $count" "${after% *}"
if [ "$AI" = claude ]; then
    echo "            the questions to the AI:"
    sed 's/^/            /' "$work/ai/spent.jsonl"
fi
memory "after the update"
load "after the update"
sql "$database" "SELECT version, count(*) FROM access GROUP BY version" >"$work/people"
end_desk() { exec {to_desk}>&-; wait "$desk"; desk=''; exec {from_desk}<&-; }
end_desk
stop_probe
awk '{ if ($2 > a) { a = $2; at = $1 } if ($3 > b) b = $3 } NR == 1 { first = $1 } END {
    printf "            the memory in %d looks: at most %d MiB in use on the server, %d s after the first look, and at most %d MiB held\n", NR, a, (at - first) / 1000, b }' "$work/memory"
ends
