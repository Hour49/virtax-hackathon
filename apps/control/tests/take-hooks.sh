# shellcheck shell=bash
# What golden-2-live.sh does differently when its run is filmed. Source it after live-helpers.sh.
#
# TAKE_FACTS is an empty folder that the run shares with demo/record/update-take.sh, and nothing else joins the two:
# if the stage runs out of memory or falls over, the run is not touched. Without TAKE_FACTS nothing here does anything.
#
#   the run writes    run.json  who it is: its address, its owner, whose windows are filmed, and its work folder
#                     begin     now the owner may press "Begin". People save already, and only for about a minute
#                     asks      the wishes of the questions that are open. Every check of them is over
#                     switched  the update is done
#                     over      the run has ended, with this exit code
#   the take writes   ready     everybody is signed in, and the film runs
#                     filmed    "complete", or why it is not. Its windows are closed
#
# The pointer presses only what the test program has opened and checked just before, as in a run that is not filmed,
# and then the ledger has to have the owner's own yes.
TAKE_READY_SECONDS=${TAKE_READY_SECONDS:-900} # five browsers sign in
TAKE_PRESS_SECONDS=${TAKE_PRESS_SECONDS:-60}  # "Begin". The people who save before it last a little longer
TAKE_YES_SECONDS=${TAKE_YES_SECONDS:-600}     # it loads the four windows again, and presses the answers
TAKE_END_SECONDS=${TAKE_END_SECONDS:-600}     # "Open again" in each window, and the end of the film

is_filmed() { [ -n "${TAKE_FACTS:-}" ]; }
take_hears() { ! is_filmed || { echo "$2" >"$TAKE_FACTS/$1.tmp" && mv "$TAKE_FACTS/$1.tmp" "$TAKE_FACTS/$1"; }; } # NAME TEXT
take_has_ended() { [ -e "$TAKE_FACTS/filmed" ]; }

take_folder_is_empty() {
    is_filmed || return 0
    [[ $TAKE_FACTS = /* ]] || die "TAKE_FACTS has to be a full path, not $TAKE_FACTS"
    [ -d "$TAKE_FACTS" ] || die "TAKE_FACTS is not a folder: $TAKE_FACTS"
    [ -z "$(ls -A "$TAKE_FACTS")" ] || die "TAKE_FACTS is not empty, so it can have signs of another run: $TAKE_FACTS"
}

# take_waits SECONDS WHAT COMMAND...: until the command says yes. It ends the run when the take has given up.
take_waits() {
    local seconds=$1 what=$2 end
    end=$(($(ms) + $1 * 1000))
    shift 2
    until "$@"; do
        ! take_has_ended || die "the take has ended before $what: $(<"$TAKE_FACTS/filmed")"
        [ "$(ms)" -lt "$end" ] || die "the take is too slow, not within $seconds seconds: $what"
        sleep 0.2
    done
}
take_is_ready() { [ -e "$TAKE_FACTS/ready" ]; }
take_gets_ready() {
    is_filmed || return 0
    take_hears run.json "$(jq -n --arg public "$PUBLIC" --arg owner "$OWNER" --arg mark "$RUN" --arg work "$work" '{public: $public, owner: $owner,
        release: "release-2", mark: $mark, work: $work, people: [
            {person: "pupil-3", name: "Élia Vânt, pupil", says: "“…tell me how many of my tasks I have handed in.”"},
            {person: "teacher-1", name: "Mira Lumen, teacher", says: "“Show me who has missed two deadlines in a row.”"},
            {person: "parent-2", name: "Cai Vânt, parent", says: "“Show me one page with everything for this week.”"},
            {person: "teacher-2", name: "Toma Brin, teacher", says: "asked for nothing"}]}')"
    take_waits "$TAKE_READY_SECONDS" "it was ready" take_is_ready
    echo "            the take is ready, and the film runs"
}

an_update_is_open() { desk stands; [[ $heard != *" nothing" ]]; }
# The pointer types the release and presses "Begin".
pointer_begins() {
    take_hears begin "$(ms)"
    take_waits "$TAKE_PRESS_SECONDS" 'the owner pressed "Begin"' an_update_is_open
    desk found
    expect "the owner has pressed \"Begin\" on their page, with the pointer of the take, and typed" release-2 "$(jq -r .to <<<"$heard")"
}
nobody_is_asked() { switching=$(ms); desk stands; [[ $heard != *" asks-the-owner "* ]]; }
# The pointer says yes to each of these. `switching` is when we last saw that a question was open.
pointer_says_yes() { # WISH...
    local wish
    take_hears asks "$*"
    take_waits "$TAKE_YES_SECONDS" "the owner said yes to $*" nobody_is_asked
    desk found
    for wish in "$@"; do
        expect "the owner has said yes on their page, with the pointer of the take: $wish" "$OWNER true" \
            "$(jq -r --arg wish "$wish" '.versions[$wish].tries.last | objects | .built.owner | "\(.by) \(.is_fine)"' <<<"$heard")"
    done
}

# A film that is not complete is red. The other checks of the run still count, so it goes on.
take_is_over() {
    is_filmed || return 0
    (soon "$TAKE_END_SECONDS" take_has_ended) || true
    expect "the film of this run" complete "$(cat "$TAKE_FACTS/filmed" 2>/dev/null || echo "no word from it")"
}
