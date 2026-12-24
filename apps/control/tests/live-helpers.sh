# shellcheck shell=bash
# What the scripts that start `control` itself on virtax share. Source it after in-the-vm.sh, with `work`,
# RUN, PUBLIC and DATA set before the first call. `bin` is where the programs are, and `control` the running one.

checks=0 failed=0
expect() { # TEXT WANTED GOT
    checks=$((checks + 1))
    if [ "$2" = "$3" ]; then echo "    ok  $1"; else echo "FAILED  $1: wanted '$2', got '$3'"; failed=$((failed + 1)); fi
}
ms() { date +%s%3N; }
took() { printf '%7d ms  %s\n' $(($(ms) - $1)) "$2"; } # SINCE TEXT
part() { echo "== $1 (after $SECONDS s)"; }
# A mark ends with the name of the ledger, which is random: yours=MARK.NAME
ours() { # KIND MARK: like `list`, for every ledger with this mark
    local answer
    answer=$(vx "$1" list --json) || return 1
    jq -r --arg mark "$2." '.[] | arrays | .[] | select((.labels.yours // "") | startswith($mark))
        | [.id, .phase // empty, .wanted // empty, .labels.yours] | join(" ")' <<<"$answer"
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
our_ids() { ours "$1" "$2" | cut -d ' ' -f 1 | sort; } # KIND MARK
count() { ours "$1" "$2" | grep -c . || true; }        # KIND MARK
things() { echo "$(count machine "$1") $(count disk "$1") $(count network "$1") $(count point "$1")"; } # MARK
sql() { vx machine exec "$1" --no-terminal --timeout 10s -- su postgres -c "psql -qAtc \"$2\"" 2>/dev/null; } # MACHINE SQL
# soon SECONDS COMMAND...: until it says yes.
soon() {
    local end=$(($(ms) + $1 * 1000))
    shift
    until "$@"; do [ "$(ms)" -lt "$end" ] || die "not in time: $*"; sleep 0.05; done
}
profile() { # NAME MARK: a profile of its own, with a ledger of its own. With `next_image`, release 2 is there too
    mkdir -p "$work/releases"
    "$ROOT/releases/make" --to "$work/releases" --image "release-1=$app_image" ${next_image:+--image "release-2=$next_image"}
    jq --arg ledger "$work/$1.ledger" --arg mark "$2" --arg app "$app_image" --arg database "$database_image" \
        --arg public "$PUBLIC" --arg data "$DATA" --arg releases "$work/releases" '.releases = $releases | .ledger_file = $ledger | .virtax_mark = $mark
        | .app_image = $app | .database_image = $database | .public_address = $public | .data_address = $data' \
        "$ROOT/apps/control/profiles/live.json" >"$work/$1.json"
}
answers() { [ "$(sql "$1" 'SELECT 1')" = 1 ]; }             # MACHINE

ends() {
    echo "$checks checks, $failed failed, $SECONDS s"
    [ "$failed" = 0 ]
    exit
}

start_control() {
    "$bin/control" "$work/live.json" >"$work/control.out" 2>"$work/control.said" &
    control=$!
    since=$(ms)
}
is_ready() { grep -q ^ready "$work/control.out" || ! kill -0 "$control" 2>/dev/null; }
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
