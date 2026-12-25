# shellcheck shell=bash
# What kill-switch-live.sh does differently at its second kill when it is filmed. Source it after take-hooks.sh and kill.sh.
#
# TAKE_FACTS is an empty folder that the run shares with demo/record/kill-take.sh, and nothing else joins the two. A take that
# gives up or is too slow does not end the run: the script kills and starts by itself then, and the check of the film is red.
#
#   the run writes    run.json  who it is: its address, its mark, its work folder, the number of `control`, and the file with
#                               everything that the run says
#                     held      the database is held now: Enter
#                     dead      `control` has ended
#                     back      `control` is ready again
#                     lost, over    as in take-hooks.sh
#   the take writes   ready     the message is there, the kill is typed, and the film runs
#                     dark      the browser shows its own error page
#                     filmed    "complete", or why it is not. Its windows are closed
TAKE_KILL_SECONDS=${TAKE_KILL_SECONDS:-3}  # for Enter. A statement of the database ends after 10 s, and the checks before take some
TAKE_DARK_SECONDS=${TAKE_DARK_SECONDS:-30} # until the browser shows that nobody answers

is_filming() { is_filmed && [ -e "$TAKE_FACTS/ready" ] && [ -z "$take_is_lost" ]; }
kill_gets_ready() {
    is_filmed || return 0
    take_hears run.json "$(jq -n --arg public "$PUBLIC" --arg mark "$RUN" --arg work "$work" --arg control "$control" --arg output "${KEPT_OUTPUT:-}" \
        '{public: $public, mark: $mark, work: $work, control: $control, output: $output}')"
    take_waits "$TAKE_READY_SECONDS" "it was ready" take_is_ready || return 0
    echo "            the take is ready, and the film runs"
}
is_dead() { ! kill -0 "$control" 2>/dev/null; }
# From the terminal in the film, or by this script. `killed` is always from before the kill, because a save that is under way
# ends in the same moment as `control`. `ended` is when this script knows that it is over.
kills_control() {
    killed=$(ms)
    if is_filming; then
        take_hears held "$killed"
        if take_waits "$TAKE_KILL_SECONDS" "Enter came" is_dead; then
            ended=$(ms)
            take_hears dead "$ended"
            echo "            the kill came from the terminal in the film"
            return 0
        fi
        is_dead || killed=$(ms)
    fi
    is_dead || kill -9 "$control"
    ended=$(ms)
}
is_dark() { [ -e "$TAKE_FACTS/dark" ]; }
waits_for_the_dark() { ! is_filming || take_waits "$TAKE_DARK_SECONDS" "the browser showed its error page" is_dark || true; }
