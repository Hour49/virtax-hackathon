#!/usr/bin/env bash
# The whole life of a fork, once, on the real virtax: start a small machine,
# take a point, start forks on two networks, put one to sleep, wake it, and
# remove everything. Every step is timed and checked. See README.md.
#
# The times are of a nested VM and not for publishing.
set -euo pipefail

. "$(dirname "$0")/lib.sh"

use_our_vm
RUN=try-$(random)
LABEL=try=$RUN
MEMORY=${MEMORY:-512M}
remove_at_exit "$LABEL"

step() { # TEXT COMMAND... : runs it, says how long it took, prints its output
    local text=$1 from to; shift
    from=$(date +%s%N)
    "$@" || return
    to=$(date +%s%N)
    printf '%7d ms  %s\n' $(((to - from) / 1000000)) "$text" >&2
}

# check TEXT COMMAND... : the command must succeed. Checks run side by side,
# never beside a timed step: `settle` stands before each of those.
failed=0
checks=()
check() {
    {
        if "${@:2}" >/dev/null 2>&1; then printf '       ok  %s\n' "$1" >&2
        else printf '   FAILED  %s\n' "$1" >&2; false; fi
    } &
    checks+=($!)
}
settle() {
    local pid
    for pid in "${checks[@]}"; do wait "$pid" || failed=1; done
    checks=()
}

inside() { local m=$1; shift; vx machine exec "$m" --no-terminal --timeout 8s -- "$@"; }
has_mark() { [ "$(inside "$1" cat /dev/shm/mark)" = "$2" ]; } # MACHINE MARK
address() { vx machine get "$1" --json | jq -er '[.shape.devices[] | select(.kind == "net") | .address][0] // error("no address")'; }
sleeps() { [ "$(ids machine --label "$LABEL" --phase hibernated)" = "$1" ]; }
none_left() {
    local left
    left=$(ids "$1" --label "$LABEL") && [ -z "$left" ]
}

# The machine itself has to say "reached" or "blocked". A question that never
# got to the machine says neither, so it passes no check.
page() { inside "$1" sh -c 'if wget -q -T 2 -O /dev/null "http://$0/"; then echo reached; else echo blocked; fi' "$2"; }
port() { inside "$1" sh -c 'if nc -z -w 3 "$0" "$1"; then echo reached; else echo blocked; fi' "$2" "$3"; }
says() { local wanted=$1; shift; [ "$("$@")" = "$wanted" ]; }
# A new machine runs before its network is up, and loses its first packets.
soon() {
    for _ in 1 2 3 4 5; do
        "$@" && return
        sleep 0.2
    done
    return 1
}

# fork NAME NETWORK
fork() {
    local copy
    copy=$(vx disk copy "$frozen" --name "$1-boot" --label "$LABEL" --json | made)
    vx disk wait "$copy" >/dev/null
    vx machine create "$copy" --point "$point" --name "$1" --label "$LABEL" \
        --net "eth0=$2" --egress eth0=none --wait --json | made
}

step "image copied to the local registry" \
    "$INFRA/vm.sh" ssh skopeo copy -q --dest-tls-verify=false \
    docker://docker.io/library/busybox:1.37 "docker://$VIRTAX_REGISTRY/busybox:1.37" >/dev/null

one=$(vx network create --name "$RUN-1" --label "$LABEL" --json | made)
two=$(vx network create --name "$RUN-2" --label "$LABEL" --json | made)
boot=$(vx disk from-image "$VIRTAX_REGISTRY/busybox:1.37" --name "$RUN-boot" --label "$LABEL" --json | made)
step "disk made from the image" vx disk wait "$boot" >/dev/null

program='mkdir -p /www; echo hello >/www/index.html; exec httpd -f -p 8080 -h /www'
source=$(step "machine started, 1 processor, $MEMORY" \
    vx machine create "$boot" --name "$RUN-source" --label "$LABEL" --cpus 1 --memory "$MEMORY" \
    --net "eth0=$one" --wait --json -- sh -c "$program" | made)
check "it answers a page" soon says reached page "$source" 127.0.0.1:8080
check "it reaches the internet (nothing blocks it)" soon says reached port "$source" 1.1.1.1 443
settle
# Only now: before this, "blocked" could mean that the network is not up yet.
check "it does not reach the registry" says blocked port "$source" 10.0.2.15 5000
settle
# In memory only (a tmpfs): a machine that has it went on, and did not boot again.
inside "$source" sh -c "grep -q ' /dev/shm tmpfs ' /proc/mounts && echo $RUN >/dev/shm/mark"

point=$(step "point taken" vx machine capture "$source" --name "$RUN-point" --label "$LABEL" --json | made)
step "point ready" vx point wait "$point" >/dev/null
frozen=$(vx point get "$point" --json | jq -er '.disks[] | select(.name == "boot") | .disk')

first=$(step "fork 1 started, on network 1" fork "$RUN-fork-1" "$one")
second=$(step "fork 2 started, on network 2" fork "$RUN-fork-2" "$two")
third=$(step "fork 3 started, on network 2" fork "$RUN-fork-3" "$two")
first_at=$(address "$first")
second_at=$(address "$second")
for m in "$first" "$second"; do
    check "a fork answers a page" soon says reached page "$m" 127.0.0.1:8080
    check "a fork has the memory of the point" has_mark "$m" "$RUN"
done
check "the source reaches fork 1, on its own network" soon says reached page "$source" "$first_at:8080"
check "fork 3 reaches fork 2, on its own network" soon says reached page "$third" "$second_at:8080"
settle
# Only now, for the same reason as above.
check "the source does not reach fork 2, on the other network" says blocked page "$source" "$second_at:8080"
for m in "$first" "$second"; do
    check "a fork with egress none does not reach the internet" says blocked port "$m" 1.1.1.1 443
done

settle
# A new value, which the point does not have: only sleep can have kept it.
inside "$first" sh -c "echo $RUN-later >/dev/shm/mark"
step "fork 1 asleep" vx machine hibernate "$first" --wait >/dev/null
check "it sleeps" sleeps "$first"
settle
step "fork 1 awake" vx machine wake "$first" --wait >/dev/null
check "it still has its memory" has_mark "$first" "$RUN-later"
check "it answers a page" soon says reached page "$first" 127.0.0.1:8080
settle

trap - EXIT
step "everything removed" remove_labelled "$LABEL" || failed=1
for kind in machine point disk network; do
    check "no $kind left" none_left "$kind"
done
settle
[ "$failed" = 0 ] || die "a check failed, see above"
echo "all checks passed"
