# shellcheck shell=bash
# People who save while an update works, and what the database says about it afterwards. Source it after
# live-helpers.sh, with `work`, RUN and `program` set. `program` writes one line for each save into
# "$work/saves": when it was sent, when the answer came, the text, and what the person heard.

LINE='^[0-9]{13} [0-9]{13} save-(pupil|teacher)-[1-9]-[0-9]+ (saved|nothing|refused|unknown)$'
saved() { cat "$work/saves" 2>/dev/null | grep -c ' saved$' || true; } # 0 while there is no file
has_saved() { [ "$(saved)" -ge "$1" ]; }
some_saves() { soon 120 has_saved $(($(saved) + $1)); } # that many more
# With the program of golden path 2, which has these arguments.
save_with() { # PAUSE FROM TO AT_ONCE PERSON...
    rm -f "$work/saves.stop"
    "$program" saves "$PUBLIC" "$work/saves" "$@" 2>>"$work/savers.said" &
    savers=$!
}
# One after the other, so far apart that they last this long. test_savers_last.py works it out for each group of golden-2-live.sh.
save_for() { save_with "$(($1 * 60000 / (($3 - $2 + 1) * ($# - 3)) + 1))" "$2" "$3" 1 "${@:4}"; } # MINUTES FROM TO PERSON...
stop_savers() {
    touch "$work/saves.stop"
    wait "$savers" || die "the people who save ended too early, or got no whole page after their last save: $(tail -3 "$work/savers.said")"
    savers=''
}
# The longest time that one person waited for an answer to a save since then, and how it went.
longest() { awk -v since="$1" '$2 >= since { t = $2 - $1; if (t > most) most = t; n[$4]++ }
    END { printf "%d ms at most, saved %d, given back %d, refused %d, unknown %d", most, n["saved"], n["nothing"], n["refused"], n["unknown"] }' "$work/saves"; } # SINCE
# The same as two numbers for a check: the longest wait, and how many saves ended in anything but "saved".
waited() { awk -v since="$1" '$2 >= since && $2 - $1 > most { most = $2 - $1 } END { print most + 0 }' "$work/saves"; } # SINCE
not_saved() { awk -v since="$1" '$2 >= since && $4 != "saved" { n++ } END { print n + 0 }' "$work/saves"; }              # SINCE
# Every save in the database, and how often.
in_database() { sql "$1" "SELECT text, count(*) FROM messages WHERE text LIKE 'save-%' GROUP BY text" | sort; } # MACHINE
nothing_lost() { # MACHINE TEXT
    # The people go on, so what they heard comes first.
    cp "$work/saves" "$work/heard"
    expect "$2: every line of the people can be read" 0 "$(grep -cvE "$LINE" "$work/heard" || true)"
    in_database "$1" >"$work/there"
    # Not `NR == FNR` for the first file: without a single save in the database, that is true for the second one.
    awk -F '[ |]' 'rows { there[$1] = $2; next } $4 == "saved" { all++; if (there[$3] != 1) n++ } END { print all ? n + 0 : "no answered save" }' \
        rows=1 "$work/there" rows=0 "$work/heard" >"$work/lost"
    awk -F '[ |]' 'rows { there[$1] = $2; next } ($4 == "nothing" || $4 == "refused") && $3 in there { n++ } END { print n + 0 }' \
        rows=1 "$work/there" rows=0 "$work/heard" >"$work/wrong"
    expect "$2: each of $(grep -c " saved$" "$work/heard") answered saves is there once" 0 "$(<"$work/lost")"
    expect "$2: none that was given back or refused is there, and none is there twice" "0 0" \
        "$(<"$work/wrong") $(awk -F '|' '$2 > 1' "$work/there" | wc -l)"
}
# Nothing lost at the end doesn't mean that nobody saw it lost before (spec 09, "One history, one checker"). Ask only
# when nobody writes into `saves` and `looks` any more.
nobody_saw_it_lost() {
    local code=0
    python3 "$ROOT/evidence/history/check.py" "$work/saves" "$work/looks" >"$work/history" 2>&1 || code=$?
    sed 's/^/            /' "$work/history"
    expect "nobody saw an answered save missing, or the old release after the new one (1: somebody did, 2: it proves nothing)" 0 "$code"
}
# The data service refuses a person who sends too much in a day (spec 02, "Long lists"). That would look like a
# save that an update refused, so nobody may get there. It counts whatever they ever sent.
nobody_sent_too_much() { # MACHINE
    local most size count sent
    read -r most size <<<"$("$program" limits)"
    IFS='|' read -r count sent <<<"$(sql "$1" 'SELECT max(count), max(size) FROM (
        SELECT count(*), sum(octet_length(text)) AS size FROM messages GROUP BY \"from\") AS each_sender')"
    echo "            one person sent $count messages at most ($most are allowed), and $sent bytes ($size)"
    expect "no save was refused because somebody had sent too much" yes \
        "$([ "$count" -gt 0 ] && [ "$count" -lt "$most" ] && [ "$sent" -lt "$size" ] && echo yes)"
}
address() { vx machine get "$1" --json | jq -er '[.shape.devices[] | select(.kind == "net") | .address][0] // error("no address")'; }
# Our database machines are the ones with 512 MiB. Ask while there is no test world. A machine that virtax says nothing
# about could be one, so then this says "no-answer" and fails. One that went away since the list is none any more.
live_database() {
    local all left one got its
    all=$(our_ids machine "$RUN") || { echo no-answer; return 1; }
    for one in $all; do
        if got=$(vx machine get "$one" --json) && its=$(jq -rs 'if length == 1 and .[0].id then .[0] else error("not a machine") end
            | select([.. | numbers] | any(. == 536870912)) | .id' <<<"$got"); then
            [ -z "$its" ] || echo "$its"
        elif ! left=$(our_ids machine "$RUN") || grep -qxF "$one" <<<"$left"; then
            say "virtax says nothing about the machine $one"
            echo no-answer
            return 1
        fi
    done
}
