# shellcheck shell=bash
# The second half of golden path 1 with SHARED=yes: somebody else uses the change that its author has kept, each in a machine of their own (spec 13).
# live.sh and the rehearsal source it after behind.sh. shared.js says when: "@ shared MOMENT JSON", with what the people saw. They only tell, and here
# it is judged, so that test_then_shared.py can show each rule red without a browser. Its names and rules are written there.
#
# **Nothing here ends the script early.** Whatever is missing, a machine or an answer, makes its check red, and the next ones are still asked.
# It needs what `said_yes` has left (`before`, build-AUTHOR and used-AUTHOR), and WORDS, AUTHOR, JOINS, OWNER, OTHER_ROLES, SPENT, PROMPTS and NO_VIRTAX. With virtax also AT, from in-the-vm.sh.

MOMENTS='before offered read opened tries joined taken-back goes-back'
SCHOOL=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/contracts/seed.json
came='' moment='' rows_of_both='' asked_until='' its_machine='' other_machine=''

# --- what the people saw, and what the ledger has
# Their page has nothing of the change: not the sentence, and not its ID in the markup either. An error page has nothing to say.
SAW_NOTHING='def nothing_of_it: .status == 200 and ([.text, .html] | all((contains($words) or contains($version)) | not));
    def is_offered_nothing: nothing_of_it and (.text | contains("Changes of others"));'
of_the_school() { jq -r --arg who "$1" "$2" "$SCHOOL"; } # PERSON FILTER
saw() { # FILTER: `yes`, or what is there instead
    jq -r --arg words "$WORDS" --arg version "$(shared_version)" --arg name "$(of_the_school "$AUTHOR" '.people[] | select(.id == $who).name')" \
        --arg author "$AUTHOR" --arg joins "$JOINS" --arg others "$OTHER_ROLES" "$SAW_NOTHING $1" "$work/shared-$moment.json" 2>>"$work/shared.said" || echo "nobody knows"
}
shared_version() { cut -d ' ' -f 1 "$work/build-$AUTHOR"; }
shared_build() { cut -d ' ' -f 2 "$work/build-$AUTHOR"; }
clean_point() { cut -d ' ' -f 3 "$work/build-$AUTHOR"; }
rows_now() { rows || echo "the database gave no answer"; }
rows_but() { grep -v "^$1 " <<<"$2" || true; } # PERSON ROWS
nobody_moved() { expect "rule $1: $2 changes nobody's row" "$3" "$(rows_now)"; } # RULE WHAT ROWS
# The one machine of the shared change that belongs to this right, or nothing.
machine_for() { # PERSON EPOCH
    jq -r --arg who "$1" --arg version "$(shared_version)" --arg epoch "$2" '[.machines[] | select(.world == "live") | select(.purpose | objects | .app | objects
        | .kind == "private" and .person == $who and .version == $version and (.epoch | tostring) == $epoch) | .id] | if length == 1 then .[0] else empty end' "$work/ledger.json" || true
}
in_the_ledger() { jq -r --arg id "$1" '.machines[] | select(.id == $id) | "\(.network) \(.disk)"' "$work/ledger.json" || true; } # MACHINE: NETWORK DISK

# --- the files
# Every one of these machines has the files of the author's app, to the byte, and those are the tested ones.
have_the_tested_files() { # MACHINE...
    local machine
    for machine in "$@"; do
        [ -n "$machine" ] || { echo "a machine is missing"; return; }
        files_in "$machine" >"$work/files-now" 2>>"$work/shared.said" || { echo "nobody knows the files of $machine"; return; }
        cmp -s "$work/used-$AUTHOR" "$work/files-now" || { echo "$machine has other files"; return; }
    done
    are_the_tested_ones "$AUTHOR" "$work/used-$AUTHOR"
}

# --- virtax, and one machine at the door of the other
of_virtax() { # MACHINE: PHASE NETWORK DISK ADDRESS
    vx machine get "$1" --json 2>>"$work/shared.said" | jq -r '[.phase, ([.shape.devices[] | select(.kind == "net")][0] | .network),
        ([.shape.devices[] | select(.kind == "block")][0] | .disk), ([.shape.devices[] | select(.kind == "net")][0] | .address)] | join(" ")'
}
# From inside, as the app would do it. Both listen on port 80: the app in its machine, and our doorman at AT (in-the-vm.sh), where the app gets its data.
reaches() { # MACHINE ADDRESS: an address of virtax, or the word `doorman`
    local address=$2
    [ "$address" != doorman ] || address=$AT
    vx machine exec "$1" --no-terminal --timeout 15s -- php -r 'echo @stream_socket_client("tcp://$argv[1]:80", $code, $why, 3) ? "answers\n" : "nothing\n";' -- "$address" 2>>"$work/shared.said"
}
# What answers at its own address, at that of the other one, and at our doorman's. If its own app or the doorman says nothing, "nothing" at the other one shows nothing.
meets() { # MACHINE ITS-ADDRESS OTHER-ADDRESS
    [ -n "$1" ] && [ -n "$2" ] && [ -n "$3" ] || { echo "a machine or an address is missing"; return; }
    echo "$(reaches "$1" "$2" || echo "not asked") $(reaches "$1" "$3" || echo "not asked") $(reaches "$1" doorman || echo "not asked")"
}
two_in_virtax() {
    local one other its others phase network disk its_address other_address
    if [ "${NO_VIRTAX:-}" = yes ]; then echo "            not asked without virtax: 3 checks"; return; fi
    one=$([ -z "$its_machine" ] || of_virtax "$its_machine" || true)
    other=$([ -z "$other_machine" ] || of_virtax "$other_machine" || true)
    its=$(in_the_ledger "$its_machine") others=$(in_the_ledger "$other_machine")
    expect "rule 4: virtax has both machines too, and each runs on the network and the disk that the ledger names" "running ${its:-?}, running ${others:-?}" \
        "$(cut -d ' ' -f 1-3 <<<"$one"), $(cut -d ' ' -f 1-3 <<<"$other")"
    read -r phase network disk its_address <<<"$one"
    read -r phase network disk other_address <<<"$other"
    expect "rule 4: from the machine of $AUTHOR its own app answers, nothing at that of $JOINS, and our doorman answers" "answers nothing answers" "$(meets "$its_machine" "$its_address" "$other_address")"
    expect "rule 4: from the machine of $JOINS its own app answers, nothing at that of $AUTHOR, and our doorman answers" "answers nothing answers" "$(meets "$other_machine" "$other_address" "$its_address")"
}

# --- the eight moments
nobody_has_asked() {
    expect "rule 2: before the yes of $AUTHOR nobody is offered anything" yes "$(saw '[.others[$joins, ($others | split(" ")[])] | is_offered_nothing] | if all then "yes" else "no" end')"
}
the_author_says_yes() {
    asked_until=$(questions)
    [[ $asked_until =~ ^[0-9]+$ ]] || asked_until='' # two unknown numbers are equal, and show nothing
    expect "rule 2: $AUTHOR reads first that others will see their name and this sentence" yes "$(saw '.question | if .status == 200
        and (.text | contains("They will see your name and this sentence") and contains($name) and contains($words)) then "yes" else .text end')"
    expect "rule 2: the yes of $AUTHOR alone offers nothing to $JOINS" yes "$(saw 'if .others[$joins] | is_offered_nothing then "yes" else "no" end')"
    expect "rule 2: the page of the owner isn't there for anybody else" "404 404 404 404" "$(saw '[.owners_page[$author, $joins, ($others | split(" ")[])].status] | join(" ")')"
    nobody_moved 2 "the yes of $AUTHOR" "$before"
}
the_owner_reads() {
    local change
    change=$(of_wish "$AUTHOR" '.build.change | map({file, goes: .find, comes: (.content // .replace)}) | tojson' || true)
    expect "rule 3: all of the code stands above the button, and nothing of it has to be scrolled" yes \
        "$(saw 'if .boxes > 0 and .boxes_above == .boxes and .scrolls == 0 then "yes" else "\(.boxes_above) of \(.boxes) boxes, and \(.scrolls) scroll" end')"
    expect "rule 3: the button is for the build that $AUTHOR uses" "$(shared_build)" "$(saw .build)"
    expect "rule 3: the owner reads each file of the change in the ledger, to the byte" yes \
        "$([ "$(saw '.files | map({file, goes, comes}) | tojson')" = "${change:-nothing}" ] && echo yes || echo "another text, or other files")"
}
the_owner_says_yes() {
    local who
    expect "rule 2: after the yes of $OWNER it is open" yes "$(saw '.page | if .status == 200 and (.text | contains("It is open to others.")) then "yes" else .text end')"
    expect "rule 2: $JOINS is offered it, with the name of $AUTHOR" yes \
        "$(saw '.others[$joins] | if .status == 200 and (.text | contains("\($name) made this:") and contains($words)) and (.html | contains($version)) then "yes" else .text end')"
    expect "rule 1: the field that we compute for a made-up request is the one that stands on a page" yes \
        "$(saw '.field | if (.computed | length) == 64 and .computed == .on_the_page then "yes" else tojson end')"
    expect "rule 1: whoever has another role ($OTHER_ROLES) is offered nothing" yes "$(saw 'if [.others[$others | split(" ")[]] | is_offered_nothing] | all then "yes" else "no" end')"
    for who in $OTHER_ROLES; do
        expect "rule 1: the made-up request of $who gets the answer for a change that doesn't exist" yes \
            "$(saw ".made_up[\"$who\"] | if .this.status == 404 and .this == .nobodys then \"yes\" else tojson end")"
    done
    nobody_moved 1 "a made-up request" "$before"
    expect "rule 1: no machine has started for anybody but $AUTHOR" "" "$(jq -r --arg author "$AUTHOR" '[.machines[] | select(.world == "live") | .purpose | objects | .app | objects
        | select(.kind != "everyone") | .person // "everybody" | select(. != $author)] | join(" ")' "$work/ledger.json" || echo "nobody knows")"
}
they_try_it() {
    local version epoch trial trial_epoch
    read -r version epoch trial trial_epoch <<<"$(row "$JOINS" || true)"
    expect "rule 7: $JOINS still uses the main app, and tries exactly the change of $AUTHOR" "main $(shared_version)" "$version $trial"
    expect "rule 7: the trial changes nobody else's row" "$(rows_but "$JOINS" "$before")" "$(rows_but "$JOINS" "$(rows_now)")"
    expect "rule 5: the trial has the files of the app of $AUTHOR, to the byte, and they are the tested ones" yes "$(have_the_tested_files "$(machine_for "$JOINS" "$trial_epoch")")"
}
they_have_it_too() {
    local version epoch trial trial_epoch who
    rows_of_both=$(rows) || rows_of_both='' # two answers that did not come would be equal
    expect "rule 2: before their yes $JOINS reads whose wish it was, and that it can save and send in their name" "yes and our bar says whose it is" "$(saw '.question | if .status == 200
        and (.text | contains("\($name) wished for:") and contains($words) and contains("From then on it can save and send in your name.")) then "yes" else .text end') and $(
        saw 'if .label == "\($name)'\''s change: \($words | if length > 60 then .[:60] + "…" else . end)" then "our bar says whose it is" else .label end')"
    for who in "$AUTHOR" "$JOINS"; do
        expect "rule 7: the page of $who has a child of theirs, and none of the other parent" yes "$(sees_only_their_own "$who")"
    done
    read -r version epoch trial trial_epoch <<<"$(row "$AUTHOR" || true)"
    its_machine=$(machine_for "$AUTHOR" "$epoch")
    read -r version epoch trial trial_epoch <<<"$(row "$JOINS" || true)"
    other_machine=$(machine_for "$JOINS" "$epoch")
    expect "rule 7: $JOINS uses the change of $AUTHOR, and tries nothing" "$(shared_version) -" "$version $trial"
    expect "rule 7: the yes changes nobody else's row" "$(rows_but "$JOINS" "$before")" "$(rows_but "$JOINS" "$rows_of_both")"
    expect "rule 4: the ledger has two machines for the two, on two networks and with two disks" yes "$(are_two "$its_machine" "$other_machine")"
    expect "rule 4: no machine is shared" 0 "$(jq '[.machines[] | select(.purpose | objects | .app | objects | .kind == "shared")] | length' "$work/ledger.json" || echo "nobody knows")"
    two_in_virtax
    expect "rule 5: both machines have the same files, to the byte, and they are the tested ones" yes "$(have_the_tested_files "$its_machine" "$other_machine")"
    expect "rule 5: it is still the same build and the same clean point" "$(<"$work/build-$AUTHOR")" "$(of_wish "$AUTHOR" '[.id, .build.hash, .build.clean_point] | join(" ")' || true)"
}
are_two() { # MACHINE MACHINE
    [ -n "$1" ] && [ -n "$2" ] || { echo "a machine is missing"; return; }
    jq -r --arg one "$1" --arg other "$2" '[.machines[] | select(.id == ($one, $other))] | if length == 2
        and all(.[] | .network, .disk; . != null and . != "") and .[0].network != .[1].network and .[0].disk != .[1].disk then "yes" else map({id, network, disk}) | tojson end' "$work/ledger.json" || echo "nobody knows"
}
sees_only_their_own() { # PERSON
    local other=$JOINS children='. as $all | .parents[] | select(.person == $who).children[] as $id | $all.people[] | select(.id == $id).name'
    [ "$1" != "$JOINS" ] || other=$AUTHOR
    jq -r --arg who "$1" --arg own "$(of_the_school "$1" "$children")" --arg others "$(of_the_school "$other" "$children")" '.pages[$who] // "" | . as $page
        | def there($names): [$names | split("\n")[] | select(. != "" and (. as $name | $page | contains($name)))];
        if $own == "" or $others == "" then "nobody knows the children" elif there($own) != [] and there($others) == [] then "yes"
        else "of theirs: \(there($own)), of the other: \(there($others))" end' "$work/shared-$moment.json" 2>>"$work/shared.said" || echo "nobody knows"
}
the_owner_says_no() {
    expect "rule 6: after the no of $OWNER the next page of $JOINS is the normal app, and says why" "The normal app, and why: true" \
        "$(saw '.app | "\(.label), and why: \(.text | contains("This change was taken back"))"')"
    # The second half is no proof of the no: whoever has joined once can't try it a second time in any case.
    expect "rule 6: $JOINS finds no way back in their list, and a second trial isn't begun for whoever has joined once" "true true" "$(saw '"\(.list | nothing_of_it) \(.made_up.try.status | IN(404, 409))"')"
    nobody_moved 6 "the no" "${rows_of_both:-nobody had it}"
}
# They have gone to the normal app by the button in their list. While their row still had the change, a request to go there would have asked nobody.
they_go_back() {
    expect "rule 6: the made-up request of $JOINS to go back gets the answer for a change that doesn't exist" yes \
        "$(saw '.made_up | if .this.status == 404 and .this == .nobodys then "yes" else tojson end')"
    expect "rule 6: after it $JOINS is still on the normal app, and nobody else's row has changed" \
        "$(awk -v who="$JOINS" '$1 == who { print who, "main", "-"; next } { print }' <<<"${rows_of_both:-nobody had it}"), The normal app" "$(rows_now), $(saw .app.label)"
}

at_shared() { # MOMENT JSON
    came="${came:+$came }$1" moment=$1
    printf '%s\n' "$2" >"$work/shared-$1.json"
    look
    case $1 in
    before) nobody_has_asked ;;
    offered) the_author_says_yes ;;
    read) the_owner_reads ;;
    opened) the_owner_says_yes ;;
    tries) they_try_it ;;
    joined) they_have_it_too ;;
    taken-back) the_owner_says_no ;;
    goes-back) they_go_back ;;
    esac # Another one makes rule 0 red.
}

# --- at the end, when `control` has stopped
questions() { jq -s '[.[] | select(.prompt)] | length' "$SPENT" || echo "nobody knows"; } # to the AI
# A line for each of the four: where both machines come from, the row about sharing, what could open a shared machine, and what was built.
of_the_file() { # LEDGER-FILE
    python3 - "$1" "$(shared_build)" "$(clean_point)" "$OWNER" "$JOINS" "$its_machine" "$other_machine" <<'EOF' || true
import json, sqlite3, sys
file, build, point, owner, joins, *machines = sys.argv[1:]
base = sqlite3.connect(f"file:{file}?mode=ro", uri=True)
say = lambda is_right, else_say: print("yes" if is_right else else_say)

comes_from = {}
for (rest,) in base.execute("SELECT rest FROM operations WHERE kind = 'fleet/fork'"):
    work = json.loads(rest)
    rows = [step["state"]["done"]["id"] for step in work["steps"] if step["name"] == "machine-row" and isinstance(step["state"], dict) and "done" in step["state"]]
    plan = dict(work["input"]["plan"])
    if rows and isinstance(plan.get("machine"), dict):
        comes_from[rows[0]] = plan["machine"]["Machine"]["source"]
wanted = {"Point": point}
say(all(machines) and all(comes_from.get(machine) == wanted for machine in machines), f"they come from {[comes_from.get(machine) for machine in machines]}, wanted {point}")

rows = [json.loads(rest) for (rest,) in base.execute("SELECT rest FROM shared_wishes")]
says = (rows[0].get("open") or {}) if len(rows) == 1 else {}
yes, no = says.get("approved") or {}, says.get("taken_back") or {}
say(says.get("offered") is not None and (yes.get("build"), yes.get("by")) == (build, owner) and no.get("by") == owner and rows[0]["joined"] == [joins],
    f"{len(rows)} rows: {json.dumps(rows)}")

[approvals] = base.execute("SELECT count(*) FROM approvals").fetchone()
kinds = sorted({kind for (kind,) in base.execute("SELECT sharing FROM versions")})
say(approvals == 0 and kinds == ["private"], f"{approvals} approvals, and versions that are {kinds}")

[built] = base.execute("SELECT count(*) FROM operations WHERE kind = 'build-wish'").fetchone()
print(built)
EOF
}
which_answers() {
    local prompt kept='' anew=''
    for prompt in $PROMPTS; do
        if jq -es --arg prompt "$prompt" 'any(.[]; .prompt == $prompt)' "$SPENT" >/dev/null; then anew+=" $prompt"; else kept+=" $prompt"; fi
    done
    echo "            the AI's answers: kept for ${kept:- none}, asked anew for ${anew:- none}" | sed 's/for  /for /g'
}
shared_at_the_end() { # LEDGER-FILE
    local -a found
    mapfile -t found < <(of_the_file "$1" 2>>"$work/shared.said")
    expect "rule 5: both machines are forks of the clean point of the change" yes "${found[0]:-nobody knows}"
    expect "rule 2: the ledger has the yes of $AUTHOR, the yes of $OWNER to this build, only $JOINS as who joined, and the no" yes "${found[1]:-nobody knows}"
    expect "rule 4: nobody has approved a shared machine, and every version is private" yes "${found[2]:-nobody knows}"
    expect "rule 5: one wish was built, and nobody asked the AI after the yes of $AUTHOR" "1 wish, ${asked_until:-a number of} questions" "${found[3]:-?} wish, $(questions) questions"
    expect "rule 0: all moments were asked, each once" "$MOMENTS" "$came"
    which_answers
}
