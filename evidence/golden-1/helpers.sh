# shellcheck shell=bash
# What the live run and its rehearsal share: `control` that answers from its ledger, and the people in their browsers.
# Source it after infra/lib.sh, with HERE, ROOT and `work` (an own folder) set.

control='' people=''
# `timeout` gives each a group of its own, so ctrl+c reaches only the script. A TERM goes through it, and whoever is still
# there so many seconds later is killed with the whole group.

start_program() { # COMMAND...: `golden-1-live` or what stands for it
    mkfifo "$work/ask" "$work/answer"
    timeout -k 60 0 "$@" <"$work/ask" >"$work/answer" 2>"$work/control.said" &
    control=$!
    exec {ask}>"$work/ask" {answer}<"$work/answer"
}
heard=''
hears() { # SECONDS: its next line
    IFS= read -r -t "$1" heard <&"$answer" ||
        die "no line from control: it ended, or needs more than $1 s. Its last words: $(tail -n 3 "$work/control.said")"
}
look() {
    echo ledger >&"$ask"
    hears 60
    printf '%s\n' "$heard" >"$work/ledger.json"
}
# The latest wish of this person, and something of it.
of_wish() { jq -r --arg who "$1" "[.versions[] | select(.author == \$who)] | last | $2" "$work/ledger.json"; } # PERSON FILTER
# Words that only the wish puts on a page: the links and headings in the names of its test, without those that the app has.
marks_of() { # PERSON
    of_wish "$1" '.build.check.names | .links + .headings' | jq -c --slurpfile known "$ROOT/contracts/check/app-names.json" \
        '. - $known[0].links - $known[0].headings | unique'
}

# What the wish's own test said in its last try with the whole change: "true true" if it ran twice and passed. No row keeps
# that, so the builder says it in the log. After trouble of ours it runs again with the same number, so the last two runs count.
own_test() { # PERSON
    sed -n "s/.* a test ran with the change wish=$(of_wish "$1" .id) try_number=\([0-9]*\) own=true steps=[1-9][0-9]* passed=\([a-z]*\)\$/\1 \2/p" \
        "$work/control.said" | awk '$1 != try { try = $1; before = said = "" } { before = said; said = $2 } END { print before (before ? " " : "") said }'
}

# They don't get our end of the program's input, or it would not end with this script. Their browser puts its folder into
# ours, so it goes with it, and its command line shows whose it is.
start_people() { # SECONDS ARGUMENT...: of people.js
    mkfifo "$work/to" "$work/from"
    TMPDIR=$work timeout -k 30 "$1" node "$HERE/people.js" "${@:2}" <"$work/to" >"$work/from" 2>"$work/people.said" {ask}>&- &
    people=$!
    exec {to}>"$work/to" {from}<"$work/from"
}
# At a TERM Playwright closes its browser, and control its connections. Chromium has a group of its own, so if it is still
# there, its command line has to say that it is ours. `killed` tells whether that was needed.
killed=''
stop_both() {
    local pid
    for pid in $people $control; do
        kill -TERM "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    done
    people='' control=''
    if pkill -KILL -f -- "${work:?}"; then
        killed=yes
        say "something of this run was still there after the stop, and was killed"
        sleep 1
    fi
}
