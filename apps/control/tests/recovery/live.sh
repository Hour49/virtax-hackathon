#!/usr/bin/env bash
# The recovery after a crash on real virtax, in the VM of infra/. `kill -9` ends the program in the middle
# of a fork, of a publish and of a removal. After one pass of a new start, virtax must have exactly what the
# ledger names. What belongs to others must be as before.
#
# What is there is asked with `vx`, and not with the code that is tried here.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../../.." && pwd)
. "$ROOT/infra/lib.sh"

use_our_vm
RUN=recovery-$(random)
FOREIGN=recovery-foreign=$RUN
work=$(mktemp -d)
marks=()
clean() {
    local code=$? mark
    trap - EXIT
    for mark in "${marks[@]}"; do remove_labelled "yours=$mark" || code=1; done
    remove_labelled "$FOREIGN" || code=1
    rm -f "${work:?}"/{ours,neighbour,ours-journal,neighbour-journal,said}
    rmdir "${work:?}" || code=1
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
trap clean EXIT

say "== build"
capped=(systemd-run --user --scope -q -p MemoryMax=6G nice -n 15)
[ -z "${CI:-}" ] || capped=()
(cd "$ROOT" && CARGO_BUILD_JOBS=4 "${capped[@]}" cargo build -q --locked -p control --example recovery-live)
program=$(cd "$ROOT" && cargo metadata --format-version 1 --no-deps | jq -er .target_directory)/debug/examples/recovery-live
docker build -q -t "$VIRTAX_REGISTRY_PUSH/recovery:live" "$ROOT/guests/class-app" >/dev/null
docker push -q "$VIRTAX_REGISTRY_PUSH/recovery:live" >/dev/null
types=application/vnd.oci.image.index.v1+json,application/vnd.oci.image.manifest.v1+json
types+=,application/vnd.docker.distribution.manifest.list.v2+json
types+=,application/vnd.docker.distribution.manifest.v2+json
digest=$(curl -fsSI -H "Accept: $types" "http://$VIRTAX_REGISTRY_PUSH/v2/recovery/manifests/live" |
    tr -d '\r' | sed -n 's/^docker-content-digest: //Ip')
[ -n "$digest" ] || die "the registry of the VM has no image"
export RECOVERY_IMAGE=$VIRTAX_REGISTRY/recovery@$digest RECOVERY_FOLDER=$work RECOVERY_NAME=$RUN

checks=0 failed=0
expect() { # TEXT WANTED GOT
    checks=$((checks + 1))
    if [ "$2" = "$3" ]; then echo "    ok  $1: wanted and got '$3'"; else echo "FAILED  $1: wanted '$2', got '$3'"; failed=$((failed + 1)); fi
}
there() { # LABEL: every ID with it
    local kind
    for kind in machine point disk network; do ids "$kind" --label "$1"; done | sed '/^$/d' | sort
}
known() { timeout 20 "$program" known | sort -u; }
left_over() { comm -13 <(known) <(there "yours=${marks[0]}"); }
missing() { comm -23 <(known) <(there "yours=${marks[0]}"); }
others() { there "yours=${marks[1]}"; there "$FOREIGN"; }
one_pass() { timeout 100 "$program" pass; }
the_same() { # WHAT
    expect "$1: virtax has nothing that the ledger does not name" "$database_point" "$(left_over)"
    expect "$1: and everything that it names" "" "$(missing)"
    expect "$1: what belongs to others is as before" "$others_before" "$(others)"
}

# Before anything is made, so that everything can be removed whatever happens.
answer=$(timeout 20 "$program" marks)
mapfile -t marks <<<"$answer"
expect "two ledgers with the same settings have two marks" 2 "$(printf '%s\n' "${marks[@]}" | grep "^$RUN\." | sort -u | wc -l)"

say "== a live database, a release, a version and a fork"
since=$SECONDS
timeout 170 "$program" set-up
timeout 20 "$program" neighbour
vx network create --name "$RUN" --label "$FOREIGN" --json >/dev/null
# With our label and another value.
vx network create --name "$RUN" --label "$FOREIGN" --label "yours=$RUN" --json >/dev/null
others_before=$(others)
expect "others have a disk and three networks" 4 "$(wc -l <<<"$others_before")"
# Nobody names the point of the live database, and nobody may remove it: an update could go back to it.
of_database=(--label "yours=${marks[0]}" --label yours-operation=the-live-database)
database_point=$(ids point "${of_database[@]}")
database=$(ids machine "${of_database[@]}")
[ -n "$database_point" ] && [ -n "$database" ] || die "there is no live database"
expect "the school's machine, disk and network are left over" 3 "$(left_over | grep -cv "^$database_point$")"
say "        $((SECONDS - since)) s"
one_pass
the_same "at the start"

for part in fork publish publish-unsaved removal; do
    say "== kill -9 in the middle: $part"
    since=$SECONDS
    "$program" "$part" >"$work/said" &
    pid=$!
    for _ in $(seq 600); do
        if grep -q stopped "$work/said"; then stopped=yes; break; fi
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.1
    done
    [ "${stopped:-}" = yes ] || die "$part did not get there"
    stopped=''
    kill -9 "$pid"
    wait "$pid" 2>/dev/null || true
    left=$(left_over | grep -v "^$database_point$" || true)
    say "        left on virtax: $(xargs <<<"$left")"
    if [ "$part" = removal ]; then
        # The row is `Gone` before its disk and its network are.
        expect "$part: the machine is gone, its disk and its network are left over" "dsk net" "$(cut -d _ -f 1 <<<"$left" | xargs)"
    else
        expect "$part: something is left over" yes "$([ -n "$left" ] && echo yes)"
    fi
    one_pass
    the_same "$part"
    say "        $((SECONDS - since)) s"
done
expect "in the end, the live database is the only machine" "$database" "$(ids machine --label "yours=${marks[0]}")"

echo "$checks checks, $failed failed"
[ "$failed" = 0 ]
