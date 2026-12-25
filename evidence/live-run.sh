# shellcheck shell=bash
# The begin and the end of the live scripts in power-cuts/ and what-is-left/. Source it, then call `begin`.
# It needs the VM of infra/, and nobody else may be using it.
#
# However a script ends, also by ctrl+c or `kill`, everything that it made on virtax and in Docker is removed. Only
# `kill -9` can't be caught: for that, the first lines of the output say how to remove it by hand.

EVIDENCE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd "$EVIDENCE/.." && pwd)
. "$ROOT/infra/lib.sh"

# begin NAME: sets RUN and LABEL (for all that is made), and WORK, a new folder for the raw numbers, which stays.
# From here on, everything that is said also goes into a file in evidence/NAME/results.
begin() {
    local file changed machines
    changed=$(git -C "$ROOT" status --porcelain -- . ":!evidence/$1/results" | head -1)
    use_our_vm
    RUN=$1-$(random) LABEL=evidence=$RUN
    WORK=$(mktemp -d)
    mkdir -p "$EVIDENCE/$1/results"
    file=$EVIDENCE/$1/results/$(date -u +%F-%H%M%S).txt
    # Ctrl+c also reaches `tee`. It has to stay until the end, or the cleanup would write to nobody and die.
    exec </dev/null > >(trap '' INT TERM HUP && exec tee "$file") 2>&1
    writer=$!
    exec {said}>&1 # for the_end: the script can be cut off while its output goes somewhere else, as in `in_background ... >FILE`
    # Not `exit 130`: a second ctrl+c, before the_end ignores it, would then end the script without a cleanup.
    trap 'the_end 129' HUP
    trap 'the_end 130' INT
    trap 'the_end 143' TERM
    trap the_end EXIT
    echo "command:  ${0#"$ROOT"/}"
    echo "commit:   $(git -C "$ROOT" rev-parse HEAD)${changed:+ with changes that are not committed}"
    echo "date:     $(date -u +%FT%TZ)"
    echo "virtax:   $(vx version | head -1)"
    echo "computer: one server in a VM (nested, kernel $("$INFRA/vm.sh" ssh uname -r)) on a busy desktop PC"
    echo "          ($(sed -n 's/^model name\s*: //p' /proc/cpuinfo | head -1), load $(cut -d ' ' -f 1 /proc/loadavg) at the start). Times are not for publishing"
    echo "raw:      $WORK"
    echo "by hand:  bash -c '. infra/lib.sh; use_our_vm; remove_labelled $LABEL'    (only after kill -9)"
    echo
    machines=$(ids machine) # by itself, or a vx that fails would say "none"
    [ -z "$machines" ] || die "somebody uses the VM: there are machines"
}

# In a process group of its own: ctrl+c doesn't reach it, and `the_end` ends all of it, with what it has started.
# Its process is $!. Bash knows the job from its first moment on; a list of our own would miss one that is just starting.
in_background() {
    set -m
    "$@" &
    set +m
}

# end_of PROCESS...: ends these, with all that they have started, and waits until they are gone.
end_of() {
    local job
    for job in "$@"; do kill -TERM -- "-$job" 2>/dev/null || true; done
    for job in "$@"; do
        for _ in $(seq 50); do kill -0 -- "-$job" 2>/dev/null || continue 2; sleep 0.1; done
        kill -KILL -- "-$job" 2>/dev/null || true
    done
}

the_end() { # [CODE]: the exit code after a signal
    local code=${1:-$?} try left=unknown containers
    trap '' HUP INT TERM PIPE # once it cleans up, nothing stops it
    trap - EXIT
    set +e +m # cut off inside of `in_background`, job control is still on, and an older bash then reports each job that ends
    exec >&"$said" 2>&1
    echo "== cleanup"
    end_of $(jobs -rp)
    # `docker run --rm` removes a container that ends. One that never started is removed by `prune`.
    docker ps -q --filter "label=$LABEL" | xargs -r docker kill >/dev/null
    docker container prune -f --filter "label=$LABEL" >/dev/null
    # A call that was cut off can still make its thing. So it looks until twice in a row there is nothing.
    for try in $(seq 10); do
        if [ "$left" = nothing ] && nothing_left; then left='nothing, twice'; break; fi
        if nothing_left; then left=nothing; else left=something; remove_labelled "$LABEL"; fi
        sleep 2
    done
    if [ "$left" != 'nothing, twice' ]; then
        echo "STILL THERE after $try tries, with the label $LABEL"
        code=1
    fi
    if ! containers=$(docker ps -aq --filter "label=$LABEL"); then
        echo "NOBODY KNOWS if there are still containers with the label $LABEL: docker gave no answer"
        code=1
    elif [ -n "$containers" ]; then
        echo "STILL THERE: containers with the label $LABEL"
        code=1
    fi
    [ "$code" = 0 ] && echo "as expected, everything removed" || echo "NOT as expected, see above"
    printf '\nended with: %s\n' "$code"
    exec >/dev/null 2>&1 {said}>&-
    for _ in $(seq 50); do kill -0 "$writer" || break; sleep 0.1; done
    exit "$code"
}

nothing_left() {
    local kind found
    for kind in machine point disk network; do
        found=$(ids "$kind" --label "$LABEL") || return 1 # no answer is not "nothing"
        [ -z "$found" ] || return 1
    done
}

# until_yes TIMES WHAT COMMAND...: asks again every 0.1 s until the command succeeds.
until_yes() {
    local times=$1 what=$2
    shift 2
    for _ in $(seq "$times"); do
        if "$@" 2>/dev/null; then return; fi
        sleep 0.1
    done
    die "$what"
}

# The same group as the script, so that ctrl+c ends it too. Without a limit, a machine that dies is waited for for ever.
v() { timeout --foreground 90 vx "$@"; }

# Each prints the id of what it made. NAME is for people, and no two things of a kind may have the same.
network_of() { v network create --name "$RUN-$1" --label "$LABEL" --json | made; } # NAME
disk_of() { # NAME IMAGE
    local disk
    disk=$(v disk from-image "$2" --name "$RUN-$1" --label "$LABEL" --json | made)
    v disk wait "$disk" >/dev/null
    printf %s "$disk"
}
point_of() { # NAME MACHINE
    local point
    point=$(v machine capture "$2" --name "$RUN-$1" --label "$LABEL" --json | made)
    v point wait "$point" >/dev/null
    printf %s "$point"
}
disk_in() { # NAME POINT: a copy of the disk that was frozen in the point
    local frozen copy
    frozen=$(v point get "$2" --json | jq -er '.disks[] | select(.name == "boot") | .disk')
    copy=$(v disk copy "$frozen" --name "$RUN-$1" --label "$LABEL" --json | made)
    v disk wait "$copy" >/dev/null
    printf %s "$copy"
}
machine_of() { # NAME DISK NETWORK FLAG...
    v machine create "$2" --name "$RUN-$1" --label "$LABEL" --net "eth0=$3" --egress eth0=none --wait --json "${@:4}" | made
}
tunnel_to() { # MACHINE PORT: sets `address`
    in_background vx machine tunnel "$1" "$2" --listen 127.0.0.1:0 >"$WORK/tunnel" 2>&1
    until_yes 50 "no tunnel" grep -qE '127\.0\.0\.1:[0-9]+' "$WORK/tunnel"
    address=$(grep -oE '127\.0\.0\.1:[0-9]+' "$WORK/tunnel" | head -1)
}
