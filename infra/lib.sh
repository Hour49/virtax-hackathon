# shellcheck shell=bash
# What the scripts share. The rule behind it: a question that got no answer is
# an error, and never "there is nothing".

# Without this, bash forgets `set -e` inside $(...).
shopt -s inherit_errexit

INFRA=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

say() { printf '%s\n' "$*" >&2; }
die() { say "error: $*"; exit 1; }

# Address, key and tools of our own VM. It replaces what the caller's shell has,
# which may belong to another cluster.
use_our_vm() {
    local settings
    settings=$("$INFRA/vm.sh" env) || die "no settings of our VM"
    eval "$settings"
}

# list KIND [FLAG...]: one line for each thing, its id and, for a machine, the
# phase it is in and the phase that is wanted of it. Fails if vx fails, or if
# its answer is not one complete list.
list() {
    local answer
    answer=$(vx "$1" list "${@:2}" --json) || return 1
    jq -rs 'if length == 1 and ([.[0][]? | arrays] | length) == 1
        then .[0][] | arrays | .[] | [.id // error("a thing without an id"), .phase // empty, .wanted // empty] | join(" ")
        else error("not a list") end' <<<"$answer"
}

ids() { # KIND [FLAG...]
    local lines
    lines=$(list "$@") || return 1
    cut -d ' ' -f 1 <<<"$lines"
}

# The id in what `vx ... --json` says it made.
made() { jq -er .id; }

random() { # 16 random hexadecimal digits
    local digits
    digits=$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')
    [ "${#digits}" = 16 ] || die "no random number"
    printf '%s' "$digits"
}

remove_machine() {
    vx machine stop "$1" --force --wait >/dev/null 2>&1 || true # one that sleeps cannot stop
    vx machine remove "$1" --disks all >/dev/null
}

# Removes everything with this label. Says what it could not list or remove, and
# fails then.
remove_labelled() { # LABEL
    local kind found id pid pids failed=0
    for kind in machine point disk network; do
        if ! found=$(ids "$kind" --label "$1"); then
            say "cannot list what is left: $kind, label $1"
            failed=1
            continue
        fi
        pids=()
        for id in $found; do
            if [ "$kind" = machine ]; then
                { remove_machine "$id" || { say "still there: $id"; false; }; } &
                pids+=($!)
            else
                vx "$kind" remove "$id" >/dev/null || { say "still there: $id"; failed=1; }
            fi
        done
        for pid in "${pids[@]}"; do wait "$pid" || failed=1; done
    done
    return "$failed"
}

# However the script ends, its things are removed. If that fails, so does it.
remove_at_exit() { # LABEL
    AT_EXIT=$1
    trap at_exit EXIT
}
at_exit() {
    local code=$?
    remove_labelled "$AT_EXIT" || code=1
    exit "$code"
}
