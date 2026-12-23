#!/usr/bin/env bash
# Tests the scripts without a VM, with the fakes of test-fakes.py. Above all: a
# question that got no answer must never pass for "there is nothing".
#
#     test.sh [DIRECTORY]   DIRECTORY holds the scripts to test, this one if left out
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
UNDER_TEST=$(cd "${1:-$HERE}" && pwd)
ROOT=$(mktemp -d)
OLD_KEY='old-key-0123456789'

run() { # SCRIPT ARGS... : its exit code goes to $code, what it says to $FAKE/out
    code=0
    "$UNDER_TEST/$1" "${@:2}" >"$FAKE/out" 2>&1 </dev/null || code=$?
}
wrong() { echo "    $*"; bad=1; }
succeeds() { [ "$code" = 0 ] || wrong "ended with $code"; }
fails() { [ "$code" != 0 ] || wrong "ended with 0"; }
says() { grep -qF -- "$1" "$FAKE/out" || wrong "does not say: $1"; }
never_says() { ! grep -qF -- "$1" "$FAKE/out" || wrong "says: $1"; }
called() { grep -qE -- "$1" "$FAKE/log" || wrong "never called: $1"; }
never_called() { ! grep -qE -- "$1" "$FAKE/log" || wrong "called: $1"; }
machine() { # ID PHASE [WANTED]
    local old='{"things": {}, "count": 0}'
    [ ! -s "$FAKE/state.json" ] || old=$(<"$FAKE/state.json")
    jq -c --arg id "$1" --arg phase "$2" --arg wanted "${3:-$2}" \
        '.things[$id] = {id: $id, kind: "machine", phase: $phase, wanted: $wanted, label: null, net: "n", closed: true, address: "10.64.9.9", mark: null}' \
        <<<"$old" >"$FAKE/state.json"
}
phase() { jq -r --arg id "$1" '.things[$id].phase' "$FAKE/state.json"; }

# 1. A failed list must stop sleep-all, and with it the power-off.
sleep_all_works() { machine a running; machine b paused; run machines.sh sleep-all; succeeds
    [ "$(phase a) $(phase b)" = "hibernated hibernated" ] || wrong "not all asleep"; }
sleep_all_without_a_list() { machine a running; BREAK='machine list' run machines.sh sleep-all; fails; never_says "no machine is awake"; }
sleep_all_with_a_failed_list_of_the_running() { machine a running; BREAK='phase running|machine list --json' run machines.sh sleep-all; fails; never_says "no machine is awake"; }
sleep_all_with_an_empty_answer() { machine a running; MUTE='machine list' run machines.sh sleep-all; fails; never_says "no machine is awake"; }
sleep_all_when_one_stays_awake() { machine a running; MUTE='machine hibernate' run machines.sh sleep-all; fails; }
# A machine that was asked to wake still says "hibernated" for a while.
sleep_all_while_one_wakes() { machine a hibernated running; run machines.sh sleep-all; fails; never_says "no machine is awake"; }
sleep_all_when_one_is_woken_meanwhile() { machine a running; WOKEN=1 run machines.sh sleep-all; fails; }
stop_while_one_wakes() { machine a hibernated running; run vm.sh stop; fails; never_called 'ssh .*poweroff'; }
stop_works() { machine a running; run vm.sh stop; succeeds; called 'ssh .*poweroff'; [ "$(phase a)" = hibernated ] || wrong "not asleep"; }
stop_without_a_list() { machine a running; BREAK='machine list' run vm.sh stop; fails; never_called 'ssh .*poweroff'; }
stop_when_systemd_is_silent() { machine a running; BREAK='^systemctl' run vm.sh stop; fails; never_says "not running"; }

# 2. Always this VM, whatever the caller's shell has.
stop_with_a_foreign_key() { machine a running; VIRTAX_API=192.0.2.1 VIRTAX_API_KEY=foreign run vm.sh stop; succeeds
    called "key=$OLD_KEY api=127.0.0.1 vx machine hibernate"; never_called 'key=foreign.* vx '; }
try_with_a_foreign_key() { VIRTAX_API=192.0.2.1 VIRTAX_API_KEY=foreign run try.sh; never_called 'key=foreign.* vx '; called ' vx '; }
room_with_a_foreign_key() { VIRTAX_API=192.0.2.1 VIRTAX_API_KEY=foreign BREAK='network create' run room.sh; never_called 'key=foreign.* vx '; called ' vx '; }
settings_missing() { rm -f "${FAKE:?}/api-key"; VIRTAX_API_KEY=foreign run machines.sh sleep-all; fails; never_called ' vx '; }

# 3. The key is replaced by a complete one only, and stop needs it.
install_replaces_the_key() { run vm.sh install; succeeds; [ "$(<"$FAKE/api-key")" = new-key-0123456789 ] || wrong "not the new key"; }
install_without_an_answer() { BREAK='cat ~/virtax' run vm.sh install; fails; [ "$(<"$FAKE/api-key")" = "$OLD_KEY" ] || wrong "the old key is gone"; }
install_with_an_empty_answer() { MUTE='cat ~/virtax' run vm.sh install; fails; [ "$(<"$FAKE/api-key")" = "$OLD_KEY" ] || wrong "the old key is gone"; }
install_adds_the_sign_in_once() { run vm.sh install; run vm.sh install; succeeds
    [ "$(grep -c 'registry-credential create' "$FAKE/log")" = 1 ] || wrong "not added exactly once"; }
stop_without_the_key() { rm -f "${FAKE:?}/api-key"; run vm.sh stop; fails; never_called 'ssh .*poweroff'; }
stop_without_the_key_and_no_answer() { rm -f "${FAKE:?}/api-key"; BREAK='/var/lib/virtax' run vm.sh stop; fails; never_called 'ssh .*poweroff'; }
stop_before_virtax_is_installed() { rm -f "${FAKE:?}/api-key"; INSTALLED=no run vm.sh stop; succeeds; called 'ssh .*poweroff'; }

# 4. Two runs in the same second.
labels_differ() { # SCRIPT
    BREAK='disk from-image' run "$1"; BREAK='disk from-image' run "$1"
    [ "$(grep -oE 'network create.*--label [a-z]+=[^ ]+' "$FAKE/log" | grep -oE '[^ ]+$' | sort -u | wc -l)" = 2 ] || wrong "the same label twice"; }
try_labels() { labels_differ try.sh; }
room_labels() { labels_differ room.sh; }

# 5. The list of sleeping machines stays until each is awake or gone.
asleep() { machine a hibernated; machine b hibernated; printf 'a\nb\ngone\n' >"$FAKE/asleep"; }
kept() { [ -s "$FAKE/asleep" ] || wrong "the list is gone"; }
wake_all_works() { asleep; run machines.sh wake-all; succeeds; [ "$(phase a) $(phase b)" = "running running" ] || wrong "not all awake"
    [ ! -e "$FAKE/asleep" ] || wrong "the list is still there"; }
wake_all_without_a_list() { asleep; BREAK='machine list' run machines.sh wake-all; fails; kept; never_says "no machine to wake"; }
wake_all_with_an_empty_answer() { asleep; MUTE='machine list' run machines.sh wake-all; fails; kept; never_says "no machine to wake"; }
wake_all_when_one_fails() { asleep; BREAK='machine wake b' run machines.sh wake-all; fails; kept; }
wake_all_when_one_stays_asleep() { asleep; MUTE='machine wake b' run machines.sh wake-all; fails; kept; }

# 6. "Nothing left" needs an answer.
try_works() { run try.sh; succeeds; says "all checks passed"; [ "$(jq '.things | length' "$FAKE/state.json")" = 0 ] || wrong "something is left"; }
try_without_any_list() { BREAK=' list ' run try.sh; fails; never_says "ok  no machine left"; never_says "all checks passed"; says "cannot list"; }
try_with_empty_answers() { MUTE='network list' run try.sh; fails; never_says "ok  no network left"; says "cannot list"; }
try_when_sleep_loses_the_memory() { FORGETS=1 run try.sh; fails; says "FAILED  it still has its memory"; }
try_when_removing_fails() { BREAK='network remove' run try.sh; fails; says "still there"; }
room_works() { MOST=3 run room.sh; succeeds; says "before the forks: Memory: 8 GiB"; says "at once: 3; Memory: 8 GiB"; }
room_without_the_memory() { BREAK='node get' MOST=2 run room.sh; fails; }
room_without_the_memory_at_the_end() { LATER='node get' MOST=2 run room.sh; fails; says "before the forks: Memory"; }
room_without_any_list() { BREAK=' list ' MOST=2 run room.sh; fails; }

# 7. "Does not reach" needs a real address, and an answer of the machine.
try_without_the_address() { BREAK='machine get mac_9 ' run try.sh; called 'machine get mac_9 '; fails; never_says "ok  the source does not reach fork 2"; }
try_when_networks_leak() { LEAK=1 run try.sh; fails; never_says "ok  the source does not reach fork 2"; }
try_when_nothing_runs_in_machines() { BREAK='machine exec .*(wget|nc)' run try.sh; fails; never_says "ok  it does not reach the registry"
    never_says "ok  a fork with egress none"; }
room_with_another_error() { BREAK='machine create .*--point' run room.sh; fails; never_says "refused:"; }

one() { # CASE : prints its result, and says by its exit code whether it passed
    export FAKE=$ROOT/$1 VIRTAX_VM_DIR=$ROOT/$1 PATH=$ROOT/$1/bin:$PATH
    mkdir -p "$FAKE/bin"
    local name bad=0 code=0
    for name in vx ssh systemctl date sleep; do ln -s "$HERE/test-fakes.py" "$FAKE/bin/$name"; done
    echo "$OLD_KEY" >"$FAKE/api-key"
    touch "$FAKE/vm-runs" "$FAKE/log"
    "$1"
    if [ "$bad" = 0 ]; then echo "ok      $1"; else echo "FAILED  $1"; sed 's/^/      | /' "$FAKE/out" | tail -5; fi
    rm -f "${FAKE:?}"/bin/{vx,ssh,systemctl,date,sleep} "${FAKE:?}"/{api-key,api-key.new,asleep,state.json,log,out,vm-runs}
    rmdir "${FAKE:?}/bin" "${FAKE:?}"
    return "$bad"
}

mapfile -t cases < <(grep -oE '^(sleep_all|stop|try|room|settings|install|wake_all)_[a-z_]+\(\)' "$0" | tr -d '()')
passed=0
for ((at = 0; at < ${#cases[@]}; at += 8)); do # eight side by side
    pids=()
    for name in "${cases[@]:at:8}"; do (one "$name" >"$ROOT/$name.txt" 2>&1) & pids+=($!); done
    for pid in "${pids[@]}"; do if wait "$pid"; then passed=$((passed + 1)); fi; done
    for name in "${cases[@]:at:8}"; do cat "$ROOT/$name.txt"; rm -f "${ROOT:?}/$name.txt"; done
done
rmdir "$ROOT" || true
echo "$passed of ${#cases[@]} passed"
[ "$passed" = "${#cases[@]}" ]
