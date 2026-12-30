# shellcheck shell=bash
# One update whose `control` is killed in its own switch. kill-switch-live.sh sources it after saves-helpers.sh, with `work`,
# `bin`, `program`, RUN, PUBLIC and OWNER set. test_kill_switch.py runs it on stand-ins.
#
# The switch is too short to hit by hand. That is why the script holds the live
# database: a trigger (before.sql, after.sql) makes one statement of `control` wait for a lock that the script has. The
# script sees it wait, kills, and lets go. `control` itself is unchanged and knows nothing of it.
#
# While the machine of the database stands still, no SQL runs in it, so nothing can be held there. That kill has its own way:
# the script hears from virtax that the machine stands still, stops `control` first (SIGSTOP), looks, and only then kills it.
LONGEST=${LONGEST:-900} # seconds from "Begin" to the kill, all waits together. test_savers_last.py: people save for longer
LOCK=8800001            # as in the two .sql files
FOLDER=$(dirname "${BASH_SOURCE[0]}")
holder='' answers='' events='' watcher=''
. "$FOLDER/film.sh"

row() { sql "$1" "SELECT concat_ws(' ', (SELECT release FROM release), (SELECT open FROM gate),
    (SELECT count(*) FROM information_schema.columns WHERE table_name = 'messages' AND column_name = 'teacher_only'),
    (SELECT count(*) FROM information_schema.columns WHERE table_name = 'assignments' AND column_name = 'deadline'))"; } # MACHINE
people() { sql "$1" "SELECT person, version FROM access ORDER BY person"; } # MACHINE
of_the_lock() { sql "$1" "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND objid = $LOCK AND $2"; } # MACHINE WHICH
has_the_lock() { [ "$(of_the_lock "$1" granted)" = 1 ]; }        # MACHINE
somebody_waits() { [ "$(of_the_lock "$1" 'NOT granted')" = 1 ]; } # MACHINE

holds() { # before|after MACHINE
    sql "$2" "$(<"$FOLDER/$1.sql")" || die "the trigger could not be made"
    # The lock lasts as long as this session. The name is for lets_go.
    vx machine exec "$2" --no-terminal --timeout "$((LONGEST + 60))s" -- su postgres -c "psql -qc \"SET application_name = 'kill-switch'\" \
        -c \"SELECT pg_advisory_lock($LOCK)\" -c \"SELECT pg_sleep($((LONGEST + 60)))\"" >/dev/null 2>&1 &
    holder=$!
    soon 20 has_the_lock "$2"
}
lets_go() { # MACHINE
    sql "$1" "SELECT count(pg_terminate_backend(pid)) FROM pg_stat_activity WHERE application_name = 'kill-switch'" >/dev/null || die "the lock is still held"
    wait "$holder" || true
    holder=''
}

times_over() { grep -c "the update is over" "$work/control.said" || true; }
is_over() { [ "$(times_over)" -gt "$1" ]; } # TIMES
# The copy for the tests is made from the live database, so the trigger comes only when it is there.
# A list with "no-answer" in it says nothing.
is_copied() { local all; still_works; all=$(live_database) || return 1; [ "$(wc -w <<<"$all")" -gt 1 ]; }
still_works() {
    kill -0 "$control" 2>/dev/null || die "control has ended by itself: $(tail -3 "$work/control.said")"
    ! is_over "$over_before" || die "the update is over, and nothing was held"
}
is_held() { still_works; somebody_waits "$1"; } # MACHINE
left() { echo $((($gives_up_at - $(ms)) / 1000)); }

# Without an AI there may still be a question. The program looks at the pages and says yes, as in golden-2-live.sh.
answers_questions() {
    while [ ! -e "$work/answers.stop" ]; do
        "$program" owner-answers "$PUBLIC" "$OWNER" >>"$work/yes" 2>>"$work/owner.said" || true
        sleep 10
    done
}
stop_answers() {
    [ -n "$answers" ] || return 0
    touch "$work/answers.stop"
    wait "$answers" || true
    answers=''
}

# For both kinds of kill. `over_before` and `gives_up_at` are the caller's.
begins() {
    local begins
    gives_up_at=$(($(ms) + LONGEST * 1000))
    begins=$("$program" owner-begins "$PUBLIC" "$OWNER" release-2 2>>"$work/owner.said") || die "the owner could not begin"
    expect "a test program presses \"Begin\" on the owner's page" "begun: 200 Updates · Wishtree" "$begins"
    # Here and not in the background: there it could take away a stop that was set meanwhile, and would never end.
    rm -f "$work/answers.stop"
    answers_questions &
    answers=$!
}
is_killed() {
    local code=0
    expect "what the script kills is the program control" "$bin/control" "$(readlink "/proc/$control/exe")"
    kills_control
    wait "$control" 2>/dev/null || code=$?
    control=''
    expect "control ended by kill -9" 137 "$code"
}
keeps_the_ledger() { # NAME: one folder for each kill
    mkdir "$work/killed/$1"
    cp "$work"/live.ledger* "$work/killed/$1/"
}

# Afterwards `live` is the database at the kill, and nobody has started `control` again.
begins_and_is_killed() { # before|after "THE STEP" "THE ROW AT THE KILL"
    local at ended over_before gives_up_at
    over_before=$(times_over)
    live=$(live_database)
    begins
    soon "$(left)" is_copied
    holds "$1" "$live"
    soon "$(left)" is_held "$live"
    at=$(ms)
    echo "            THE SCRIPT HOLDS THE DATABASE at the step \"$2\", so that the kill hits it"
    # Everybody who has a page open sends something now, and nobody gets an answer before the kill.
    touch "$work/saves.quick"
    sleep 1
    expect "at the kill, the database has the release, the gate and the columns of this step" "$3" "$(row "$live")"
    is_killed
    # A statement ends after 10 seconds. If this one had, control would have gone on to something else before the kill.
    expect "its statement still waited after the kill" 1 "$(of_the_lock "$live" 'NOT granted')"
    echo "            the database was held for $((ended - at)) ms, until the kill was over"
    keeps_the_ledger "$1"
    expect "the ledger was at this step" "$2: started" "$(python3 "$FOLDER/ledger.py" "$work/killed/$1/live.ledger" step)"
    lets_go "$live"
}

# A kill that came too late says nothing about `control`, so it is not a check that failed, and it is never one that passed.
not_hit() { die "NOT HIT, so this run says nothing about a kill while the database stands still: $*"; }
phase() { vx machine get "$1" --json | jq -er '.phase + " " + .wanted'; } # MACHINE: where it is, and where virtax wants it
is_stopped() {
    [ ! -e "$work/stopped" ] || return 0
    kill -0 "$control" 2>/dev/null || die "control has ended by itself: $(tail -3 "$work/control.said")"
    kill -0 "$watcher" 2>/dev/null || die "nobody hears virtax's events any more: $(tail -n 3 "$work"/events.*)"
    ! is_over "$over_before" || not_hit "the update is over, and nobody heard that the machine stood still"
    return 1
}
listens() { # MACHINE
    mkfifo "$work/events"
    vx cluster events --json >"$work/events" 2>"$work/events.said" &
    events=$!
    python3 "$FOLDER/stops_at_the_pause.py" "$control" "$1" "$work/events.json" "$work/stopped" <"$work/events" &
    watcher=$!
}
stops_listening() {
    kill "$events" 2>/dev/null || true
    wait "$events" 2>/dev/null || true
    wait "$watcher" || die "the program that hears the events failed"
    events='' watcher=''
}
# As begins_and_is_killed, for the steps in which the database stands still.
begins_and_is_killed_in_the_pause() {
    local ended over_before gives_up_at now step
    over_before=$(times_over)
    live=$(live_database)
    [ "$(wc -w <<<"$live")" = 1 ] || die "there is not one live database: $live"
    # From before "Begin", so that nothing can be missed.
    listens "$live"
    begins
    soon "$(left)" is_stopped
    echo "            THE SCRIPT STOPPED control FIRST (SIGSTOP), when virtax said that the machine of the database stands still"
    # As at the other kills. Their saves come as far as our stopped program, and get no answer.
    touch "$work/saves.quick"
    sleep 1
    now=$(phase "$live") || die "virtax does not say where the machine of the database is"
    [ "$now" = "paused paused" ] || not_hit "one second after the stop the machine was \"$now\" (where it is, and where it is wanted)"
    is_killed
    keeps_the_ledger pause
    step=$(python3 "$FOLDER/ledger.py" "$work/killed/pause/live.ledger" step)
    case "$step" in
    "stand still: "* | "take the point: "* | "wait for the point: "*) echo "            the ledger was at \"$step\"" ;;
    *) not_hit "the ledger was at \"$step\"" ;;
    esac
    expect "after the kill the machine of the database still stands still" "paused paused" "$(phase "$live")"
}
# After the next start. virtax's own events say how long the machine stood still, and that it went on once.
heard_of_it() { jq -rs --arg id "$live" '[.[] | select(.what == "machine-phase" and .machine == $id) | .to] | join(" ")' "$work/events.json"; }
went_on() {
    # virtax tells it after it has happened, so the last line may still be on its way. If it hasn't come after these seconds, that is red.
    local end=$(($(ms) + ${LAST_NEWS:-10} * 1000))
    until [[ "$(heard_of_it)" = *running ]] || [ "$(ms)" -ge "$end" ]; do sleep 0.05; done
    stops_listening
    expect "the machine of the database stood still once, and went on" "paused running" "$(heard_of_it)"
    echo "            it stood still for $(jq -rs --arg id "$live" 'def ms: (.time[:19] + "Z" | fromdate) * 1000 + (.time[20:23] | tonumber);
        [.[] | select(.what == "machine-phase" and .machine == $id) | ms] | if length == 2 then .[1] - .[0] else "?" end' "$work/events.json") ms, by virtax's clock"
}

# Nothing restarts `control` by itself, and no picture and no text may say so.
starts_again() {
    waits_for_the_dark
    echo "            THE SCRIPT STARTS control AGAIN"
    start_control
    ready
    ! is_filming || take_hears back "$(ms)"
    took "$since" "control has repaired the switch and is ready"
}

# How many saves the kill took the answer from. One that got its answer after `killed` and before the kill is none of them.
under_way() { awk -v at="$killed" '$1 <= at && $2 >= at && $4 == "unknown" { n++ } END { print n + 0 }' "$work/saves"; }

# After the repair: the row, whether it is another database machine, and what became of every save.
stands() { # TEXT "THE ROW" same|another
    local now which=another n
    now=$(live_database)
    expect "$1: there is one database" 1 "$(wc -w <<<"$now")"
    [ "$now" != "$live" ] || which=same
    expect "$1: the machine of the database, compared with the one at the kill" "$3" "$which"
    expect "$1: the release, the gate and the columns" "$2" "$(row "$now")"
    some_saves 6
    rm -f "$work/saves.quick"
    stop_savers
    n=$(under_way)
    echo "            $n saves were under way at the kill"
    expect "$1: somebody had sent a save that had no answer at the kill" yes "$([ "$n" -gt 0 ] && echo yes)"
    nothing_lost "$now" "$1"
    live=$now
}
