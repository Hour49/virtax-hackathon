# shellcheck shell=bash
# What golden path 3 and the start of `control` share on real virtax: images in the VM's registry, and the
# doorman as a host service in the VM. It reaches `control` on this computer at the VM's own 127.0.0.1,
# through an ssh tunnel. Source it after infra/lib.sh, with ROOT, RUN and `work` (an own folder) set.

AT=10.64.255.201 # the doorman's address, for every machine
PORT=9108        # `control` as the doorman sees it, in the VM
TARGET=x86_64-unknown-linux-gnu
FILES=/var/lib/virtax/services/host/doorman
in_vm() { "$INFRA/vm.sh" ssh "$@"; }

# Each commit into the ledger waits for the disk under `work`. On our desktop /tmp shares its disk with everything else
# (run 12 of golden path 2 failed there), so the folders of the runs are on the second one.
if [ -z "${TMPDIR:-}" ] && [ -d /data/virtax ]; then mkdir -p /data/virtax/tmp; export TMPDIR=/data/virtax/tmp; fi

store='' tunnel='' installs=''

# keep_output NAME ARGUMENT...: starts the script once more with these arguments, and keeps everything it says
# in a file of its own in RESULTS, also when it fails. In that second start it does nothing. BESIDE says in one line
# what else may run on this computer meanwhile. The second start finds the file in KEPT_OUTPUT.
RESULTS=${RESULTS:-evidence/golden-3/results}
keep_output() {
    if [ -n "${OUTPUT_IS_KEPT:-}" ]; then
        # Without these, bash can give the cleanup a 0 after ctrl+c, and a run that was cut off says that it passed.
        trap 'cut_off 129' HUP
        trap 'cut_off 130' INT
        trap 'cut_off 143' TERM
        return 0
    fi
    local file code=0 changed
    changed=$(git -C "$ROOT" status --porcelain -- . ":!$RESULTS" | head -1)
    mkdir -p "$ROOT/$RESULTS"
    file=$ROOT/$RESULTS/$1-$(date -u +%F-%H%M%S).txt
    {
        echo "command:  ${0#"$ROOT"/} ${*:2}"
        echo "commit:   $(git -C "$ROOT" rev-parse HEAD)${changed:+ with changes that are not committed}"
        echo "date:     $(date -u +%FT%TZ)"
        echo "virtax:   $(use_our_vm && vx version)"
        echo "computer: one server in a VM (nested, 8 processors, 8 GiB, kernel $(in_vm uname -r)) on a busy desktop PC"
        echo "          ($(sed -n 's/^model name\s*: //p' /proc/cpuinfo | head -1), load $(cut -d ' ' -f 1 /proc/loadavg) at the start). Times are not for publishing"
        echo "folder:   the run's own, with the ledger, was in ${TMPDIR:-/tmp} ($(df --output=source "${TMPDIR:-/tmp}" | tail -1))"
        echo "beside:   ${BESIDE:-nobody has written down what else ran on this computer}"
        echo
    } >"$file"
    # What ends the script also reaches `tee`. It has to stay until the cleanup is over, or that dies at its first word.
    OUTPUT_IS_KEPT=yes KEPT_OUTPUT=$file "$0" "${@:2}" 2>&1 | { trap '' INT TERM HUP; exec tee -a "$file"; } || code=${PIPESTATUS[0]}
    printf '\nended with: %s\n' "$code" >>"$file"
    say "${file#"$ROOT"/}"
    exit "$code"
}

# cut_off CODE: a signal came. It calls the script's `clean` itself, which gets CODE as $1 and finds it in $? too. Only
# `exit` is not enough: if the signal is the second one and `clean` has just begun, `exit` ends the script there, and
# machines stay behind.
cut_off() {
    nothing_stops_the_cleanup
    declare -F clean >/dev/null || exit "$1" # it has made nothing yet
    (exit "$1") || clean "$1"
}

# The first thing in a cleanup. Otherwise a second ctrl+c ends it in the middle, and machines stay behind.
nothing_stops_the_cleanup() { trap '' HUP INT TERM; }

nobody_uses_the_vm() {
    local machines
    machines=$(ids machine)
    [ -z "$machines" ] || die "somebody uses the VM: there are machines"
    in_vm '! grep -q host_services ~/virtax/cluster.toml && [ ! -e ~/golden3-live ] && [ ! -e ~/doorman-live ]' ||
        die "there is a host service or a rest of an earlier run in the VM"
}

build() {
    local capped=(systemd-run --user --scope -q -p MemoryMax=6G nice -n 15)
    [ -z "${CI:-}" ] || capped=() # a runner has no user session, and nobody else on it
    (cd "$ROOT" && CARGO_BUILD_JOBS=4 "${capped[@]}" cargo build -q --locked "$@")
}

# build_control EXAMPLE: the programs of `control` as somebody installs them, and this example beside them. Not in one
# command: an example turns the feature `offline` on, and then the programs would have the fakes in them.
build_control() {
    build -p control --example "$1"
    build -p control --bins
}

target_folder() { (cd "$ROOT" && cargo metadata --format-version 1 --no-deps | jq -er .target_directory); }

# push NAME:TAG: the local image goes into the VM's registry. Prints how virtax names exactly this one.
push() {
    local types digest
    docker push -q "$VIRTAX_REGISTRY_PUSH/$1" >/dev/null
    types=application/vnd.oci.image.index.v1+json,application/vnd.oci.image.manifest.v1+json
    types+=,application/vnd.docker.distribution.manifest.list.v2+json
    types+=,application/vnd.docker.distribution.manifest.v2+json
    digest=$(curl -fsSI -H "Accept: $types" "http://$VIRTAX_REGISTRY_PUSH/v2/${1%:*}/manifests/${1#*:}" |
        tr -d '\r' | sed -n 's/^docker-content-digest: //Ip')
    [ -n "$digest" ] || die "the registry of the VM has no image $1"
    printf '%s/%s@%s' "$VIRTAX_REGISTRY" "${1%:*}" "$digest"
}

# class_app NAME:TAG [FOLDER]: the class app that asks our doorman. Prints the same as `push`.
class_app() {
    docker build -q -t "$RUN-app" "$ROOT/guests/${2:-class-app}" >/dev/null
    printf 'FROM %s\nENV APP_DATA_URL=http://%s\n' "$RUN-app" "$AT" |
        docker build -q -t "$VIRTAX_REGISTRY_PUSH/$1" - >/dev/null
    docker image rm "$RUN-app" >/dev/null
    push "$1"
}

# doorman KEY DATA: DATA is the data address of `control` on this computer.
doorman() {
    local folder
    RUSTFLAGS="-C target-feature=+crt-static" build --release -p doorman --target "$TARGET"
    folder=$(target_folder)
    cp "$folder/$TARGET/release/doorman" "${work:?}/doorman"
    printf 'FROM scratch\nCOPY doorman /doorman\nENTRYPOINT ["/doorman"]\n' >"${work:?}/Dockerfile"
    docker build -q -t "$VIRTAX_REGISTRY_PUSH/doorman:golden3" "${work:?}" >/dev/null
    docker push -q "$VIRTAX_REGISTRY_PUSH/doorman:golden3" >/dev/null

    exec {input}> >(in_vm -o ExitOnForwardFailure=yes -R "127.0.0.1:$PORT:$2" 'cat >/dev/null')
    tunnel=$!
    store=$(printf %s "$1" | vx secret store create --name "$RUN" --label "yours=$RUN" --secret key=- --json | made)
    installs=yes
    [ "$(in_vm bash -s -- "$PORT" "$AT" "$VIRTAX_REGISTRY" "$store" <<'REMOTE'
set -euo pipefail
for _ in $(seq 50); do
    if ss -Htln "src 127.0.0.1:$1" | grep -q .; then open=yes; break; fi
    sleep 0.2
done
[ "${open:-}" = yes ] || { echo "the tunnel is not there" >&2; exit 1; }
mkdir -m 700 ~/golden3-live
cd ~/virtax
cp cluster.toml ~/golden3-live/cluster.toml
cat >>cluster.toml <<TOML

[[cluster.host_services]]
name = "doorman"
at = "$2"
image = "$3/doorman:golden3"
variables = { DOORMAN_CONTROL = "127.0.0.1:$1", DOORMAN_KEY = { store = "$4", name = "key" } }
TOML
./virtax-install up cluster.toml </dev/null >~/golden3-live/up 2>&1 || { tail -5 ~/golden3-live/up >&2; exit 1; }
for _ in $(seq 50); do
    sudo grep -qs ready /var/lib/virtax/services/host/doorman/log && echo ready && exit
    sleep 0.2
done
sudo journalctl -u virtax-worker -n 5 --no-pager >&2
REMOTE
    )" = ready ] || die "the doorman did not start"
}

# Everything of this run, for the end of a script, whatever happened. `code` is how it ended.
clean_vm() {
    local failed=0
    [ "$code" = 0 ] || [ -z "$installs" ] || in_vm "sudo tail -5 $FILES/log" >&2 || true
    # The adapter's machines have its mark, everything else has our label. The machines go first: the
    # host service can only be changed when there is none.
    # One that was just starting can be back for a moment after the stop, so there is a second try.
    remove_labelled "yours=$RUN" || remove_labelled "yours=$RUN" || failed=1
    if [ -n "$installs" ]; then
        [ "$(in_vm bash -s <<'REMOTE'
set -euo pipefail
cd ~/virtax
if [ -e ~/golden3-live/cluster.toml ]; then
    cp ~/golden3-live/cluster.toml cluster.toml
    ./virtax-install up cluster.toml </dev/null >~/golden3-live/up 2>&1 || { tail -5 ~/golden3-live/up >&2; exit 1; }
fi
rm -f ~/golden3-live/{cluster.toml,up}
if [ -d ~/golden3-live ]; then rmdir ~/golden3-live; fi
echo removed
REMOTE
        )" = removed ] || { say "still in the VM: a part of the host service"; failed=1; }
    fi
    if [ -n "$store" ]; then
        vx secret remove "$store/key" >/dev/null && vx secret store remove "$store" >/dev/null ||
            { say "still there: the secret store $store"; failed=1; }
    fi
    # The tunnel ends with its input, and ssh with it. A `kill` would only reach the script around it.
    if [ -n "$tunnel" ]; then exec {input}>&-; wait "$tunnel" || true; fi
    return "$failed"
}
