#!/usr/bin/env bash
# How long `WhoIs` takes on real virtax, in the VM of infra/, and where the time goes:
#
#     who_is.sh FILE      writes the raw lines to FILE and a table to standard output
#
# Nobody else may be using the VM. examples/who_is.rs takes the doorman's place as the host service.
# It asks all the time, while this script changes what the VM has to do. About a minute, once built.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
. "$ROOT/infra/lib.sh"
RAW=${1:?usage: who_is.sh FILE}
ROUNDS=${ROUNDS:-1000} # in each situation

use_our_vm
RUN=whois-$(random)
LABEL=live=$RUN
TARGET=x86_64-unknown-linux-gnu
WHO=10.64.0.200 # of the machine that is asked about
LOG=/var/lib/virtax/services/host/doorman/log
in_vm() { "$INFRA/vm.sh" ssh "$@"; }

machines=$(ids machine) # by itself, or a vx that fails would say "none"
[ -z "$machines" ] || die "somebody uses the VM: there are machines"
in_vm '! grep -q host_services ~/virtax/cluster.toml && [ ! -e ~/whois-live ]' ||
    die "there is a host service or a rest of an earlier run in the VM"

work=$(mktemp -d)
clean() {
    local code=$?
    trap - EXIT
    squeeze '' || code=1
    [ "$code" = 0 ] || tail -5 "$work/forks" >&2 || true
    rm -f "${work:?}"/{who_is,Dockerfile,going,raw}
    wait # for the loops that make forks
    remove_labelled "$LABEL" || remove_labelled "$LABEL" || code=1
    [ "$(in_vm bash -s <<'REMOTE'
set -euo pipefail
cd ~/virtax
if [ -e ~/whois-live/cluster.toml ]; then
    cp ~/whois-live/cluster.toml cluster.toml
    ./virtax-install up cluster.toml </dev/null >~/whois-live/up 2>&1 || { tail -5 ~/whois-live/up >&2; exit 1; }
fi
rm -f ~/whois-live/{cluster.toml,up}
if [ -d ~/whois-live ]; then rmdir ~/whois-live; fi
echo removed
REMOTE
    )" = removed ] || { say "still in the VM: a part of the host service"; code=1; }
    rm -f "${work:?}/forks"
    rmdir "${work:?}" || code=1
    [ "$code" = 0 ] && say "everything removed" || say "FAILED, see above"
    exit "$code"
}
trap clean EXIT

say "== build and install"
(cd "$ROOT" && RUSTFLAGS="-C target-feature=+crt-static" CARGO_BUILD_JOBS=4 \
    systemd-run --user --scope -q -p MemoryMax=6G nice -n 15 cargo build -q --release --locked -p doorman --example who_is --target "$TARGET")
built=$(cd "$ROOT" && cargo metadata --format-version 1 --no-deps | jq -er .target_directory)/$TARGET/release/examples/who_is
cp "$built" "${work:?}/who_is"
printf 'FROM scratch\nCOPY who_is /who_is\nENTRYPOINT ["/who_is"]\n' >"${work:?}/Dockerfile"
docker build -q -t "$VIRTAX_REGISTRY_PUSH/doorman:whois" "${work:?}" >/dev/null
docker push -q "$VIRTAX_REGISTRY_PUSH/doorman:whois" >/dev/null
[ "$(in_vm bash -s -- "$VIRTAX_REGISTRY" "$WHO" "$LOG" <<'REMOTE'
set -euo pipefail
mkdir -m 700 ~/whois-live
cd ~/virtax
cp cluster.toml ~/whois-live/cluster.toml
cat >>cluster.toml <<TOML

[[cluster.host_services]]
name = "doorman"
at = "10.64.255.201"
image = "$1/doorman:whois"
variables = { WHO = "$2" }
TOML
./virtax-install up cluster.toml </dev/null >~/whois-live/up 2>&1 || { tail -5 ~/whois-live/up >&2; exit 1; }
for _ in $(seq 50); do
    sudo grep -qs nobody "$3" && echo ready && exit
    sleep 0.2
done
sudo tail -5 "$3" >&2
REMOTE
)" = ready ] || die "the probe did not start"

fork() { # NAME [ADDRESS]
    local copy
    copy=$(vx disk copy "$frozen" --name "$1" --label "$LABEL" --json | made)
    vx disk wait "$copy" >/dev/null
    vx machine create "$copy" --point "$point" --name "$1" --label "$LABEL" \
        --net "eth0=$net${2:+:$2}" --egress eth0=none --wait --json | made
}
net=$(vx network create --name "$RUN" --label "$LABEL" --json | made)
boot=$(vx disk from-image "$VIRTAX_REGISTRY/busybox:1.37" --name "$RUN" --label "$LABEL" --json | made)
vx disk wait "$boot" >/dev/null
source=$(vx machine create "$boot" --name source --label "$LABEL" --cpus 4 --memory 256M \
    --net "eth0=$net:$WHO" --egress eth0=none --wait --json -- httpd -f -p 8080 | made)
point=$(vx machine capture "$source" --label "$LABEL" --json | made)
vx point wait "$point" >/dev/null
frozen=$(vx point get "$point" --json | jq -er '.disks[] | select(.name == "boot") | .disk')

# Time in ms, and in ns how long the worker's threads ran and how long they waited for a processor. Then
# the VM's ticks (1/100 s) in all, and those that this computer kept from it.
counters() {
    in_vm bash -s <<'REMOTE'
set -euo pipefail
worker=$(pgrep -f '^/usr/local/bin/virtax-worker --config')
echo "$(date +%s%3N) $(sudo cat /proc/"$worker"/task/*/schedstat | awk '{ r += $1; w += $2 } END { printf "%.0f %.0f", r, w }') \
$(awk '/^cpu / { print $2 + $3 + $4 + $5 + $6 + $7 + $8 + $9, $9 }' /proc/stat)"
REMOTE
}
rounds() { in_vm "sudo grep -c . $LOG"; }
: >"${work:?}/going"
spans=()
situation() { # NAME
    local from to until now
    from=$(counters)
    until=$(($(rounds) + ROUNDS))
    while now=$(rounds) && [ "$now" -lt "$until" ]; do sleep 1; done
    to=$(counters)
    spans+=("$1 $from $to $(cut -d ' ' -f 1 /proc/loadavg) $(free -m | awk '/^Mem/ { print $7 }')")
}
forks() { # makes forks, takes a point of each and removes them, until the file is gone
    local one its
    while [ -e "$work/going" ]; do
        one=$(fork "again-$1") && its=$(vx machine capture "$one" --label "$LABEL" --json | made) &&
            vx point wait "$its" >/dev/null && remove_machine "$one" && vx point remove "$its" >/dev/null ||
            { say "a fork failed"; return 1; }
    done 2>>"$work/forks"
}
# As if this computer were busy: all of the VM gets this much of it. Nobody else is slowed down.
squeeze() { systemctl --user set-property --runtime virtax-vm.service "CPUQuota=$1"; }

say "== measure, $ROUNDS rounds in each situation"
situation quiet
forks 1 & forks 2 &
situation forks
for name in busy-1 busy-2 busy-3; do
    busy=$(fork "$name")
    vx machine exec "$busy" --no-terminal --timeout 10s -- sh -c 'for i in 1 2 3 4; do while :; do :; done >/dev/null 2>&1 & done' >/dev/null
done
situation forks+busy
squeeze 200%
situation forks+busy+squeezed
squeeze ''
rm -f "${work:?}/going"
wait
situation busy

in_vm "sudo grep -a . $LOG" >"$work/raw"
mv "$work/raw" "$RAW"
printf '%s\n' "${spans[@]}" | sed 's/^/# /' >>"$RAW"

python3 - "$RAW" <<'PYTHON'
import sys

lines = open(sys.argv[1]).read().splitlines()
rows = [line.split() for line in lines if not line.startswith("#")]
for span in (line.split() for line in lines if line.startswith("#")):
    name = span[1]
    start, ran, waited, ticks, kept, end, ran2, waited2, ticks2, kept2, load, free = map(float, span[2:])
    inside = [[int(x) for x in row[:4]] for row in rows if start <= int(row[0]) <= end]
    print(f"\n{name}: {len(inside)} rounds in {(end - start) / 1000:.0f} s, load of this computer {load}, {free:.0f} MiB available")
    print(f"  this computer kept back {100 * (kept2 - kept) / (ticks2 - ticks):.1f} % of the VM's processor time")
    print(f"  the worker's threads ran {(ran2 - ran) / 1e6:.0f} ms and waited {(waited2 - waited) / 1e6:.0f} ms for a processor")
    print(f"  {'ms':10} {'middle':>8} {'99 of 100':>10} {'slowest':>8} {'over 500':>9}")
    for column, what in enumerate(["lag", "stand-in", "worker"], 1):
        took = sorted(row[column] / 1000 for row in inside)
        print(f"  {what:10} {took[len(took) // 2]:8.2f} {took[len(took) * 99 // 100]:10.2f} {took[-1]:8.2f} {sum(x > 500 for x in took):9}")
slow = sorted((row for row in rows if int(row[3]) > 100_000), key=lambda row: -int(row[3]))
print(f"\nover 100 ms: {len(slow)} of {len(rows)}. The slowest, with the lag and the stand-in just before:")
for time, lag, stand_in, took, said in slow[:10]:
    print(f"  {time}  worker {int(took) / 1000:.0f} ms ({said}), stand-in {int(stand_in) / 1000:.1f}, lag {int(lag) / 1000:.1f}")
PYTHON
