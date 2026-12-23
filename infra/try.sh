#!/usr/bin/env bash
# The whole life of a fork, once, on the real virtax: start a small machine,
# take a point, start two forks on two networks, put one to sleep, wake it, and
# remove everything. Every step is timed and checked. See README.md.
#
# The times are of a nested VM and not for publishing.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
[ -n "${VIRTAX_API_KEY:-}" ] || eval "$("$HERE/vm.sh" env)"

RUN=try-$(date +%s)
LABEL=try=$RUN
MEMORY=${MEMORY:-512M}
FAILED=$(mktemp) # one line for each check that failed

step() { # TEXT COMMAND... : runs it, says how long it took, prints its output
    local text=$1 from to; shift
    from=$(date +%s%N)
    "$@"
    to=$(date +%s%N)
    printf '%7d ms  %s\n' $(((to - from) / 1000000)) "$text" >&2
}

# check TEXT COMMAND... : the command must succeed. Checks run side by side,
# never beside a timed step: `wait` stands before each of those.
check() {
    {
        local text=$1; shift
        if "$@" >/dev/null 2>&1; then printf '       ok  %s\n' "$text" >&2
        else printf '   FAILED  %s\n' "$text" >&2; echo "$text" >>"$FAILED"; fi
    } &
}
not() { ! "$@"; }

made() { jq -r .id; }
ids() { vx "$1" list --label "$LABEL" --json | jq -r '.[][].id'; }
inside() { local m=$1; shift; vx machine exec "$m" --no-terminal --timeout 5s -- "$@"; }
fetch() { inside "$1" wget -q -T 2 -O - "http://$2/"; }
mark() { inside "$1" cat /dev/shm/mark; }
has_mark() { [ "$(mark "$1")" = "$RUN" ]; }
address() { vx machine get "$1" --json | jq -r '.. | .address? // empty' | grep -m1 '^10\.'; }

clean() {
    local id
    for id in $(ids machine); do
        vx machine stop "$id" --force --wait >/dev/null 2>&1 || true # one that sleeps cannot stop
        vx machine remove "$id" --disks all >/dev/null || echo "$id stays" >>"$FAILED"
    done
    for id in $(ids point); do vx point remove "$id" >/dev/null || echo "$id stays" >>"$FAILED"; done
    for id in $(ids disk); do vx disk remove "$id" >/dev/null || echo "$id stays" >>"$FAILED"; done
    for id in $(ids network); do vx network remove "$id" >/dev/null || echo "$id stays" >>"$FAILED"; done
}
trap clean EXIT

# fork NAME NETWORK
fork() {
    local copy
    copy=$(vx disk copy "$frozen" --name "$1-boot" --label "$LABEL" --json | made)
    vx disk wait "$copy" >/dev/null
    vx machine create "$copy" --point "$point" --name "$1" --label "$LABEL" \
        --net "eth0=$2" --egress eth0=none --wait --json | made
}

step "image copied to the local registry" \
    "$HERE/vm.sh" ssh skopeo copy -q --dest-tls-verify=false \
    docker://docker.io/library/busybox:1.37 "docker://$VIRTAX_REGISTRY/busybox:1.37" >/dev/null

one=$(vx network create --name "$RUN-1" --label "$LABEL" --json | made)
two=$(vx network create --name "$RUN-2" --label "$LABEL" --json | made)
boot=$(vx disk from-image "$VIRTAX_REGISTRY/busybox:1.37" --name "$RUN-boot" --label "$LABEL" --json | made)
step "disk made from the image" vx disk wait "$boot" >/dev/null

program='mkdir -p /www; echo hello >/www/index.html; exec httpd -f -p 8080 -h /www'
source=$(step "machine started, 1 processor, $MEMORY" \
    vx machine create "$boot" --name "$RUN-source" --label "$LABEL" --cpus 1 --memory "$MEMORY" \
    --net "eth0=$one" --wait --json -- sh -c "$program" | made)
check "it answers a page" fetch "$source" 127.0.0.1:8080
check "it reaches the internet (nothing blocks it)" inside "$source" nc -z -w 3 1.1.1.1 443
check "it does not reach the registry" not inside "$source" nc -z -w 3 10.0.2.15 5000

wait
# In memory only (a tmpfs): a machine that has it went on, and did not boot again.
inside "$source" sh -c "grep -q ' /dev/shm tmpfs ' /proc/mounts && echo $RUN >/dev/shm/mark"

point=$(step "point taken" vx machine capture "$source" --name "$RUN-point" --label "$LABEL" --json | made)
step "point ready" vx point wait "$point" >/dev/null
frozen=$(vx point get "$point" --json | jq -r '.disks[] | select(.name == "boot") | .disk')

first=$(step "fork 1 started, on network 1" fork "$RUN-fork-1" "$one")
second=$(step "fork 2 started, on network 2" fork "$RUN-fork-2" "$two")
for m in "$first" "$second"; do
    check "a fork answers a page" fetch "$m" 127.0.0.1:8080
    check "a fork has the memory of the point" has_mark "$m"
    check "a fork with egress none does not reach the internet" not inside "$m" nc -z -w 3 1.1.1.1 443
done
check "the source reaches fork 1, on its own network" fetch "$source" "$(address "$first"):8080"
check "the source does not reach fork 2, on the other network" not fetch "$source" "$(address "$second"):8080"

wait
step "fork 1 asleep" vx machine hibernate "$first" --wait >/dev/null
check "it is not running" test -n "$(vx machine list --label "$LABEL" --phase hibernated --json | jq -r '.machines[].id')"
wait
step "fork 1 awake" vx machine wake "$first" --wait >/dev/null
check "it still has its memory" has_mark "$first"
check "it answers a page" fetch "$first" 127.0.0.1:8080
wait

trap - EXIT
step "everything removed" clean
for kind in machine point disk network; do
    check "no $kind left" test -z "$(ids "$kind")"
done
wait
[ ! -s "$FAILED" ] || { echo "failed:"; cat "$FAILED"; exit 1; }
rm -f "$FAILED"
echo "all checks passed"
