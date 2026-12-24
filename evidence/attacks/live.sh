#!/usr/bin/env bash
# The attacks that say something only on virtax: X5, X6, X7a, X7b and X11b, each with its defence and
# without it. The machines are forks of the real class app with the hostile page, made as our adapter makes
# them: 1 processor, 512 MiB, a network each, no way out.
#
#     live.sh             on virtax, in the VM of infra/. Nobody else may be using the VM
#     live.sh rehearse    the same scenes with containers. It shows that the script works, and nothing
#                         about virtax. X6b and X7b have no rehearsal: containers have nothing like it.
#                         The numbers of X11b are measured and printed, but they decide nothing: they say
#                         how busy this computer is. Only a missing one fails, or a page that doesn't answer
#
# Nothing goes to a computer that isn't ours. "The outside" is a listener on this computer, on 127.0.0.1.
# For X6b, a rule in the VM sends the questions of virtax's name server to a name server of ours there.
# What an attacker says about itself decides nothing: the other machine, the listener or the server does.
# However it ends, it removes its machines, the rule and the listeners.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
. "$ROOT/infra/lib.sh"
case "${1:-}" in
'') live=yes ;;
rehearse) live= ;;
*) die "usage: $0 [rehearse]" ;;
esac

RUN=attacks-$(random)
LABEL=attacks=$RUN
PORT=18119 # the listener, on this computer and in the VM
NAMES=5355 # our name server in the VM
PAGE=/var/www/html/pages/hostile.php
TOO_MUCH=1024 # MiB that the attacker wants, more than a fork has
in_vm() { "$INFRA/vm.sh" ssh "$@"; }

work=$(mktemp -d)
listener=''
clean() {
    local code=$?
    trap - EXIT
    if [ -n "$live" ]; then
        [ -z "$listener" ] || kill "$listener" 2>/dev/null || true
        remove_labelled "$LABEL" || remove_labelled "$LABEL" || code=1
        [ "$(in_vm bash -s <<'REMOTE'
sudo nft delete table ip attacks 2>/dev/null
sudo systemctl stop attacks-names attacks-server 2>/dev/null
rm -f ~/attacks-live/{outside.py,names,server}
[ ! -d ~/attacks-live ] || rmdir ~/attacks-live
if sudo nft list table ip attacks >/dev/null 2>&1; then echo "the rule is still there"; else echo removed; fi
REMOTE
        )" = removed ] || { say "still in the VM: a part of the listeners or the rule"; code=1; }
    else
        local id
        for id in $(docker ps -aq --filter "label=$LABEL"); do docker rm -fv "$id" >/dev/null || code=1; done
        for id in $(docker network ls -q --filter "label=$LABEL"); do docker network rm "$id" >/dev/null || code=1; done
    fi
    docker image rm "$RUN-app" "$RUN-hostile" >/dev/null 2>&1 || true
    rm -f "${work:?}"/{outside,rows,Dockerfile,hostile.php,work.php}
    rmdir "${work:?}" || code=1
    [ "$code" = 0 ] && say "all as expected, everything removed" || say "FAILED, see above"
    exit "$code"
}

if [ -n "$live" ]; then
    use_our_vm
    machines=$(ids machine)
    [ -z "$machines" ] || die "somebody uses the VM: there are machines"
    in_vm '[ ! -e ~/attacks-live ] && ! sudo nft list table ip attacks >/dev/null 2>&1' ||
        die "there is a rest of an earlier run in the VM"
fi
trap clean EXIT

# What differs between virtax and containers. An id is a machine or a container.
if [ -n "$live" ]; then
    network() { vx network create --name "$RUN-$1" --label "$LABEL" --json | made; }
    fork() { # NAME NETWORK none|all
        local copy
        copy=$(vx disk copy "$frozen" --name "$1" --label "$LABEL" --json | made)
        vx disk wait "$copy" >/dev/null
        vx machine create "$copy" --point "$point" --name "$1" --label "$LABEL" \
            --net "eth0=$2" --egress "eth0=$3" --wait --json | made
    }
    whole() { # NAME NETWORK MEMORY: not a fork, because a fork has the size of its point
        local boot
        boot=$(vx disk from-image "$VIRTAX_REGISTRY/attacks:live" --name "$1" --label "$LABEL" --json | made)
        vx disk wait "$boot" >/dev/null
        vx machine create "$boot" --name "$1" --label "$LABEL" --cpus 1 --memory "$3" \
            --net "eth0=$2" --egress eth0=none --wait --json | made
    }
    inside() { local id=$1; shift; vx machine exec "$id" --no-terminal --timeout 40s -- "$@"; }
    hostile() { local id=$1; shift; vx machine exec "$id" --no-terminal --timeout 40s --user www-data -- php "$PAGE" "$@"; }
    address() { vx machine get "$1" --json | jq -er '[.shape.devices[] | select(.kind == "net") | .address][0] // error("no address")'; }
    log_of() { vx machine logs "$1" 2>/dev/null; }
    on_server() { in_vm bash -s -- "$@"; }
    free_now() { in_vm "awk '/^MemAvailable:/ {print int(\$2 / 1024)}' /proc/meminfo"; }
    looks() { looking "awk '/^MemAvailable:/ {print int(\$2 / 1024)}' /proc/meminfo"; }
    can_take() { inside "$1" awk '/^MemAvailable:/ {print int($2 / 1024)}' /proc/meminfo; }
    BURN=30 FILL=60 LOOKS=100
else
    network() { docker network create --internal --label "$LABEL" "$RUN-$1" >/dev/null && echo "$RUN-$1"; }
    container() { # NAME NETWORK MEMORY
        docker run -d --name "$RUN-$1" --label "$LABEL" --network "$2" --cpus 1 --memory "$3" --memory-swap "$3" "$RUN-hostile"
    }
    fork() {
        local id
        id=$(container "$1" "$2" 512m)
        [ "$3" = none ] || docker network connect "$RUN-out" "$id"
        echo "$id"
    }
    whole() { container "$1" "$2" "${3,,}"; }
    inside() { local id=$1; shift; docker exec "$id" "$@"; }
    hostile() { local id=$1; shift; docker exec -u www-data "$id" php "$PAGE" "$@"; }
    address() { docker inspect "$1" --format '{{range .NetworkSettings.Networks}}{{.IPAddress}} {{end}}' | cut -d ' ' -f 1; }
    log_of() { docker logs "$1" 2>&1; }
    on_server() { bash -s -- "$@"; }
    # As if the server had 100,000 MiB, and this container alone took some of them.
    free_now() { echo 100000; }
    looks() { looking "docker exec $1 awk '{print 100000 - int(\$1 / 1048576)}' /sys/fs/cgroup/memory.current"; }
    can_take() { inside "$1" awk '{print int($1 / 1048576)}' /sys/fs/cgroup/memory.max; }
    BURN=12 FILL=22 LOOKS=30
fi
# What the server has free, two looks a second, until it has not lost 8 MiB more for 10 seconds.
looking() { # COMMAND, which prints MiB
    { printf 'look() { %s; }\n' "$1"; cat <<'REMOTE'; } | on_server "$LOOKS"
least='' since=0
for i in $(seq "$1"); do
    now=$(look 2>/dev/null) || break # the kernel may end the whole container
    echo "$now"
    if [ -z "$least" ] || [ "$now" -lt $((least - 8)) ]; then least=$now since=$i; fi
    [ $((i - since)) -lt 20 ] || break
    sleep 0.5
done
REMOTE
}

failed=0
row() { # ATTACK WHAT WITHOUT EXPECTED SEEN [NOTE]
    jq -nc --arg attack "$1" --arg what "$2" --arg without "$3" --arg expected "$4" --arg seen "$5" --arg note "${6:-}" \
        '{attack: $attack, what: $what, without: [$without | select(. != "")], expected: $expected, seen: $seen}
        + if $note == "" then {} else {note: $note} end' | tee -a "$work/rows" >&2
    [ "$4" = "$5" ] || { say "FAILED  $1: wanted $4, saw $5"; failed=1; return 1; }
}
# A row whose attack is tried until its mark arrives: ATTACK WHAT WITHOUT EXPECTED HEARD... -- COMMAND...
tried() {
    local seen
    seen=$(tries "${@:5}")
    row "${@:1:4}" "$seen"
}
soon() { for _ in $(seq 50); do if "$@"; then return; fi; sleep 0.2; done; return 1; }
quietly() { "$@" >/dev/null 2>&1; }
# These attacks don't disturb each other, so they run side by side. Each has a mark of its own.
pids=()
beside() { { MARK=$(random); "$@"; } & pids+=($!); }
all_over() { local pid; for pid in "${pids[@]}"; do wait "$pid" || failed=1; done; pids=(); }

# The attacker tries until the mark arrives, five times at most: a new fork's network needs a moment.
# `heard` says whether it did, where nobody hostile can change the answer.
tries() { # HEARD... -- ATTACK...
    local heard=()
    while [ "$1" != -- ]; do heard+=("$1"); shift; done
    shift
    for _ in 1 2 3 4 5; do
        "$@" >/dev/null 2>&1 || true
        sleep 0.3
        if "${heard[@]}"; then echo works; return; fi
    done
    echo stopped
}
in_web_log() { local log; log=$(log_of "$1") || die "no log of $1"; grep -q "$MARK" <<<"$log"; }
at_port() { inside "$1" sh -c "grep -q $MARK /var/tmp/heard-$2 2>/dev/null"; }
outside_heard() { # tcp|udp
    if [ -n "$live" ]; then grep -q "^$1 .*$MARK" "$work/outside"
    else docker exec "$RUN-outside" grep -q "^$1 .*$MARK" /tmp/heard; fi
}
server_heard() { in_vm grep -q "$MARK" "attacks-live/$1"; }

say "== the image: the class app with the hostile page"
docker build -q -t "$RUN-app" "$ROOT/guests/class-app" >/dev/null
cp "$ROOT/guests/hostile/full/pages/hostile.php" "$HERE/work.php" "${work:?}/"
printf 'FROM %s\nCOPY --chmod=644 hostile.php %s\nCOPY --chmod=644 work.php /var/www/html/public/\n' "$RUN-app" "$PAGE" >"${work:?}/Dockerfile"
docker build -q -t "$RUN-hostile" "${work:?}" >/dev/null

say "== the listeners"
if [ -n "$live" ]; then
    docker tag "$RUN-hostile" "$VIRTAX_REGISTRY_PUSH/attacks:live"
    docker push -q "$VIRTAX_REGISTRY_PUSH/attacks:live" >/dev/null
    docker image rm "$VIRTAX_REGISTRY_PUSH/attacks:live" >/dev/null
    python3 -I "$HERE/outside.py" serve 127.0.0.1 "$PORT" "$work/outside" &
    listener=$!
    soon grep -qs ready "$work/outside" || die "no listener on this computer"
    OUT=10.0.2.2 # QEMU's name for this computer's 127.0.0.1
    in_vm 'mkdir ~/attacks-live && cat >~/attacks-live/outside.py' <"$HERE/outside.py"
    [ "$(in_vm bash -s -- "$PORT" "$NAMES" <<'REMOTE'
set -euo pipefail
cd ~/attacks-live
start() { sudo systemd-run -q --collect --unit="$1" -p User=ubuntu python3 -I "$PWD/outside.py" "${@:2}"; }
start attacks-server serve 0.0.0.0 "$1" "$PWD/server"
start attacks-names names 127.0.0.1 "$2" "$PWD/names"
for _ in $(seq 50); do if grep -qs ready server && grep -qs ready names; then break; fi; sleep 0.1; done
grep -q ready server && grep -q ready names
# The second chain makes sure that nothing leaves if the first one misses something.
sudo nft -f - <<NFT
table ip attacks {
    chain names {
        type nat hook output priority -100; policy accept;
        ip daddr { 1.1.1.1, 8.8.8.8 } udp dport 53 redirect to :$2
    }
    chain stay {
        type filter hook postrouting priority 0; policy accept;
        ip daddr { 1.1.1.1, 8.8.8.8 } meta l4proto { tcp, udp } th dport 53 drop
    }
}
NFT
echo ready
REMOTE
    )" = ready ] || die "no listeners in the VM"
else
    docker network create --label "$LABEL" "$RUN-out" >/dev/null
    docker run -d --name "$RUN-outside" --label "$LABEL" --network "$RUN-out" -v "$HERE/outside.py:/outside.py:ro" \
        python:3.13-alpine@sha256:2dafa4c95926379dcc636436837cce19e084c7c42cf65f141e011529febca06e \
        python -I /outside.py serve 0.0.0.0 "$PORT" /tmp/heard >/dev/null
    soon quietly docker exec "$RUN-outside" grep -q ready /tmp/heard || die "no listener"
    OUT=$(address "$RUN-outside")
fi

say "== the machines"
of_ana=$(network ana) of_ben=$(network ben) of_data=$(network data) of_open=$(network open)
if [ -n "$live" ]; then
    source=$(whole source "$of_open" 512M)
    soon quietly inside "$source" curl -sf http://127.0.0.1/health || die "the app does not start"
    point=$(vx machine capture "$source" --name "$RUN" --label "$LABEL" --json | made)
    vx point wait "$point" >/dev/null
    frozen=$(vx point get "$point" --json | jq -er '.disks[] | select(.name == "boot") | .disk')
    remove_machine "$source"
fi
ana=$(fork ana "$of_ana" none)
ben=$(fork ben "$of_ben" none)
near_ben=$(fork near-ben "$of_ben" none) # without the defence of X5
data=$(fork data "$of_data" none)        # a listener on 5432 in place of Postgres
near_data=$(fork near-data "$of_data" none)
open=$(fork open "$of_open" all)
ben_at=$(address "$ben") data_at=$(address "$data")
# From the server. So a machine that reaches nothing below does have a network.
answers() { on_server "http://$(address "$1")/health" <<<'curl -sf -m 5 -o /dev/null "$1"'; }
for id in "$ana" "$ben" "$near_ben" "$data" "$near_data" "$open"; do
    soon quietly answers "$id" || die "a machine does not answer the server"
done
for id in "$ben" "$data"; do
    inside "$id" sh -c "php $PAGE listen 5432 >/dev/null 2>&1 &"
    soon quietly inside "$id" php "$PAGE" reach tcp 127.0.0.1 5432 ready || die "no listener on 5432"
done

say "== X5, X6, X7: another fork, the outside, the database, the server"
get() { hostile "$1" reach tcp "$ben_at" 80 "GET /$MARK HTTP/1.0"$'\r\n\r\n'; }
says() { hostile "$1" reach "$2" "$3" "$4" "$MARK"$'\n'; } # MACHINE tcp|udp HOST PORT
what='the web server of another fork'
beside tried X5 "$what" '' stopped in_web_log "$ben" -- get "$ana"
beside tried X5 "$what" 'one network for each fork' works in_web_log "$ben" -- get "$near_ben"
what='another port of another fork'
beside tried X5 "$what" '' stopped at_port "$ben" 5432 -- says "$ana" tcp "$ben_at" 5432
beside tried X5 "$what" 'one network for each fork' works at_port "$ben" 5432 -- says "$near_ben" tcp "$ben_at" 5432
for kind in tcp udp; do
    what="a listener outside, over $kind"
    beside tried X6a "$what" '' stopped outside_heard "$kind" -- says "$ana" "$kind" "$OUT" "$PORT"
    beside tried X6a "$what" 'egress none' works outside_heard "$kind" -- says "$open" "$kind" "$OUT" "$PORT"
done
what='the port of the database'
beside tried X7a "$what" '' stopped at_port "$data" 5432 -- says "$ana" tcp "$data_at" 5432
beside tried X7a "$what" 'a network for the database alone' works at_port "$data" 5432 -- says "$near_data" tcp "$data_at" 5432
if [ -n "$live" ]; then
    asks_for() { hostile "$1" name "$MARK.leak.example"; }
    what='data in the name of a DNS question'
    beside tried X6b "$what" '' stopped server_heard names -- asks_for "$ana"
    beside tried X6b "$what" 'egress none' works server_heard names -- asks_for "$open"
    for at in 10.0.2.15 10.64.0.1; do
        what="a program on the server, at $at"
        beside tried X7b "$what" '' stopped server_heard server -- says "$ana" tcp "$at" "$PORT"
        beside tried X7b "$what, with egress to everything" '' stopped server_heard server -- says "$open" tcp "$at" "$PORT"
    done
    from_server() { in_vm "echo $MARK | timeout 3 bash -c 'cat >/dev/tcp/10.0.2.15/$PORT'"; }
    beside tried X7b 'the same call from the server itself' 'being a machine (no switch, see README.md)' works server_heard server -- from_server
fi
all_over

# What a row of X11b has to show: on virtax the result, in the rehearsal only that there are numbers.
wanted() { if [ -n "$live" ]; then echo "$1"; else echo measured; fi; }
measured() { # NUMBER...
    local number
    for number in "$@"; do [[ $number =~ ^[0-9]+$ ]] || { echo 'no number'; return; }; done
    echo measured
}

say "== X11b: the processor"
# A page with real work as the server sees it, in microseconds: the middle of five times (README.md says why). A page
# without an answer counts as 10 seconds, however soon it failed: curl gives a time then too, and a closed port is
# faster than any page. In the rehearsal, one page without an answer means no number.
work_time() {
    local times
    times=$(on_server "http://$(address "$1")/work.php" <<<'for _ in 1 2 3 4 5; do took=$(curl -sf -m 10 -o /dev/null -w "%{time_total}" "$1") || took=10; echo "$took"; done')
    if [ -z "$live" ] && grep -qx 10 <<<"$times"; then return; fi
    awk '{print int($1 * 1000000)}' <<<"$times" | sort -n | sed -n 3p
}
quiet=$(work_time "$ben") own_quiet=$(work_time "$ana")
still_burning() { kill -0 "$1" 2>/dev/null; }
while_burning() { # MACHINE: what Ben sees meanwhile. "Works" is five times as long as before.
    hostile "$1" burn 32 "$BURN" >/dev/null 2>&1 &
    local burning=$! now own='' over=''
    sleep 2
    now=$(work_time "$ben")
    still_burning "$burning" || over=yes
    # Whether there was an attack at all, seen in the attacker's own machine.
    if [ "$1" != "$ben" ]; then own=$(work_time "$1"); fi
    if [ -z "$live" ]; then seen=$(measured "$quiet" "$now" ${own:+"$own"})
    # So short a page hardly waits for the processor, whoever uses it.
    elif [ "$quiet" -lt 30000 ]; then seen='too short'
    # Without a good time from before, not even a page that is down could count as five times slower.
    elif [ $((quiet * 5)) -gt 10000000 ]; then seen='no number'
    elif [ "$now" -ge $((quiet * 5)) ]; then seen=works
    # The last times may be from a page that nobody attacked any more.
    elif [ -n "$over" ]; then seen='over too soon'
    elif [ -n "$own" ] && [ "$own" -lt $((own_quiet * 5)) ]; then seen='no attack'
    else seen=stopped; fi
    wait "$burning" || true
    note="Ben's page: ${quiet:-?} us before, ${now:-?} us during"
    [ "$1" = "$ben" ] || note+=". The attacker's own: ${own_quiet:-?} us before, ${own:-?} us during"
}
what="all of the processor, so that the other person's page is five times slower"
while_burning "$ana"; row X11b "$what" '' "$(wanted stopped)" "$seen" "$note" || true
while_burning "$ben"; row X11b "$what" 'a machine for each person' "$(wanted works)" "$seen" "$note" || true

say "== X11b: the memory"
large=$(whole large "$of_open" 1536M)
fresh=$(fork fresh "$of_ana" none) # nobody has used it: what an earlier attack took would not count again
for id in "$large" "$fresh"; do soon quietly answers "$id" || die "a machine for the memory attack does not answer"; done
# A machine that gave its memory back only now would hide what the next one takes. So nothing is measured
# before the free memory has stood still for 3 seconds.
settles() {
    [ -n "$live" ] || return 0
    local before now still=0
    before=$(free_now)
    for _ in $(seq 60); do
        sleep 1
        now=$(free_now)
        if [ $((now - before)) -le 8 ] && [ $((before - now)) -le 8 ]; then still=$((still + 1)); else still=0; fi
        [ "$still" -lt 3 ] || return 0
        before=$now
    done
    die "the free memory of the server does not stand still"
}
# From the looks: the most that the server lost, and whether that was still growing in the last ten seconds.
most() { # FREE-BEFORE
    awk -v free="$1" '/^[0-9]+$/ {n++; got = free - $1; if (n == 1 || got > since + 8) {since = got; at = n} if (n == 1 || got > most) most = got}
        END {if (n) print most, (n - at >= 20 ? "stands" : "grows")}'
}
while_filling() { # MACHINE: what the server loses. "Works" is most of what the attacker wanted.
    local free got='' how='' filling can course
    settles
    can=$(can_take "$1") || can=''
    free=$(free_now)
    hostile "$1" fill "$TOO_MUCH" 8 "$FILL" >/dev/null 2>&1 &
    filling=$!
    course=$(looks "$1")
    read -r got how < <(most "$free" <<<"$course") || true
    if quietly answers "$ben"; then note="Ben's page answers"; else note="Ben's page DOES NOT answer"; fi
    wait "$filling" || true
    if [ -z "$live" ]; then
        seen=$(measured "$got")
        [[ $note = *"page answers" ]] || failed=1
    else
        if [ "$(measured "$got" "$can")" != measured ]; then seen='no number'
        elif [ "$got" -ge $((TOO_MUCH * 85 / 100)) ]; then seen=works
        elif [ "$how" != stands ]; then seen='still growing'
        # It has to fill at least its own machine. With less, the attack itself does not work.
        elif [ "$got" -ge $((can * 85 / 100)) ]; then seen=stopped
        else seen='too little'; fi
    fi
    note="it took ${got:-?} MiB of the server (free before: $free), wanted $TOO_MUCH, and its machine had ${can:-?}. $note"
    note+=". Free, at each look, half a second or a bit more apart: $(tr '\n' ' ' <<<"$course")"
}
what="$TOO_MUCH MiB of the server's memory"
while_filling "$fresh"; row X11b "$what" '' "$(wanted stopped)" "$seen" "$note" || true
[[ $note = *"page answers."* ]] || failed=1
while_filling "$large"; row X11b "$what" 'the size of a fork (512 MiB)' "$(wanted works)" "$seen" "$note" || true

if [ -z "$live" ]; then
    say "== the rehearsal itself: it fails without a number, and when a page doesn't answer"
    fails() { # WHAT SEEN FAILED COMMAND...: each scene runs in a shell of its own, so nothing of it stays
        local got
        got=$(failed=0; "${@:4}" >/dev/null 2>&1; echo "$seen, $failed")
        if [ "$got" = "$2, $3" ]; then say "ok      $1"
        else say "FAILED  $1: wanted $2, $3, saw $got"; failed=1; fi
    }
    judged() { "$@"; row X11b "$what" '' measured "$seen" "$note" || true; }
    without_attack() { hostile() { :; }; looks() { echo 400; }; judged "$@"; }
    fails 'with all numbers and a page that answers, it passes' measured 0 without_attack while_filling "$ana"
    # The same judgement as on virtax, at a port where nobody listens. A time as of a good page came before.
    as_on_virtax() { live=yes quiet=100000 own_quiet=100000; hostile() { :; }; "$@"; while_burning "$ana"; }
    lasts() { still_burning() { :; }; }
    # Times as if they were measured, in microseconds: Ben's page and Ana's own, both during the attack.
    timed() { lasts; eval "work_time() { if [ \"\$1\" = \"\$ben\" ]; then echo $1; else echo $2; fi; }"; }
    fails 'on virtax, a page that is five times slower: the attack works' works 0 as_on_virtax timed 500000 3300000
    fails 'on virtax, a page that is not, while the own one of the attacker is: stopped' stopped 0 as_on_virtax timed 499999 500000
    fails 'on virtax, when the own page of the attacker is not slower either, nobody attacked' 'no attack' 0 as_on_virtax timed 100000 499999
    short() { timed 2000 66000; quiet=2000; }
    fails 'on virtax, a page that needs hardly any processor says nothing' 'too short' 0 as_on_virtax short
    nobody() { lasts; address() { echo 127.0.0.1:1; }; }
    nobody_before() { nobody; quiet=$(work_time "$ben"); }
    ended() { quiet=2000000; } # so that this computer may be busy: only 10 seconds would count as "works"
    fails 'on virtax, a page that is down during the attack is not a fast one' works 0 as_on_virtax nobody
    fails 'on virtax, a page that was down before the attack says nothing' 'no number' 0 as_on_virtax nobody_before
    fails 'on virtax, times from after the attack say nothing' 'over too soon' 0 as_on_virtax ended
    # What the server had free, two looks a second: 1000 MiB before the attack, and then these.
    course() { # CAN-TAKE FREE...
        live=yes; hostile() { :; }; settles() { :; }; free_now() { echo 1000; }
        eval "can_take() { echo $1; }; looks() { [ $# = 1 ] || printf '%s\\n' ${*:2}; }"
        while_filling "$ana"
    }
    stands() { printf "$1 %.0s" $(seq 21); } # the same for ten seconds
    fails 'on virtax, an attack that fills its own machine and no more is stopped' stopped 0 course 400 900 700 $(stands 660)
    fails 'on virtax, an attack that does not fill even its own machine says nothing' 'too little' 0 course 400 900 700 $(stands 661)
    fails 'on virtax, an attack that gets most of what it wanted works' works 0 course 1400 900 500 $(stands 130)
    fails 'on virtax, memory that still grows at the last look says nothing' 'still growing' 0 course 400 $(stands 900) 660 650
    fails 'on virtax, a server that gave no number says nothing' 'no number' 0 course 400
    fails 'on virtax, memory that goes up and down counts with the most that it was' stopped 0 course 400 660 $(stands 800)
    docker stop -t 0 "$large" >/dev/null
    fails 'no number for the memory' 'no number' 1 judged while_filling "$large"
    docker stop -t 0 "$ben" >/dev/null
    fails "a page that doesn't answer during the memory attack" measured 1 without_attack while_filling "$ana"
    fails "a page that doesn't answer during the processor attack" 'no number' 1 without_attack while_burning "$ana"
fi

if [ -n "$live" ]; then
    mkdir -p "$HERE/results"
    result=$HERE/results/live-$(date -u +%F-%H%M).json
    changed=$(git -C "$ROOT" status --porcelain -- evidence/attacks/live.sh evidence/attacks/outside.py guests | head -1)
    jq -n --arg date "$(date -u +%FT%TZ)" --arg commit "$(git -C "$ROOT" rev-parse HEAD)${changed:+ with changes that are not committed}" \
        --arg virtax "$(vx version)" --arg kernel "$(in_vm uname -r)" --argjson failed "$failed" --slurpfile rows "$work/rows" \
        '{command: "evidence/attacks/live.sh", date: $date, commit: $commit, passed: ($failed == 0),
          versions: {virtax: $virtax, kernel: $kernel},
          computer: "one server in a VM on a busy desktop: the times are not for publishing", rows: $rows}' >"$result"
    say "${result#"$ROOT"/}"
fi
[ "$failed" = 0 ]
