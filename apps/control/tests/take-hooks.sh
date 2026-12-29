# shellcheck shell=bash
# What golden-2-live.sh does differently when its run is filmed. Source it after live-helpers.sh.
#
# TAKE_FACTS is an empty folder that the run shares with demo/record/update-take.sh, and nothing else joins the two.
# A take that gives up or is too slow does not end the run: the test program presses then, as in a run without a film,
# and the check of the film is red. Without TAKE_FACTS nothing here does anything.
#
#   the run writes    run.json  who it is: its address, its owner, whose windows are filmed, and its work folder. `opens` is
#                               the entry of a wish in the menu of the app: it is pressed after the switch
#                     begin     now the owner may press "Begin". People save already, and only for about a minute
#                     asks      the wishes of the questions that are open. Every check of them is over
#                     switched  the update is done, and who keeps their old version ("unknown": the database did not say)
#                     lost      the test program presses from now on, so the pointer must not
#                     over      the run has ended, with this exit code
#   the take writes   ready     everybody is signed in, and the film runs
#                     filmed    "complete", or why it is not. Its windows are closed
#
# The pointer presses only what the test program has opened and checked just before, as in a run that is not filmed,
# and then the ledger has to have the owner's own yes.
TAKE_READY_SECONDS=${TAKE_READY_SECONDS:-900} # five browsers sign in
TAKE_PRESS_SECONDS=${TAKE_PRESS_SECONDS:-30}  # "Begin". The people who save before it last 75 s in all
TAKE_YES_SECONDS=${TAKE_YES_SECONDS:-600}     # it loads the four windows again, and presses the answers
TAKE_END_SECONDS=${TAKE_END_SECONDS:-600}     # "Open again" in each window, and the end of the film

take_is_lost=''
is_filmed() { [ -n "${TAKE_FACTS:-}" ]; }
take_hears() { ! is_filmed || { echo "$2" >"$TAKE_FACTS/$1.tmp" && mv "$TAKE_FACTS/$1.tmp" "$TAKE_FACTS/$1"; }; } # NAME TEXT
take_has_ended() { [ -e "$TAKE_FACTS/filmed" ]; }

take_folder_is_empty() {
    is_filmed || return 0
    [[ $TAKE_FACTS = /* ]] || die "TAKE_FACTS has to be a full path, not $TAKE_FACTS"
    [ -d "$TAKE_FACTS" ] || die "TAKE_FACTS is not a folder: $TAKE_FACTS"
    [ -z "$(ls -A "$TAKE_FACTS")" ] || die "TAKE_FACTS is not empty, so it can have signs of another run: $TAKE_FACTS"
}

pointer_can_press() { is_filmed && [ -z "$take_is_lost" ]; }

# take_waits SECONDS WHAT COMMAND...: until the command says yes. If the take gives up or is too slow, it is lost.
take_waits() {
    local seconds=$1 what=$2 end why
    end=$(($(ms) + $1 * 1000))
    shift 2
    until "$@"; do
        if take_has_ended; then why="the take has ended before $what: $(<"$TAKE_FACTS/filmed")"
        elif [ "$(ms)" -ge "$end" ]; then why="the take is too slow, not within $seconds seconds: $what"
        else sleep 0.2; continue; fi
        take_is_lost=yes
        take_hears lost "$why"
        # A press that was on its way counts.
        sleep 1
        ! "$@" || return 0
        echo "            $why. The test program presses from now on"
        return 1
    done
}
take_is_ready() { [ -e "$TAKE_FACTS/ready" ]; }
take_gets_ready() {
    is_filmed || return 0
    take_hears run.json "$(jq -n --arg public "$PUBLIC" --arg owner "$OWNER" --arg mark "$RUN" --arg work "$work" '{public: $public, owner: $owner,
        release: "release-2", mark: $mark, work: $work, people: [
            {person: "pupil-3", name: "Élia Vânt, pupil", says: "“…tell me how many of my tasks I have handed in.”"},
            {person: "teacher-1", name: "Mira Lumen, teacher", says: "“Show me who has missed two deadlines in a row.”", opens: "Missed deadlines"},
            {person: "parent-2", name: "Cai Vânt, parent", says: "“Show me one page with everything for this week.”", opens: "This week"},
            {person: "teacher-2", name: "Toma Brin, teacher", says: "asked for nothing"}]}')"
    take_waits "$TAKE_READY_SECONDS" "it was ready" take_is_ready || return 0
    echo "            the take is ready, and the film runs"
}

an_update_is_open() { desk stands; [[ $heard != *" nothing" ]]; }
# The pointer types the release and presses "Begin". 1: it did not, and somebody else has to.
pointer_begins() {
    pointer_can_press || return 1
    take_hears begin "$(ms)"
    take_waits "$TAKE_PRESS_SECONDS" 'the owner pressed "Begin"' an_update_is_open || return 1
    desk found
    expect "the owner has pressed \"Begin\" on their page, with the pointer of the take, and typed" release-2 "$(jq -r .to <<<"$heard")"
}
# The owner's answer about this wish, as the ledger has it: PERSON true. "null null": there is none.
answer_about() { jq -r --arg wish "$1" '.versions[$wish].tries.last | objects | .built.owner | "\(.by) \(.is_fine)"' <<<"$heard"; } # WISH
# After the first yes the update works for a moment and asks nobody, and then it asks the rest again. So only the ledger
# can say that it is over: with an answer about each.
each_has_an_answer() { # WISH...
    local wish asked=yes before
    before=$(ms)
    desk stands
    for wish in "$@"; do [[ " ${heard#*asks-the-owner} " == *" $wish "* ]] || asked=''; done
    if [[ $heard == *" asks-the-owner "* ]] && [ -n "$asked" ]; then switching=$before; return 1; fi
    desk found
    for wish in "$@"; do
        case "$(answer_about "$wish")" in "null null" | '') switching=$before; return 1 ;; esac
    done
}
# The pointer says yes to each of these. 1: not to all, and somebody else has to. `switching` is from just before the
# last look that found an answer missing.
pointer_says_yes() { # WISH...
    local wish
    take_hears asks "$*"
    take_waits "$TAKE_YES_SECONDS" "the owner said yes to $*" each_has_an_answer "$@" || return 1
    desk found
    for wish in "$@"; do
        expect "the owner has said yes on their page, with the pointer of the take: $wish" "$OWNER true" "$(answer_about "$wish")"
    done
}

# The film has to show the new release to whoever moved, and the old one to whoever keeps their version.
take_hears_the_switch() {
    is_filmed || return 0
    local one version database keep=''
    database=$(live_database) || database=''
    for one in pupil-3:handed-in teacher-1:missed-deadlines parent-2:this-week; do
        version=$(sql "$database" "SELECT version FROM access WHERE person = '${one%%:*}'") || version=''
        if [ -z "$version" ]; then keep=unknown; break; fi
        [ "$version" != "${one#*:}" ] || keep+="${one%%:*} "
    done
    take_hears switched "$keep"
}

# A film that is not complete is red. The other checks of the run still count, so it goes on. A take that was given up is red
# whatever it says: nobody has checked what its pointer did after that.
take_is_over() {
    is_filmed || return 0
    (soon "$TAKE_END_SECONDS" take_has_ended) || true
    expect "the film of this run" complete "${take_is_lost:+the run went on without it. It says: }$(cat "$TAKE_FACTS/filmed" 2>/dev/null || echo "no word from it")"
}
