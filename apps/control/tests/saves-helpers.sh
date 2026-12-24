# shellcheck shell=bash
# People who save while an update works, and what the database says about it afterwards. Source it after
# live-helpers.sh, with `work`, RUN and `program` set. `program` writes one line for each save into
# "$work/saves": when it was sent, when the answer came, the text, and what the person heard.

LINE='^[0-9]{13} [0-9]{13} save-(pupil|teacher)-[1-9]-[0-9]+ (saved|nothing|refused|unknown)$'
saved() { cat "$work/saves" 2>/dev/null | grep -c ' saved$' || true; } # 0 while there is no file
has_saved() { [ "$(saved)" -ge "$1" ]; }
some_saves() { soon 120 has_saved $(($(saved) + $1)); } # that many more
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
    awk -F '[ |]' 'NR == FNR { there[$1] = $2; next } $4 == "saved" && there[$3] != 1 { n++ } END { print n + 0 }' \
        "$work/there" "$work/heard" >"$work/lost"
    awk -F '[ |]' 'NR == FNR { there[$1] = $2; next } ($4 == "nothing" || $4 == "refused") && $3 in there { n++ } END { print n + 0 }' \
        "$work/there" "$work/heard" >"$work/wrong"
    expect "$2: each of $(grep -c " saved$" "$work/heard") answered saves is there once" 0 "$(<"$work/lost")"
    expect "$2: none that was given back or refused is there, and none is there twice" "0 0" \
        "$(<"$work/wrong") $(awk -F '|' '$2 > 1' "$work/there" | wc -l)"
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
# Our database machines are the ones with 512 MiB. Ask while there is no test world.
live_database() {
    local one
    for one in $(our_ids machine "$RUN"); do
        vx machine get "$one" --json | jq -r 'select([.. | numbers] | any(. == 536870912)) | .id'
    done
}
