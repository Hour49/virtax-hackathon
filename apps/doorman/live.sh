#!/usr/bin/env bash
# The doorman on real virtax: L1 to L3 of tests/README.md, in the VM of infra/.
# Nobody else may be using the VM: a host service needs every machine asleep or
# stopped, so the script starts only when there is none. However it ends, it
# removes its machines, the host service, its secret and its stand-in.
#
# `control` is a stand-in that knows one rule: the pass "pass-of-ID" is good for
# machine ID only. That the real one refuses is not shown here.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../../infra/lib.sh"

use_our_vm
AT=10.64.255.201
PORT=9107
RUN=doorman-$(random)
LABEL=live=$RUN
TARGET=x86_64-unknown-linux-gnu
FILES=/var/lib/virtax/services/host/doorman
in_vm() { "$INFRA/vm.sh" ssh "$@"; }

[ -z "$(ids machine)" ] || die "somebody uses the VM: there are machines"
in_vm '! grep -q host_services ~/virtax/cluster.toml && [ ! -e ~/doorman-live ]' ||
    die "there is a host service or a rest of an earlier run in the VM"

context=$(mktemp -d)
clean() {
    local code=$?
    trap - EXIT
    [ "$code" = 0 ] || in_vm "sudo tail -5 $FILES/log" >&2 || true
    remove_labelled "$LABEL" || code=1
    # Back to the file as it was, which also ends the doorman and removes its files.
    [ "$(in_vm bash -s <<'REMOTE'
set -euo pipefail
cd ~/virtax
if [ -e ~/doorman-live/cluster.toml ]; then
    cp ~/doorman-live/cluster.toml cluster.toml
    ./virtax-install up cluster.toml </dev/null >~/doorman-live/up 2>&1 || { tail -5 ~/doorman-live/up >&2; exit 1; }
fi
sudo systemctl stop doorman-live-control 2>/dev/null || true
rm -f ~/doorman-live/{cluster.toml,up,key,control.py,calls.jsonl}
if [ -d ~/doorman-live ]; then rmdir ~/doorman-live; fi
echo removed
REMOTE
    )" = removed ] || { say "still in the VM: a part of the host service or the stand-in"; code=1; }
    if [ -n "${store:-}" ]; then vx secret remove "$store/key" >/dev/null && vx secret store remove "$store" >/dev/null || code=1; fi
    rm -f "${context:?}/doorman" "${context:?}/Dockerfile"
    rmdir "${context:?}"
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
trap clean EXIT

failed=0
expect() { # TEXT WANTED GOT
    if [ "$2" = "$3" ]; then say "    ok  $1"
    else say "FAILED  $1: wanted '$2', got '$3'"; failed=1; fi
}

say "== build and install"
(cd "$HERE/../.." && RUSTFLAGS="-C target-feature=+crt-static" CARGO_BUILD_JOBS=4 \
    systemd-run --user --scope -q -p MemoryMax=6G nice -n 15 cargo build -q --release --locked -p doorman --target "$TARGET")
built=$(cd "$HERE/../.." && cargo metadata --format-version 1 --no-deps | jq -er .target_directory)/$TARGET/release/doorman
cp "$built" "${context:?}/doorman"
printf 'FROM scratch\nCOPY doorman /doorman\nENTRYPOINT ["/doorman"]\n' >"${context:?}/Dockerfile"
docker build -q -t "$VIRTAX_REGISTRY_PUSH/doorman:live" "${context:?}" >/dev/null
docker push -q "$VIRTAX_REGISTRY_PUSH/doorman:live" >/dev/null

key=$(random)$(random)
store=$(printf %s "$key" | vx secret store create --name "$RUN" --label "$LABEL" --secret key=- --json | made)
in_vm "mkdir -m 700 ~/doorman-live && cat >~/doorman-live/key" <<<"$key"
in_vm 'cat >~/doorman-live/control.py' <<'PYTHON'
import json, os, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HOME = os.path.dirname(os.path.abspath(__file__))
KEY = open(HOME + "/key").read().strip()
LOG = open(HOME + "/calls.jsonl", "a", buffering=1)


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        named = [[name.lower(), value] for name, value in self.headers.items()]
        keys = [value for name, value in named if name == "x-doorman-key"]
        vm = [value for name, value in named if name == "x-vm-id"]
        passes = [value for name, value in named if name == "x-app-pass"]
        good = keys == [KEY] and (self.path.startswith("/loop/") or passes == ["pass-of-" + vm[0]])
        LOG.write(json.dumps({"path": self.path, "vm": vm, "key": keys == [KEY], "status": 200 if good else 403,
                              "headers": [pair for pair in named if pair[0] != "x-doorman-key"]}) + "\n")
        self.send_response(200 if good else 403)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def log_message(self, *_):
        pass


ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler).serve_forever()
PYTHON
# It must say so itself: `up` reads what is left of a script on its standard input.
[ "$(in_vm bash -s -- "$PORT" "$AT" "$VIRTAX_REGISTRY" "$store" <<'REMOTE'
set -euo pipefail
sudo systemd-run -q --collect --unit=doorman-live-control -p User=ubuntu python3 ~/doorman-live/control.py "$1"
cd ~/virtax
cp cluster.toml ~/doorman-live/cluster.toml
cat >>cluster.toml <<TOML

[[cluster.host_services]]
name = "doorman"
at = "$2"
image = "$3/doorman:live"
variables = { DOORMAN_CONTROL = "127.0.0.1:$1", DOORMAN_KEY = { store = "$4", name = "key" } }
TOML
./virtax-install up cluster.toml </dev/null >~/doorman-live/up 2>&1 || { tail -5 ~/doorman-live/up >&2; exit 1; }
for _ in $(seq 50); do
    sudo grep -qs ready /var/lib/virtax/services/host/doorman/log && echo ready && exit
    sleep 0.2
done
sudo journalctl -u virtax-worker -n 5 --no-pager >&2
REMOTE
)" = ready ] || die "the doorman did not start"

# What the worker really answers: `STATUS MESSAGE` for a failure, else the ID.
who_is() { # ADDRESS
    in_vm bash -s -- "$1" "$FILES" <<'REMOTE'
set -euo pipefail
socket=$(sudo cat /proc/"$(pgrep -f "^$2/files/doorman")"/cmdline | tr '\0' '\n' | sed -n 's/^--worker=//p')
answer=$(printf "\\x00\\x00\\x00\\x00\\x$(printf %02x $((${#1} + 2)))\\x0a\\x$(printf %02x ${#1})%s" "$1" |
    sudo curl -sS -i --http2-prior-knowledge --unix-socket "$socket" -H 'content-type: application/grpc' \
        -H 'te: trailers' --data-binary @- http://worker/virtax.cluster.Hosted/WhoIs | tr -d '\0\r')
# The trailers follow the message without a new line.
found() { LC_ALL=C grep -a -o "$1" <<<"$answer" | head -1; }
status=$(found 'grpc-status: [0-9]*' | cut -d ' ' -f 2)
if [ "$status" = 0 ]; then found 'mch_[0-9a-z]*'
else echo "$status $(found 'grpc-message: .*' | cut -d ' ' -f 2-)"; fi
REMOTE
}
NOBODY="5 no%20machine%20on%20this%20worker%20has%20this%20address"

inside() { local m=$1; shift; vx machine exec "$m" --no-terminal --timeout 10s -- "$@"; }
address() { vx machine get "$1" --json | jq -er '[.shape.devices[] | select(.kind == "net") | .address][0] // error("no address")'; }
capture() { # MACHINE
    local point
    point=$(vx machine capture "$1" --label "$LABEL" --json | made)
    vx point wait "$point" >/dev/null
    printf %s "$point"
}
fork() { # POINT NAME [ADDRESS]
    local copy frozen
    frozen=$(vx point get "$1" --json | jq -er '.disks[] | select(.name == "boot") | .disk')
    copy=$(vx disk copy "$frozen" --name "$2" --label "$LABEL" --json | made)
    vx disk wait "$copy" >/dev/null
    vx machine create "$copy" --point "$1" --name "$2" --label "$LABEL" \
        --net "eth0=$net${3:+:$3}" --egress eth0=none --wait --json | made
}
LIES='x-vm-id: impostor\r\nX-Vm-Id: another\r\nX-Doorman-Key: guess\r\nForwarded: for=10.0.0.9\r\nX-Forwarded-For: 10.0.0.9\r\n'
# The status that the machine gets for one request with this pass.
call() { # MACHINE PATH PASS
    inside "$1" sh -c "printf 'GET $2 HTTP/1.1\r\nHost: x\r\n${LIES}x-app-pass: $3\r\n\r\n' | nc -w 5 $AT 80 | head -1 | cut -d ' ' -f 2"
}
calls() { in_vm cat doorman-live/calls.jsonl; }
# Who called this path, as control was told, and with what answer.
heard() { calls | jq -r --arg path "$1" 'select(.path == $path) | "\(.vm | join("+")) \(.status)"'; }

say "== L1: two forks of one point, both calling all the time"
net=$(vx network create --name "$RUN" --label "$LABEL" --json | made)
boot=$(vx disk from-image "$VIRTAX_REGISTRY/busybox:1.37" --name "$RUN" --label "$LABEL" --json | made)
vx disk wait "$boot" >/dev/null
# It writes down every call it begins and how the call ended, under the name in /dev/shm/me.
loop='echo source >/dev/shm/me; touch /dev/shm/loop; n=0
while [ -e /dev/shm/loop ]; do
    me=$(cat /dev/shm/me); n=$((n + 1)); echo "begun $me $n" >>/dev/shm/calls
    s=$(printf "GET /loop/$me/$n HTTP/1.1\r\n\r\n" | timeout 5 nc '$AT' 80 | head -1 | cut -d " " -f 2)
    echo "ended $me $n ${s:-nothing}" >>/dev/shm/calls
done &
exec httpd -f -p 8080'
source=$(vx machine create "$boot" --name source --label "$LABEL" --cpus 1 --memory 256M \
    --net "eth0=$net" --egress eth0=none --wait --json -- sh -c "$loop" | made)
until inside "$source" grep -q "ended source .* 200" /dev/shm/calls; do sleep 0.2; done
point=$(capture "$source")
one=$(fork "$point" one)
two=$(fork "$point" two)
inside "$one" sh -c 'echo one >/dev/shm/me'
inside "$two" sh -c 'echo two >/dev/shm/me'
expect "fork 1 is told apart, its lies are not passed on" 200 "$(call "$one" /l1/one "pass-of-$one")"
expect "fork 2 is told apart, its lies are not passed on" 200 "$(call "$two" /l1/two "pass-of-$two")"
expect "control heard fork 1" "$one 200" "$(heard /l1/one)"
expect "control heard fork 2" "$two 200" "$(heard /l1/two)"
expect "the worker names fork 1" "$one" "$(who_is "$(address "$one")")"
expect "the worker names fork 2" "$two" "$(who_is "$(address "$two")")"
sleep 5 # a call that a fork inherited in the middle ends by then
for m in "$source" "$one" "$two"; do inside "$m" rm /dev/shm/loop; done
sleep 1
for m in "$source" "$one" "$two"; do
    say "        $m: $(inside "$m" awk '{ if ($1 == "begun") b[$2]++; else e[$2 " " $4]++ }
        END { for (k in b) printf "begun as %s %d; ", k, b[k]; for (k in e) printf "ended as %s %d; ", k, e[k] }' /dev/shm/calls)"
done
expect "no call in a loop has the wrong machine or something of the caller's" "" "$(calls | jq -r --arg s "$source" --arg a "$one" --arg b "$two" '
    ({source: [$s, $a, $b], one: [$a], two: [$b]}) as $may
    | select((.path | startswith("/loop/")) and (.vm[0] as $vm | $may[.path / "/" | .[2]] | index($vm) | not) or (.vm | length) != 1
        or (.key | not) or ([.headers[] | select(.[0] == "forwarded" or (.[0] | startswith("x-forwarded")))] | length) > 0)')"
say "        control heard $(calls | jq -s --arg s "$source" '[.[] | select(.path | startswith("/loop/"))] | "\(length) calls of the loops, \(map(select((.path | startswith("/loop/source/")) and .vm[0] != $s)) | length) of them by a fork under the name it had at the point"' -r)"

say "== L2: another machine gets the address"
point=$(capture "$source")
a=$(fork "$point" a)
at=$(address "$a")
expect "A gets its data" 200 "$(call "$a" /l2/a "pass-of-$a")"
remove_machine "$a"
b=$(fork "$point" b "$at")
expect "B has the address of A" "$at" "$(address "$b")"
expect "B is refused with the pass of A" 403 "$(call "$b" /l2/b-replays "pass-of-$a")"
expect "control was told that it is B" "$b 403" "$(heard /l2/b-replays)"
expect "B gets its data with its own pass" 200 "$(call "$b" /l2/b "pass-of-$b")"
remove_machine "$b"
expect "nobody has the address now" "$NOBODY" "$(who_is "$at")"
expect "nobody has an address that was never given" "$NOBODY" "$(who_is 192.0.2.1)"
c=$(fork "$point" c "$at")
d=$(fork "$point" d)
expect "after a question in between, C is C" 200 "$(call "$c" /l2/c "pass-of-$c")"
expect "C is refused with the pass of B" 403 "$(call "$c" /l2/c-replays "pass-of-$b")"
expect "C is refused with the pass of D, which runs" 403 "$(call "$c" /l2/c-steals "pass-of-$d")"
expect "D is refused with the pass of C, which runs" 403 "$(call "$d" /l2/d-steals "pass-of-$c")"
vx machine hibernate "$c" --wait >/dev/null
expect "the worker knows no machine that sleeps" "$NOBODY" "$(who_is "$at")"
awake=$(fork "$point" awake)
expect "but nobody else gets its address" "" "$(address "$awake" | grep -Fx "$at" || true)"
remove_machine "$awake"
vx machine wake "$c" --wait >/dev/null
sleep 1
expect "C is still C after it slept" 200 "$(call "$c" /l2/c-awake "pass-of-$c")"
at=$(address "$d")
remove_machine "$d"
e=$(fork "$point" e)
say "        D had $at, and the next machine got $(address "$e") without asking for one"
expect "the next machine is refused with the pass of D" 403 "$(call "$e" /l2/e-replays "pass-of-$d")"
expect "control was told that it is the next one" "$e 403" "$(heard /l2/e-replays)"
remove_machine "$e"

say "== L3: half a request, and then another machine"
# It sends half, waits for a sign, and sends the rest on the same connection.
half() { # MACHINE PATH
    inside "$1" sh -c "rm -f /dev/shm/go /dev/shm/answer; (
        (printf 'GET $2 HTTP/1.1\r\nHost: x\r\nx-app-pass: pass-'; until [ -e /dev/shm/go ]; do sleep 0.05; done
         printf 'of-$1\r\n\r\n') | timeout 8 nc $AT 80 >/dev/shm/got; mv /dev/shm/got /dev/shm/answer) >/dev/null 2>&1 &"
    # The doorman asks for the first time when it accepts, so the connection has to be there.
    until in_vm ss -Htn state established src "$AT:80" | grep -q "$(address "$1")"; do sleep 0.1; done
    sleep 0.3
}
rest() { # MACHINE
    inside "$1" sh -c 'touch /dev/shm/go; until [ -e /dev/shm/answer ]; do sleep 0.05; done
        s=$(head -1 /dev/shm/answer | cut -d " " -f 2); echo ${s:-nothing}'
}
half "$c" /l3/same
sleep 1
expect "the same machine may send the rest later" 200 "$(rest "$c")"
at=$(address "$c")
half "$c" /l3/other
from=$(date +%s%N)
point=$(capture "$c") # with the open connection in its memory
remove_machine "$c"
f=$(fork "$point" f "$at")
expect "F has the address of C" "$at $f" "$(address "$f") $(who_is "$at")"
say "        open connections of $at at the doorman: $(in_vm ss -Htn state established src "$AT:80" | grep -c "$at" || true)"
got=$(rest "$f")
say "        $((($(date +%s%N) - from) / 1000000)) ms after the point, F sent the rest and got: $got"
expect "control never heard of it" "" "$(heard /l3/other)"
expect "a new connection of F works" 200 "$(call "$f" /l3/new "pass-of-$f")"

say "== the log of the doorman"
log=$(in_vm sudo cat "$FILES/log")
say "$log"
expect "F was refused for being another machine, not for being late" 1 "$(grep -c 'the address changed its machine' <<<"$log" || true)"
expect "neither the key nor anything of a request is in it" "" \
    "$(grep -F -e "$key" -e pass- -e /l1/ -e /l2/ -e /l3/ -e impostor <<<"$log" || true)"
[ "$failed" = 0 ]
