# shellcheck shell=bash
# What stands behind the pages at each moment that the people name: in the live database, in the ledger, and in the files of
# the machines. Source it after apps/control/tests/live-helpers.sh and helpers.sh, with RUN and `work` set, and `database`
# before the people come. Without virtax, whoever sources it replaces `sql`, `files_in` and `things` afterwards.

FOLDER=/var/www/html # of the app in its machine, as in apps/control/src/wiring/live.rs

# In place of the one in live-helpers.sh: what went wrong is kept.
sql() { # MACHINE SQL
    vx machine exec "$1" --no-terminal --timeout 10s -- su postgres -c "psql -qAtc \"$2\"" 2>>"$work/sql.said" ||
        { say "the database gave no answer to: $2"; return 1; }
}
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
    expect "the wish's own test ran twice with this change, and passed both times" "true true" "$(own_test "$1")"
    of_wish "$1" '[.id, .build.hash, .build.clean_point] | join(" ")' >"$work/build-$1"
    expect "the AI wrote it" claude-opus-5-6 "$(of_wish "$1" .build.made_by.model)"
    expect "during the trial nobody uses another app than before" "$(cut -d ' ' -f 1,2 <<<"$before")" "$(rows | cut -d ' ' -f 1,2)"
}
# At the end, when `control` has stopped.
red_then_green() { # LEDGER-FILE PERSON...
    local who version red
    for who in "${@:2}"; do
        version=$(cut -d ' ' -f 1 "$work/build-$who") || version=none
        red=$(red_without "$1" "$version")
        echo "            the own test of $who's wish, without the change: $red. With it: $(green_with "$version")"
        expect "the own test of $who's wish was red without the change, and green twice with it" "red, true true" "${red%%, and*}, $(green_with "$version")"
    done
}
# At the end too. A check that fails is a warning to the person and never a no (spec 04), so only a wish about which nobody
# got a clear answer is red.
the_owners_checks_ran() { # LEDGER-FILE PERSON...
    local who version said clear
    for who in "${@:2}"; do
        version=$(cut -d ' ' -f 1 "$work/build-$who") || version=none
        said=$(owner_checks_of "$1" "$version")
        echo "            the owner's checks on $who's wish, before the yes: $said"
        clear=$said
        case $said in "all passed" | "one fails, "*) clear=yes ;; esac
        expect "the owner's checks ran on $who's wish before the yes, and have a clear answer" yes "$clear"
    done
}
# At the end too. A wish without a card is fine if the AI was heard.
the_cards_came() { # LEDGER-FILE PERSON...
    local who version cards
    for who in "${@:2}"; do
        version=$(cut -d ' ' -f 1 "$work/build-$who") || version=none
        cards=$(cards_of "$1" "$version")
        echo "            the cards of $who's wish: $cards"
        expect "the question about the cards of $who's wish got an answer that can be read" yes "$([[ $cards == [0-9]*" shown, "* ]] && echo yes || echo "$cards")"
        expect "every card of $who's wish could be tried: our own side was not in trouble" yes "$([[ $cards == *not_tried* ]] && echo "$cards" || echo yes)"
    done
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

# The people get the reason that `control` has said. The one in the ledger is compared with it in the end (nothing_was_built_for).
is_stopped() { # PERSON
    look
    expect "all rows are as before the wish that has to be stopped" "$before" "$(rows)" >&2
    expect "the ledger says of $1's wish that it was not built, and it has no build" "not_built null" "$(of_wish "$1" '"\(.state) \(.build)"')" >&2
    why_stopped "$(of_wish "$1" .id)"
}
# At the end, when `control` has stopped: what no page can show. This wish was the last one, so nothing that came after it may be there.
nothing_was_built_for() { # LEDGER-FILE PERSON SPENT
    local version
    version=$(of_wish "$2" .id)
    expect "the ledger says why $2's wish was stopped, at the question if it is okay, and no test world was made after that" \
        "$(why_stopped "$version"), and 0 test worlds" "$(stopped_in "$1" "$version")"
    expect "the last question to the AI was if $2's wish is okay, so nobody asked for a test of it" wish-okay "$(jq -rs '[.[].prompt // empty] | last' "$3")"
}

hear_the_people() { # until they are done
    local line code=0
    while IFS= read -r line <&"$from"; do
        case $line in
        "@ before") before_the_wishes; echo >&"$to" ;;
        "@ ready "*) can_try "${line##* }" >"$work/marks" 2>"$work/checks.said"
            cat "$work/checks.said"
            # They ran in this shell, so they are counted.
            echo "            only the wish has: $(<"$work/marks")"
            [ -z "${WISH:-}" ] || is_ready_to_try
            cat "$work/marks" >&"$to" ;;
        "@ tried "*) is_tried "${line##* }"; echo >&"$to" ;;
        "@ yes "*) said_yes "${line##* }"; echo >&"$to" ;;
        "@ no "*) said_no "${line##* }"; echo >&"$to" ;;
        # Only with STOPPED.
        "@ stopped "*) is_stopped "${line##* }" >"$work/why" 2>"$work/checks.said"
            cat "$work/checks.said"
            cat "$work/why" >&"$to" ;;
        # Only with UPDATE (then-update.sh).
        "@ update") the_update; echo >&"$to" ;;
        "@ saw "*) after_the_update "${line#@ saw }"; echo >&"$to" ;;
        # Only with WISH (one-of-ten.sh).
        "@ opened "*) look; keeps_the_files "${line##* }"; echo >&"$to" ;;
        "@ not-built "*) line=${line#@ not-built }
            is_not_built "${line%% *}" "${line#* }"; echo >&"$to" ;;
        "@ kept "*) line=${line#@ kept }
            is_kept "${line%% *}" "${line#* }"; echo >&"$to" ;;
        # Only with SHARED (then-shared.sh): the moment, a blank, and JSON.
        "@ shared "*) line=${line#@ shared }
            at_shared "${line%% *}" "${line#* }"
            echo >&"$to" ;;
        *) echo "$line" ;;
        esac
    done
    wait "$people" || code=$?
    people=''
    expect "the people in Chromium saw what they had to" 0 "$code"
    [ -z "${UPDATE:-}" ] || the_rules_were_asked
}
