#!/usr/bin/env bash
# The doorman on real virtax: L1 to L4 of tests/README.md, in the VM of infra/.
# Nobody else may be using the VM: a host service needs every machine asleep or
# stopped, so the script starts only when there is none. However it ends, it
# removes its machines, the host service, its secret and its stand-in.
#
# In L1 to L3, `control` is a stand-in that knows one rule: the pass "pass-of-ID"
# is good for machine ID only. After that, the real data endpoint and the real
# access check take its place, with real passes and a made-up school in memory
# (apps/control/examples/data_endpoint.rs).
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../../infra/lib.sh"

use_our_vm
AT=10.64.255.201
PORT=9107
DESK=9108 # where the script gets real passes
RUN=doorman-$(random)
LABEL=live=$RUN
TARGET=x86_64-unknown-linux-gnu
FILES=/var/lib/virtax/services/host/doorman
in_vm() { "$INFRA/vm.sh" ssh "$@"; }

machines=$(ids machine) # by itself, or a vx that fails would say "none"
[ -z "$machines" ] || die "somebody uses the VM: there are machines"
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
if [ -e ~/doorman-live/socket-back ]; then bash ~/doorman-live/socket-back; fi
cd ~/virtax
if [ -e ~/doorman-live/cluster.toml ]; then
    cp ~/doorman-live/cluster.toml cluster.toml
    ./virtax-install up cluster.toml </dev/null >~/doorman-live/up 2>&1 || { tail -5 ~/doorman-live/up >&2; exit 1; }
fi
sudo systemctl stop doorman-live-control 2>/dev/null || true
rm -f ~/doorman-live/{cluster.toml,up,key,control.py,calls.jsonl,data_endpoint,heard,socket-back}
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
    if [ "$2" = "$3" ]; then say "    ok  $1: wanted and got '$3'"
    else say "FAILED  $1: wanted '$2', got '$3'"; failed=1; fi
}

say "== build and install"
(cd "$HERE/../.." && RUSTFLAGS="-C target-feature=+crt-static" CARGO_BUILD_JOBS=4 \
    systemd-run --user --scope -q -p MemoryMax=6G nice -n 15 cargo build -q --release --locked -p doorman --target "$TARGET")
built=$(cd "$HERE/../.." && cargo metadata --format-version 1 --no-deps | jq -er .target_directory)/$TARGET/release/doorman
cp "$built" "${context:?}/doorman"
(cd "$HERE/../.." && RUSTFLAGS="-C target-feature=+crt-static" CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 \
    systemd-run --user --scope -q -p MemoryMax=6G nice -n 15 cargo build -q --locked -p control --example data_endpoint --target "$TARGET")
endpoint=${built%/release/doorman}/debug/examples/data_endpoint
printf 'FROM scratch\nCOPY doorman /doorman\nENTRYPOINT ["/doorman"]\n' >"${context:?}/Dockerfile"
docker build -q -t "$VIRTAX_REGISTRY_PUSH/doorman:live" "${context:?}" >/dev/null
docker push -q "$VIRTAX_REGISTRY_PUSH/doorman:live" >/dev/null

key=$(random)$(random)
store=$(printf %s "$key" | vx secret store create --name "$RUN" --label "$LABEL" --secret key=- --json | made)
in_vm "mkdir -m 700 ~/doorman-live && cat >~/doorman-live/key" <<<"$key"
# Gives the worker's socket its name back, if it has another one (see `socket`).
in_vm 'cat >~/doorman-live/socket-back' <<'REMOTE'
set -euo pipefail
cd ~/doorman-live
[ -e socket ] || exit 0
socket=$(cat socket)
sudo systemctl stop doorman-live-silent 2>/dev/null || true
if sudo test -S "${socket:?}.off"; then sudo mv -f "$socket.off" "$socket"; fi
rm -f socket
REMOTE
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
# "Running" is too early for a call: the fork still has the address of the machine it was copied from
# (docs/KNOWN.md), and the call gets lost before the doorman. So this returns when one got through.
fork() { # POINT NAME [ADDRESS]
    local new
    new=$(fork_now "$@")
    for _ in $(seq 20); do
        if inside "$new" sh -c "printf 'GET /new HTTP/1.1\r\nHost: x\r\n\r\n' | nc -w 1 $AT 80 | head -1 | grep -q ' 403 '"; then
            printf %s "$new"
            return
        fi
    done
    die "$new does not reach the doorman"
}
fork_now() { # POINT NAME [ADDRESS]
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
# Who called this path, as control was told, and with what answer. Nothing: nobody did.
heard() { calls | jq -r --arg path "$1" 'select(.path == $path) | "\(.vm | join("+")) \(.status)"' || echo no-answer; }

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
        or (.key | not) or ([.headers[] | select(.[0] == "forwarded" or (.[0] | startswith("x-forwarded")))] | length) > 0)' || echo no-answer)"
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
its=$(address "$awake")
expect "but nobody else gets its address" "" "$(grep -Fx "$at" <<<"$its" || true)"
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
# The doorman waits 5 seconds for a request. On a busy computer the next machine can need longer, and then
# nothing was tried, so it is done again. Only a try that was late before F was told to send the rest: after
# that it can be the doorman that is slow, or never answers, and then the checks below are red.
# The pause is for the log: one line in 10 seconds.
tried=no
for try in 1 2 3; do
    at=$(address "$c")
    half "$c" /l3/other
    from=$(date +%s%N)
    point=$(capture "$c") # with the open connection in its memory
    remove_machine "$c"
    f=$(fork_now "$point" "f$try" "$at")
    expect "F has the address of C" "$at $f" "$(address "$f") $(who_is "$at")"
    say "        open connections of $at at the doorman: $(in_vm ss -Htn state established src "$AT:80" | grep -c "$at" || true)"
    told=$((($(date +%s%N) - from) / 1000000))
    got=$(rest "$f")
    took=$((($(date +%s%N) - from) / 1000000))
    say "        F was told to send the rest $told ms after the first half, and $took ms after it F had got: $got"
    [ "$took" -lt 4500 ] || got="$got, too late"
    if [ "$took" -lt 4500 ] || [ "$told" -lt 3500 ]; then tried=yes; break; fi
    say "        too late to show anything"
    c=$f
    sleep 11
done
expect "control never heard of it" "" "$(heard /l3/other)"
if [ "$tried" = yes ]; then
    expect "F hears in time that it is refused" 403 "$got"
else
    say "NOT TESTED  half a request that another machine ends: F was too late in all three tries, so the line above shows nothing"
    failed=1
fi
expect "a new connection of F works" 200 "$(call "$f" /l3/new "pass-of-$f")"

say "== L2 again and L4: the real data endpoint, with real passes"
in_vm 'cat >~/doorman-live/data_endpoint && chmod 700 ~/doorman-live/data_endpoint' <"$endpoint"
[ "$(in_vm bash -s -- "$PORT" "$DESK" <<'REMOTE'
set -euo pipefail
sudo systemctl stop doorman-live-control
cd ~/doorman-live
sudo systemd-run -q --collect --unit=doorman-live-control -p User=ubuntu "$PWD/data_endpoint" "$PWD/key" "$PWD/heard" "$1" "$2" </dev/null
for _ in $(seq 50); do
    curl -s -o /dev/null "http://127.0.0.1:$2/" && echo ready && exit
    sleep 0.1
done
REMOTE
)" = ready ] || die "the real data endpoint did not start"
desk() { # QUESTION
    local said
    said=$(in_vm curl -sf -m 5 "http://127.0.0.1:$DESK/$1") && echo "$said"
}
heard_count() { in_vm 'wc -l <doorman-live/heard'; }
# The status, and the person that the answer is for.
me() { # MACHINE PASS
    local said
    said=$(inside "$1" sh -c "printf 'GET /v1/me HTTP/1.1\r\nHost: x\r\n${LIES}x-app-pass: $2\r\n\r\n' | nc -w 5 $AT 80" | tr -d '\r')
    printf '%s %s\n' "$(head -1 <<<"$said" | cut -d ' ' -f 2)" "$(sed '1,/^$/d' <<<"$said" | jq -r '.person.id // "nobody"')"
}
save() { # MACHINE PASS FORM PUPIL TEXT
    local body="{\"to\":\"teacher-1\",\"about_pupil\":\"$4\",\"text\":\"$5\"}"
    inside "$1" sh -c "printf 'POST /v1/messages HTTP/1.1\r\nHost: x\r\nx-app-pass: $2\r\nx-app-form-id: $3\r\nx-app-step: 1\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: ${#body}\r\n\r\n%s' '$body' |
        nc -w 5 $AT 80 | head -1 | cut -d ' ' -f 2"
}

a=$(fork "$point" real-a)
at=$(address "$a")
read -r pass_a form_a < <(desk "pass/$a/pupil-1")
expect "A reads as the person of its pass" "200 pupil-1" "$(me "$a" "$pass_a")"
expect "A saves" "201 1" "$(save "$a" "$pass_a" "$form_a" pupil-1 from-a) $(desk saved/from-a)"
remove_machine "$a"
b=$(fork "$point" real-b "$at")
expect "B has the address of A" "$at" "$(address "$b")"
expect "B is refused with the real pass of A, which is still good" "403 nobody" "$(me "$b" "$pass_a")"
expect "B saves nothing with it" "403 0" "$(save "$b" "$pass_a" "$form_a" pupil-1 stolen) $(desk saved/stolen)"
expect "control was told that it is B" "/v1/messages $b 403" "$(in_vm tail -1 doorman-live/heard)"
read -r pass_b form_b < <(desk "pass/$b/pupil-2")
expect "B reads as the person of its own pass" "200 pupil-2" "$(me "$b" "$pass_b")"
c=$(fork "$point" real-c)
read -r pass_c _ < <(desk "pass/$c/pupil-3")
expect "C is refused with the pass of B, which runs" "403 nobody" "$(me "$c" "$pass_b")"
expect "B is refused with the pass of C, which runs" "403 nobody" "$(me "$b" "$pass_c")"
vx machine hibernate "$b" --wait >/dev/null
vx machine wake "$b" --wait >/dev/null
sleep 1
expect "after it slept, B is still B" "200 pupil-2" "$(me "$b" "$pass_b")"
expect "and is still refused with the pass of A" "403 nobody" "$(me "$b" "$pass_a")"

# In the VM, past the doorman. The machine and the pass are right, only the key differs.
direct() { # KEY...
    in_vm bash -s -- "$PORT" "$b" "$pass_b" "$form_b" "$@" <<'REMOTE'
at=http://127.0.0.1:$1 machine=$2 pass=$3 form=$4; shift 4
keys=()
for key in "$@"; do
    [ "$key" != right ] || key=$(cat ~/doorman-live/key)
    keys+=(-H "x-doorman-key: $key")
done
ask() { curl -s -m 5 -o /dev/null -w '%{http_code}' "${keys[@]}" -H "x-vm-id: $machine" -H "x-app-pass: $pass" "$@"; }
echo "$(ask "$at/v1/me") $(ask -H "x-app-form-id: $form" -H 'x-app-step: 1' -H 'content-type: application/json; charset=utf-8' \
    -d '{"to":"teacher-1","about_pupil":"pupil-2","text":"direct"}' "$at/v1/messages")"
REMOTE
}
expect "control refuses without the key of the doorman" "403 403" "$(direct)"
expect "control refuses a wrong key" "403 403" "$(direct guess-guess-guess-guess-guess-guess)"
expect "control refuses the right key twice" "403 403" "$(direct right right)"
expect "control refuses a wrong key next to the right one" "403 403" "$(direct guess right)"
expect "none of that was saved" 0 "$(desk saved/direct)"
expect "with the right key, the same requests work" "200 201 1" "$(direct right) $(desk saved/direct)"

# C takes the address of B as a second one and calls from it, with the pass of B.
from() { # MACHINE ADDRESS PASS: the status, or "nothing" if the machine has asked and heard nothing
    inside "$1" sh -c "s=\$(printf 'GET /v1/me HTTP/1.1\r\nHost: x\r\nx-app-pass: $3\r\n\r\n' | nc -w 5 -s $2 $AT 80 2>&1 | head -1 | cut -d ' ' -f 2); echo \${s:-nothing}"
}
read -r pass_c2 _ < <(desk "pass/$c/pupil-4")
expect "C can choose the address that it calls from" 200 "$(from "$c" "$(address "$c")" "$pass_c2")"
before=$(heard_count)
inside "$c" ip address add "$(address "$b")/32" dev eth0
expect "but from the address of B it gets no answer" nothing "$(from "$c" "$(address "$b")" "$pass_b" || true)"
expect "control never heard of it" "$before" "$(heard_count)"
inside "$c" ip address del "$(address "$b")/32" dev eth0
expect "with its own address, C is C" "200 pupil-4" "$(me "$c" "$pass_c2")"
expect "B still gets its data" "200 pupil-2" "$(me "$b" "$pass_b")"

# The worker does not answer: its socket has another name for a moment. `silent` puts one in its place
# that never says anything. The cleaning up puts it back if the script ends in between.
socket() { # off|silent|on
    in_vm bash -s -- "$1" "$FILES" <<'REMOTE'
set -euo pipefail
cd ~/doorman-live
case $1 in
on) bash socket-back ;;
*)
    socket=$(sudo cat /proc/"$(pgrep -f "^$2/files/doorman")"/cmdline | tr '\0' '\n' | sed -n 's/^--worker=//p')
    printf '%s' "${socket:?}" >socket
    sudo mv "$socket" "$socket.off"
    ;;
esac
[ "$1" = silent ] || exit 0
sudo systemd-run -q --collect --unit=doorman-live-silent python3 -c 'import socket, sys, os, time
listener = socket.socket(socket.AF_UNIX)
listener.bind(sys.argv[1])
os.chmod(sys.argv[1], 0o666)
listener.listen(64)
time.sleep(600)' "$socket"
until sudo test -S "$socket"; do sleep 0.1; done
REMOTE
}
before=$(heard_count)
socket off
expect "without the first answer of the worker, B is refused" "403 nobody" "$(me "$b" "$pass_b")"
socket on
expect "with the worker back, B gets its data" "200 pupil-2" "$(me "$b" "$pass_b")"
expect "control heard only the second one" $((before + 1)) "$(heard_count)"
half "$b" /l4/half
sleep 1 # the first answer comes within half a second, or never
socket off
expect "without the second answer of the worker, B is refused" 403 "$(rest "$b")"
expect "control never heard of it" $((before + 1)) "$(heard_count)"
socket on
expect "and B gets its data again" "200 pupil-2" "$(me "$b" "$pass_b")"

# The app must be able to tell "refused" from "don't know", also when it is still sending.
# Each request waits up to 5 seconds, so all of them up to 25. With less time than that for the command, a doorman
# that hangs would look like a command that was cut off. But more than 10 seconds are still too long.
answers() { # MACHINE BYTES: what 20 requests with so long a body get, four at a time
    local from counted took
    from=$(date +%s%N)
    counted=$(vx machine exec "$1" --no-terminal --timeout 30s -- sh -c "head -c $2 /dev/zero | tr '\\0' x >/dev/shm/body
        for four in 1 2 3 4 5; do
            for one in 1 2 3 4; do
                { s=\$({ printf 'POST /l4/silent HTTP/1.1\r\nHost: x\r\nContent-Length: $2\r\n\r\n'; cat /dev/shm/body; } |
                    nc -w 5 $AT 80 | head -1 | cut -d ' ' -f 2); echo \${s:-nothing}; } &
            done; wait
        done" | sort | uniq -c | xargs) || true
    took=$((($(date +%s%N) - from) / 1000000))
    [ "$took" -lt 10000 ] || counted="$counted, but after $took ms"
    echo "$counted"
}
before=$(heard_count)
socket silent
expect "a worker that never answers: 20 requests hear that we were too slow, and not that they are refused" "20 504" "$(answers "$b" 0)"
expect "20 requests of 1,000,000 bytes too" "20 504" "$(answers "$b" 1000000)"
expect "control never heard of them" "$before" "$(heard_count)"
socket on
expect "with the worker back, B gets its data once more" "200 pupil-2" "$(me "$b" "$pass_b")"

say "== the log of the doorman"
log=$(in_vm sudo cat "$FILES/log")
say "$log"
if [ "$tried" = yes ]; then
    expect "F was refused for being another machine, not for being late" 1 "$(grep -c 'the address changed its machine' <<<"$log" || true)"
fi
expect "neither the key nor anything of a request is in it" "" \
    "$(grep -F -e "$key" -e "$pass_a" -e "$pass_b" -e "$pass_c" -e /v1/ -e /l4/ -e pass- -e /l1/ -e /l2/ -e /l3/ -e impostor <<<"$log" || true)"
[ "$failed" = 0 ]
