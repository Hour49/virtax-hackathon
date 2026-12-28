# shellcheck shell=bash
# What the scripts that start `control` itself on virtax share. Source it after in-the-vm.sh, with `work`,
# RUN, PUBLIC and DATA set before the first call. `bin` is where the programs are, and `control` the running one.

checks=0 failed=0
expect() { # TEXT WANTED GOT
    checks=$((checks + 1))
    if [ "$2" = "$3" ]; then echo "    ok  $1: wanted and got '$3'"; else echo "FAILED  $1: wanted '$2', got '$3'"; failed=$((failed + 1)); fi
}
ms() { date +%s%3N; }
took() { printf '%7d ms  %s\n' $(($(ms) - $1)) "$2"; } # SINCE TEXT
part() { echo "== $1 (after $SECONDS s)"; }
# A mark ends with the name of the ledger, which is random: yours=MARK.NAME
ours() { # KIND MARK: like `list`, for every ledger with this mark. It fails as `list` does: if vx fails, or if
    # its answer is not one complete list (nothing at all, or an error that ends with 0)
    local answer
    answer=$(vx "$1" list --json) || return 1
    jq -rs --arg mark "$2." 'if length == 1 and ([.[0][]? | arrays] | length) == 1
        then .[0][] | arrays | .[] | select((.labels.yours // "") | startswith($mark))
            | [.id, .phase // empty, .wanted // empty, .labels.yours] | join(" ")
        else error("not a list") end' <<<"$answer"
}
remove_ours() { # MARK
    local kind lines all='' label failed=0
    for kind in machine point disk network; do
        lines=$(ours "$kind" "$1") || { say "cannot list what is left: $kind"; return 1; }
        all+=$lines$'\n'
    done
    for label in $(awk 'NF { print $NF }' <<<"$all" | sort -u); do remove_labelled "yours=$label" || failed=1; done
    return "$failed"
}
# A list that virtax did not give is not an empty one. Then these three say "no-answer" where the ids or the number
# would be, and fail: a check that reads them is red and shows where, and `before=$(things ...)` ends the script.
our_ids() { local lines; lines=$(ours "$1" "$2") || { echo no-answer; return 1; }; cut -d ' ' -f 1 <<<"$lines" | sort; } # KIND MARK
count() { local lines; lines=$(ours "$1" "$2") || { echo no-answer; return 1; }; grep -c . <<<"$lines" || true; }        # KIND MARK
things() { # MARK: how many machines, disks, networks and points
    local kind all='' bad=0
    for kind in machine disk network point; do all+="$(count "$kind" "$1") " || bad=1; done
    echo "${all% }"
    return "$bad"
}
# listed NUMBER IDS: yes, if these are so many ids and virtax gave every list. To ask before two lists are compared:
# two that virtax did not give are equal, and so are two empty ones.
listed() { if [ "$(wc -w <<<"$2")" = "$1" ] && [[ $2 != *no-answer* ]]; then echo yes; else echo no; fi; }
sql() { vx machine exec "$1" --no-terminal --timeout 10s -- su postgres -c "psql -qAtc \"$2\"" 2>/dev/null; } # MACHINE SQL
# soon SECONDS COMMAND...: until it says yes.
soon() {
    local end=$(($(ms) + $1 * 1000))
    shift
    until "$@"; do [ "$(ms)" -lt "$end" ] || die "not in time: $*"; sleep 0.05; done
}
profile() { # NAME MARK: a profile of its own, with a ledger of its own. With `next_image`, release 2 is there too. With `package`, a folder
    # such as guests/team-app, it is that app
    mkdir -p "$work/releases"
    "$ROOT/releases/make" --to "$work/releases" ${package:+--package "$package"} --image "release-1=$app_image" ${next_image:+--image "release-2=$next_image"}
    jq --arg ledger "$work/$1.ledger" --arg mark "$2" --arg app "$app_image" --arg database "$database_image" \
        --arg public "$PUBLIC" --arg data "$DATA" --arg releases "$work/releases" --arg package "${package:+$ROOT/$package/package}" '.releases = $releases | .ledger_file = $ledger | .virtax_mark = $mark
        | .app_image = $app | .database_image = $database | .public_address = $public | .data_address = $data
        | if $package == "" then . else del(.school) | .package = $package end' \
        "$ROOT/apps/control/profiles/live.json" >"$work/$1.json"
}
# Which of these wishes does the owner have to refuse, because the build that they are asked about has the mistake that we
# planted (PLANTED)? One that the AI has repaired since then has it no more. They are in `mistaken` then.
finds_mistaken() { # WISH...
    local wish file
    mistaken=''
    for wish in "$@"; do
        [[ " $PLANTED " == *" $wish "* ]] || continue
        for file in "$ROOT/evidence/golden-2/planted/$wish"/*.json; do
            desk has-mistake "$wish" "$file"
            case "$heard" in
            yes) mistaken+="$wish " ;;
            no) ;;
            *) die "nobody knows if $wish has the planted mistake: $heard" ;;
            esac
        done
    done
}
answers() { [ "$(sql "$1" 'SELECT 1')" = 1 ]; }             # MACHINE

ends() {
    echo "$checks checks, $failed failed, $SECONDS s"
    [ "$failed" = 0 ]
    exit
}

start_control() {
    # The new process empties it only when it has started, and until then the "ready" of the one before would count.
    rm -f "$work/control.out"
    "$bin/control" "$work/live.json" >"$work/control.out" 2>"$work/control.said" &
    control=$!
    since=$(ms)
}
is_ready() { grep -qs ^ready "$work/control.out" || ! kill -0 "$control" 2>/dev/null; }
ready() {
    soon 600 is_ready
    grep -q ^ready "$work/control.out" || die "control ended: $(cat "$work/control.said")"
}
stop_control() {
    since=$(ms)
    kill -TERM "$control"
    code=0
    wait "$control" || code=$?
    control=''
    took "$since" "control stopped"
    expect "control stopped cleanly" 0 "$code"
}
# After they were asked to end: waits, and then `kill -9`. Whoever ends `control` at once leaves its `claude -p` behind,
# because that has a process group of its own and only `control` ends it.
ends_by_itself() { # SECONDS PID...
    local end=$(($(ms) + $1 * 1000)) pid
    shift
    for pid in "$@"; do
        while kill -0 "$pid" 2>/dev/null && [ "$(ms)" -lt "$end" ]; do sleep 0.05; done
        kill -9 "$pid" 2>/dev/null || true
    done
}
is_open() { curl -s -o /dev/null "http://$PUBLIC/"; }
