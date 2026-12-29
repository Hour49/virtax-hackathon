# shellcheck shell=bash
# The second half of golden path 1: the owner updates the app while somebody has the wish that they just made, and then
# that person opens the app again. live.sh with UPDATE=yes and the rehearsal (apps/control/tests/whole-wish.sh update) source
# it after behind.sh. people.js says when: "@ update", and afterwards "@ saw" with what everybody saw.
#
# The end is open. The wish can come along by itself or be rebuilt, its person can keep the old version or get the main app,
# and the update can stop. `the_case` says which one it was, and the six rules are asked in each. An update that did not begin or did not end
# breaks rule 6: that is no result. test_then_update.py has a world for each case, and for each rule worlds that break only that one.
#
# It needs `updater` (the example golden-2-live), and PUBLIC, OWNER, WORDS and `database` as in live.sh.

WISHER=${WISHER:-parent-1}
case $WISHER in # everybody else who has a browser here and opens the app after the update
teacher-1) OTHERS=pupil-3 ;; # nobody says no then (people.js)
*) OTHERS='parent-2 pupil-3 teacher-1' ;;
esac
LONGEST=${LONGEST:-45} # minutes for the update. One with four wishes took 6 to 13
# Written down before the first run on virtax. No check depends on it. The first one is from before the rehearsal, which showed that it can't be.
FIRST_GUESS='by itself'
GUESS='rebuilt by the AI'
what_we_knew() {
    if [ "$WISHER" = teacher-1 ]; then
        echo "            We chose the sentence ourselves, and we know what release 2 does to it: it has renamed the field that this wish reads. In the"
        echo "            earlier update runs with this sentence (evidence/golden-2) git moved the wish, its page was an error, and the AI wrote it again."
        if [ "${STORED:-}" = yes ]; then echo "            This is the rehearsal: the answers of the AI are stored ones, and virtax is a fake."
        else echo "            The version of this run is written anew by the AI."; fi
        echo "            The owner is a program. If a page looks different, it opens the question and says yes. The people are programs too."
        echo "            Our guess: $GUESS."
        return
    fi
    echo "            We chose the sentence ourselves, and we knew release 2 when we chose it. The wish's own test does not use the"
    echo "            label \"Deadline\", which release 2 has renamed. But the page of the wish shows it, and reads the field behind it."
    echo "            A rehearsal without virtax came before the first run, with a stored version of the same wish. Git moved that"
    echo "            version without a conflict, and its page was an error: release 2 calls the field due_at, and not deadline."
    if [ "${STORED:-}" = yes ]; then
        echo "            This is the rehearsal: the answers of the AI are stored ones, and virtax is a fake."
    else
        echo "            The version of this run is written anew by the AI."
    fi
    echo "            The owner is a program. If a page looks different, it opens the question and says yes. The people are programs too."
    echo "            Our first guess, before the rehearsal: $FIRST_GUESS. Our guess before the first run on virtax: $GUESS."
}

# --- what the ledger says about the update
of_update() { jq -r ".updates | last // {} | $1" "$work/ledger.json"; }                          # FILTER
standing() { jq -r .standing "$work/ledger.json" | sed 's/, at: .*//'; }
version_now() { sql "$database" "SELECT version FROM access WHERE person = '$1'"; }              # PERSON
release_now() { sql "$database" 'SELECT release FROM release'; }
# A line for everybody who has or tries a version: with a machine for another right than these nobody can do anything.
rights() { sql "$database" "SELECT concat_ws(' ', person, version, epoch, coalesce(trial_version, '-'), coalesce(trial_epoch, 0)) FROM access WHERE version <> 'main' OR trial_version IS NOT NULL"; }

# Where the person is now, compared with the row of the update. `wished` is the version that they had before it.
the_case() { # VERSION
    jq -r --arg before "$wished" --arg now "$1" '(.updates | last) as $update | if $update == null then "the update did not begin"
        elif $update.state == "stopped" then "the update stopped"
        elif $update.state != "done" then "the update did not get to its end"
        else ($update.versions[$before].tries.last | if type == "object" then .built else null end) as $new
            | if $new.version == $now then {carried_over: "by itself", rebuilt: "rebuilt by the AI"}[$new.how // ""] // "nobody knows how"
              elif $now == $before then "the old version is kept" elif $now == "main" then "the main app" else "nobody knows" end end' "$work/ledger.json"
}
# Why nobody goes to the new build, from the results of its tests.
why_not() { # WORDS for: did not work, looks different, not sure, built on another one
    of_update ".versions[\"$wished\"]" | jq -r --args '($ARGS.positional) as [$failed, $different, $unsure, $other]
        | if . == null then $unsure elif .tries == null then $other
          elif .tries.last == "not_usable" then $failed elif .tries.last == "running" then $unsure
          else .tries.last.built | if [.found[], .records_of[]] | any(. == "failed") then $failed
              elif .found.comparison == "looks_different" and .owner.is_fine != true then $different else $unsure end end' "$@"
}
# What our bar has to say then. It is written here once more, so that a wrong sentence of the product can't agree with itself.
true_words() { # CASE
    local other='it is built on another version that could not come along'
    case $1 in
    'by itself' | 'rebuilt by the AI' | 'nobody knows how') echo 'The app was updated, and your version came along.' ;;
    'the old version is kept') echo "The app was updated. You keep your old version for now, because $(why_not 'the new one did not work in our tests' \
        'a page of the new one looks different' 'we could not test the new one completely' "$other")." ;;
    'the main app') echo "The app was updated, and your version could not come along, because $(why_not 'it did not work in our tests' \
        'a page of it looks different now' 'we could not test it completely' "$other"). This is the normal app. Your wish and everything you saved are kept." ;;
    'nobody knows') echo 'nobody knows what is true' ;;
    esac # without a switch: nothing at all
}

# --- the update
with_updater() { local program=$updater; "$@"; } # FUNCTION ARGUMENT...
the_update() {
    local begun end said='' now quick='' slow='' unheard=0
    wished=$(version_now "$WISHER")
    before_update=$(others "$WISHER")
    look
    machines_before=$(jq -c '[.machines[].id]' "$work/ledger.json")
    what_we_knew
    echo "            $WISHER has version $wished. Machines, disks, networks, points: $(things "$RUN")"
    # Three groups: many saves for the copy, one a minute for the tests, and many for the switch. test_then_update.py works out how
    # long each lasts. Nobody of them makes a wish or opens the app in a browser after the update, and nobody uses a number twice.
    with_updater save_with 3000 1 25 2 pupil-2 pupil-4 pupil-6 teacher-2
    some_saves 4
    begun=$(ms) end=$(($(ms) + LONGEST * 60 * 1000))
    expect "the owner presses \"Begin\" on their page" "begun: 200 Updates · Wishtree" \
        "$("$updater" owner-begins "$PUBLIC" "$OWNER" release-2 2>>"$work/owner.said" || echo "the owner could not begin")"
    while :; do
        look
        now="$(of_update '.state // "none"') $(standing)"
        if [ "$now" != "$said" ]; then took "$begun" "$now"; said=$now; fi
        case $now in none* | planned*) ;; *) if [ -z "$slow$quick" ]; then
            slow=yes
            some_saves 4
            stop_savers
            with_updater save_for "$LONGEST" 1 45 pupil-5
        fi ;; esac
        case $now in versions_tested* | ready* | switching* | done*) if [ -z "$quick" ]; then
            quick=yes
            stop_savers
            with_updater save_with 1500 26 47 2 pupil-2 pupil-4 pupil-6 teacher-2
        fi ;; esac
        case $now in
        *' WaitsForOwner'*) if "$updater" owner-answers "$PUBLIC" "$OWNER" 2>>"$work/owner.said" | sed 's/^/            the owner: /'; then unheard=0
            else
                unheard=$((unheard + 1))
                echo "            the owner could not answer: $(tail -n 1 "$work/owner.said")"
                [ "$unheard" -lt 5 ] || break
            fi ;;
        *' Over '*) break ;;
        'none '*) [ "$(ms)" -lt $((begun + 60000)) ] || break ;; # it did not begin
        esac
        # The rules are asked all the same, and rule 6 is red. What the update waits for stands above.
        if [ "$(ms)" -ge "$end" ]; then echo "            it is not over after $LONGEST minutes"; break; fi
        sleep 1
    done
    echo "            a save during all of this waited $(longest "$begun")"
    some_saves 4
    stop_savers
}

# --- the rules, after the update. `saw.json` has a line for each person with a browser (people.js)
release_of_the_end() { if [ "$(of_update .state)" = "done" ]; then echo release-2; else echo release-1; fi; }
# With the menu that they saw: only release 2 has "Upcoming work" in it.
SAW='\(.label // .error), the menu of release-\(if .upcoming then 2 else 1 end)'
of_person() { jq -r --arg who "$1" "[.[] | select(.who == \$who)] | last // {} | $2" "$work/saw.json"; } # PERSON FILTER
nobody_else_has_changed() {
    local who release
    release=$(release_of_the_end)
    expect "rule 1: everybody else has the version that they had before the update" "${before_update:-somebody}" "$(others "$WISHER")"
    for who in $OTHERS; do
        expect "rule 1: $who opens the normal app, without a trace of the wish" "The normal app, the menu of $release, and of the wish: []" \
            "$(of_person "$who" "\"$SAW, and of the wish: \\(.seen)\"")"
    done
}
no_save_is_lost() {
    nothing_lost "$database" "rule 2: after the update"
    with_updater nobody_sent_too_much "$database"
}
they_have_an_app_that_works() { # CASE
    local release what
    release=$(release_of_the_end)
    case $1 in
    'the old version is kept') release=release-1 ;;
    # The label is the same for each version of a wish, so it can't tell.
    'the update '*) expect "rule 3: without a switch $WISHER is on the version from before" "$wished" "$(version_now "$WISHER")" ;;
    esac
    case $1 in
    'the main app')
        expect "rule 3: $WISHER has the main app, and it opens" "The normal app, the menu of $release, and of the wish: []" \
            "$(of_person "$WISHER" "\"$SAW, and of the wish: \\(.seen)\"")" ;;
    'nobody knows') expect "rule 3: $WISHER has a version that we know" yes "no: $(version_now "$WISHER")" ;;
    *)
        expect "rule 3: $WISHER opens their version, with all that was in the trial" "Your version: $WORDS, the menu of $release, with the whole wish: true" \
            "$(of_person "$WISHER" "\"$SAW, with the whole wish: \\(.seen == .tried and (.tried | length) > 0)\"")"
        what='it has the task that was set a moment ago, and not the one that is handed in'
        [ "$WISHER" != teacher-1 ] || what='it names everybody who has missed two deadlines, and not who handed in both tasks'
        expect "rule 3: $what" "true false" "$(of_person "$WISHER" '"\(.open) \(.handed_in)"')" ;;
    esac
}
# The ledger is one side and virtax the other. A point belongs to the release that is live (its app and its school) or to a
# version that has a build.
ledger_says() { jq -r '[(.machines | length)] | .[1] = .[0] | .[2] = .[0] | join(" ")' "$work/ledger.json"; }
points_wanted() { jq '2 + ([.versions[] | select(.build != null)] | length)' "$work/ledger.json"; }
# The one version that has a build: the new one if the person got it, and else the one from before. That one stays also when
# they are on the main app, because they can go back to it (spec 05, "When it is over").
build_wanted() { # CASE
    case $1 in 'by itself' | 'rebuilt by the AI' | 'nobody knows how') version_now "$WISHER" ;; *) echo "$wished" ;; esac
}
# Whatever is there and is not in this list: one database, one main app of the live release, one machine for each right to a
# version, and one build. Without a switch, a machine from before the update may still be there: the one of the trial goes when it
# was idle for a while.
is_strange() { # CASE
    local rights build
    rights=$(rights) && build=$(build_wanted "$1") || { echo "the live database does not say who has what"; return; }
    jq -r --argjson before "${machines_before:-[]}" --arg rights "$rights" --arg build "$build" --arg release "$(release_of_the_end)" '
        ($rights | split("\n") | map(split(" ") | select(length == 5)
            | [.[0], .[1], (.[2] | tonumber)], [.[0], .[3], (.[4] | tonumber)])) as $may
        | ([.machines[] | select(.world == "live")] | group_by(.purpose)) as $live
        | [(.machines[] | select(.world != "live") | "a machine of a test: \(.id)"),
            ([$live[] | select(.[0].purpose == "database")] | if length == 1 and (.[0] | length) == 1 then empty else "not one database" end),
            ([$live[] | select(.[0].purpose == {app: {kind: "everyone", release: $release}})]
                | if length == 1 and (.[0] | length) == 1 then empty else "not one main app of \($release)" end),
            ($live[] | .[0].purpose as $for | select($for != "database" and $for != {app: {kind: "everyone", release: $release}})
                | if (($for | objects | .app | objects | .kind) // "") == "private" and ([$for.app | .person, .version, .epoch] | IN($may[]))
                    then .[1:] else . end
                | .[] | select($release == "release-2" or (.id | IN($before[]) | not)) | "a machine that nobody needs: \(.id), \(.purpose | tojson)"),
            ([.versions[] | select(.build != null) | .id] | if . == [$build] then empty else "builds of \(.), and wanted only \($build)" end),
            (.operations[] | "an open operation: \(.kind // .id)")] | join(", ")' "$work/ledger.json"
}
counts() { echo "$(ledger_says) $(points_wanted)"; }
is_clean() { look; [ -z "$(is_strange "$1")" ] && [ "$(things "$RUN")" = "$(counts)" ]; }
nothing_is_left() { # CASE
    # The regular work comes every minute, and the last of it can need a second round.
    (soon "${CLEANS:-200}" is_clean "$1") 2>/dev/null || true
    look
    expect "rule 4: the ledger has nothing that should be gone, and all that should be there" "" "$(is_strange "$1")"
    expect "rule 4: virtax has the machines, disks and networks of the ledger, and the points that somebody needs" "$(counts)" "$(things "$RUN")"
    expect "rule 4: there is one database" 1 "$(wc -w <<<"$(live_database)")"
}
the_page_says_the_truth() { # CASE
    local release who
    release=$(release_of_the_end)
    expect "rule 5: the release that is live is the one that the ledger names" "$release" "$(release_now)"
    expect "rule 5: our bar tells $WISHER what happened, and why" "$(true_words "$1")" "$(of_person "$WISHER" '.bar // .error // "no answer"')"
    # They hear once that there is a newer app, and the teacher has opened it before this look.
    for who in $OTHERS; do
        expect "rule 5: our bar tells $who nothing of a version" yes "$(of_person "$who" '.bar // ""' | jq -Rr --arg release "$release" \
            'if . == "" or (. == "The app was updated." and $release == "release-2") then "yes" else . end')"
    done
}
it_has_ended() {
    expect "rule 6: the update has ended and is cleared up, and one that was stopped says why" yes "$(of_update 'if (.state == "done"
        or (.state == "stopped" and (.why_stopped // "") != "")) and .cleared_up == true then "yes" else "\(.state // "none"), \(.why_stopped), cleared up: \(.cleared_up)" end')"
}
became='' # what became of the wish. Empty: nobody has asked the rules
after_the_update() { # JSON
    local case
    echo "$1" >"$work/saw.json"
    # A switch that went back has made another one.
    database=$(live_database | head -n 1) || true
    look
    case=$(the_case "$(version_now "$WISHER")")
    echo "== what became of the wish: $case"
    case $case in
    "$GUESS") echo "            Our guess was right." ;;
    *) echo "            Our guess was wrong: we had said $GUESS." ;;
    esac
    echo "            the update: $(of_update '"\(.state // "none"), \(.why_stopped // "nobody stopped it")"'), cleared up: $(of_update '.cleared_up // false')"
    echo "            the wish in it: $(of_update ".versions[\"$wished\"]" | jq -c 'if . == null then . else {tries, old_version, last_failure} end')"
    echo "            our bar says: $(of_person "$WISHER" '.bar // .error')"
    nobody_else_has_changed
    no_save_is_lost
    they_have_an_app_that_works "$case"
    nothing_is_left "$case"
    the_page_says_the_truth "$case"
    it_has_ended
    became=$case
}
the_rules_were_asked() { expect "rule 6: somebody opened the app after the update, and all rules were asked" yes "${became:+yes}"; }

# What was counted, for whoever wants to count it again, also when the run broke off.
keep_the_raw() { # PATH: its beginning
    local one
    for one in saves:saves.txt there:saves-in-the-database.txt saw.json:saw.json ledger.json:ledger.json; do
        [ ! -e "$work/${one%:*}" ] || cp "$work/${one%:*}" "$1-${one#*:}" || return 1
    done
}
