# shellcheck shell=bash
# What live.sh does differently when Cai's return is filmed. Source it before take-hooks.sh, so that its limits are the ones from here.
#
# TAKE_FACTS is an empty folder that the run shares with the take, and nothing else joins the two. A take that gives up or is
# too slow does not end the run: Cai comes back only as the test program then, and the check of the film is red.
#
#   the run writes    run.json  who it is: its address, its owner, whose window is filmed, its mark, its work folder, and the
#                               file with everything that the run says
#                     asleep    all four sleep, and the memory has been read: click
#                     lost, over    as in take-hooks.sh
#   the take writes   ready     the owner and Cai are signed in, and Cai's app is open. From now on his window asks for NOTHING:
#                               each page of his app starts the time of our rule again, and then the run is red
#                     clicked   Cai's page came back whole after the click
#                     filmed    "complete", or why it is not. Its windows are closed. Until then nobody else comes back
#
# The click is not in the place of a check. After it the test program visits as Cai, as in a run without a film.
TAKE_CLICK_SECONDS=${TAKE_CLICK_SECONDS:-180} # the film begins, the tree is loaded, and the page has to come
TAKE_END_SECONDS=${TAKE_END_SECONDS:-120}     # the other three sleep on meanwhile, and our rule removes them 36 minutes after their last visit

home_gets_ready() {
    is_filmed || return 0
    take_hears run.json "$(jq -n --arg public "$PUBLIC" --arg owner "$OWNER" --arg cai "$CAI" --arg mark "$RUN" --arg work "$work" --arg output "${KEPT_OUTPUT:-}" \
        '{public: $public, owner: $owner, cai: $cai, mark: $mark, work: $work, output: $output}')"
    take_waits "$TAKE_READY_SECONDS" "it was ready" take_is_ready || return 0
    echo "            the take is ready"
}
cai_has_clicked() { [ -e "$TAKE_FACTS/clicked" ]; }
pointer_wakes_cai() {
    local wanted
    pointer_can_press || return 0
    take_hears asleep "$(ms)"
    take_waits "$TAKE_CLICK_SECONDS" "Cai's page was there" cai_has_clicked || return 0
    wanted=$(stands_if_awake "$CAI")
    expect "the click in the film has woken Cai's machine and no other, virtax's list" "$wanted" "$(settles "$wanted" stand)"
}
