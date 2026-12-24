#!/usr/bin/env bash
# What does a machine still know about somebody who has gone? We search ALL memory of a throwaway fork of it, so the machine
# itself never notices. A test only: it shows why one person's fork is never given to another, and that a fresh one is clean.
#
#     evidence/what-is-left/live.sh     in the VM of infra/, alone. 2 machines of 256 MiB
#
# It finds plain text only. Code that hides a text (turned round, encrypted) gets past.
set -euo pipefail

. "$(dirname "$0")/../live-run.sh"
begin what-is-left
IMAGE=class-app:what-is-left
alice=alice-$(random) canary=canary-$(random)

docker build -q -t "$VIRTAX_REGISTRY_PUSH/$IMAGE" "$ROOT/guests/class-app" >/dev/null
docker push -q "$VIRTAX_REGISTRY_PUSH/$IMAGE" >/dev/null
network=$(network_of all)
machine=$(machine_of app "$(disk_of app "$VIRTAX_REGISTRY/$IMAGE")" "$network" --cpus 1 --memory 256M)
tunnel_to "$machine" 80
# From outside, as our router does it. A command in the machine would leave the text there by itself.
page() { curl -s -m 10 -o /dev/null -w '%{http_code}' "http://$address$1" "${@:2}" || true; }
is_up() { [ "$(page /health)" = 200 ]; }
until_yes 200 "the app does not answer" is_up

inside() { v machine exec "$1" --no-terminal --timeout 60s -- "${@:2}"; } # MACHINE COMMAND...
# The text comes in two parts, or the search would find its own command.
search() { inside "$1" php -r "$(tail -n +2 "$EVIDENCE/what-is-left/scan.php")" "${2:0:1}" "${2:1}"; } # MACHINE TEXT
wrong=0 looks=0
look() { # WHAT WANTED(none|some|either)
    local point fork seen control got
    looks=$((looks + 1))
    point=$(point_of "look-$looks" "$machine")
    fork=$(machine_of "look-$looks" "$(disk_in "look-$looks" "$point")" "$network" --point "$point")
    seen=$(search "$fork" "$alice")
    # Can it see memory at all? This text is certainly there.
    inside "$fork" sh -c 'printf %s%s "$0" "$1" >/dev/shm/canary' "${canary:0:1}" "${canary:1}"
    control=$(search "$fork" "$canary")
    got=$(jq -r 'if .parts_not_read > 0 or .mib_read < 200 then "unsure" elif .found > 0 then "some" else "none" end' <<<"$seen")
    [ "$(jq -r '.found > 0' <<<"$control")" = true ] || got=blind
    case $2:$got in
    "$got:$got" | either:some | either:none) echo "    ok  $1: $got  $seen" ;;
    *) echo "FAILED  $1: wanted $2, got $got  $seen, and for a text that is there $control"; wrong=$((wrong + 1)) ;;
    esac
    remove_machine "$fork"
}

look "a fresh machine, Alice was never here" none
echo "Alice writes a message. The app says: $(page /messages --data-urlencode "text=$alice")"
look "right after her page" some
for _ in $(seq 200); do page /health >/dev/null; done
look "after 200 pages of others" either
echo "$looks looks, $wrong not as expected"
[ "$wrong" = 0 ]
