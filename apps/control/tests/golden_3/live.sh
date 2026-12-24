#!/usr/bin/env bash
# Golden path 3 on real virtax, in the VM of infra/:
#
#     live.sh             everything real. Nobody else may be using the VM
#     live.sh rehearse    without virtax and without the VM: about 10 seconds, needs Docker
#
# `control` (the program in live/, which has the switches) and Postgres run on this computer. The doorman
# runs in the VM as a host service, and reaches `control` at the VM's own 127.0.0.1 through an ssh tunnel.
# However it ends, it removes its machines, the host service, its secret, the tunnel and the database.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../../.." && pwd)
. "$ROOT/infra/lib.sh"
case "${1:-}" in
'') live=yes ;;
rehearse) live= ;;
*) die "usage: $0 [rehearse]" ;;
esac

AT=10.64.255.201 # the doorman's address, for every machine
PORT=9108        # `control` as the doorman sees it, in the VM
DATA=127.0.0.1:18109
RUN=golden3-$(random)
TARGET=x86_64-unknown-linux-gnu
POSTGRES=postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325
FILES=/var/lib/virtax/services/host/doorman
in_vm() { "$INFRA/vm.sh" ssh "$@"; }

work=$(mktemp -d)
store='' tunnel='' installs=''
clean() {
    local code=$?
    trap - EXIT
    docker rm -fv "$RUN-db" >/dev/null 2>&1 || true
    [ -z "$live" ] || clean_vm || code=1
    # The tunnel ends with its input, and ssh with it. A `kill` would only reach the script around it.
    if [ -n "$tunnel" ]; then exec {input}>&-; wait "$tunnel" || true; fi
    rm -f "${work:?}"/{doorman,Dockerfile,ledger,ledger-wal,ledger-shm,ledger-journal}
    rmdir "${work:?}" || code=1
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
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
    return "$failed"
}
trap clean EXIT

if [ -n "$live" ]; then
    use_our_vm
    machines=$(ids machine)
    [ -z "$machines" ] || die "somebody uses the VM: there are machines"
    in_vm '! grep -q host_services ~/virtax/cluster.toml && [ ! -e ~/golden3-live ] && [ ! -e ~/doorman-live ]' ||
        die "there is a host service or a rest of an earlier run in the VM"
fi

say "== build"
build() { (cd "$ROOT" && CARGO_BUILD_JOBS=4 systemd-run --user --scope -q -p MemoryMax=6G nice -n 15 cargo build -q --locked "$@"); }
build -p control --example golden-3-live
folder=$(cd "$ROOT" && cargo metadata --format-version 1 --no-deps | jq -er .target_directory)

say "== the database, with the invented school"
password=$(random)
docker run -d --rm --name "$RUN-db" --memory 512m -p 127.0.0.1::5432 -e POSTGRES_PASSWORD="$password" \
    "$POSTGRES" >/dev/null
export PGPASSWORD=$password
for _ in $(seq 100); do
    if docker exec -e PGPASSWORD "$RUN-db" psql -h 127.0.0.1 -U postgres -qAtc 'SELECT 1' >/dev/null 2>&1; then ready=yes; break; fi
    sleep 0.2
done
[ "${ready:-}" = yes ] || die "Postgres did not start"
db() { docker exec -i -e PGPASSWORD "$RUN-db" psql -h 127.0.0.1 -U postgres -qAt -v ON_ERROR_STOP=1 "$@" >/dev/null; }
db <"$ROOT/crates/adapters/postgres/src/v1/schema.sql"
{
    printf 'BEGIN;\n'
    for table in people classes parents assignments submissions messages extras; do
        printf "INSERT INTO %s SELECT * FROM jsonb_populate_recordset(NULL::%s, :'seed'::jsonb -> '%s');\n" "$table" "$table" "$table"
    done
    for table in assignments submissions messages; do
        printf "SELECT setval(pg_get_serial_sequence('%s', 'id'), (SELECT max(id) FROM %s));\n" "$table" "$table"
    done
    printf "INSERT INTO access (person, version, epoch, last_epoch) SELECT id, 'main', 1, 1 FROM people;\nCOMMIT;\n"
} | db -v seed="$(cat "$ROOT/contracts/seed.json")"
db_port=$(docker port "$RUN-db" 5432/tcp)

key=$(random)$(random)
export GOLDEN3_DATABASE_URL="host=127.0.0.1 port=${db_port##*:} user=postgres password=$password"
export GOLDEN3_DOORMAN_KEY=$key GOLDEN3_LEDGER=$work/ledger GOLDEN3_DATA=$DATA GOLDEN3_MARK=$RUN
program=$folder/debug/examples/golden-3-live

if [ -z "$live" ]; then
    say "== rehearsal: virtax is a fake, so this says nothing about it"
    GOLDEN3_IMAGE=class-app@sha256:$(printf 'a%.0s' {1..64}) timeout 60 "$program" rehearse
    exit
fi

say "== the images: the class app that asks the doorman, and the doorman"
RUSTFLAGS="-C target-feature=+crt-static" build --release -p doorman --target "$TARGET"
docker build -q -t "$RUN-app" "$ROOT/guests/class-app" >/dev/null
printf 'FROM %s\nENV APP_DATA_URL=http://%s\n' "$RUN-app" "$AT" |
    docker build -q -t "$VIRTAX_REGISTRY_PUSH/golden3:live" - >/dev/null
docker image rm "$RUN-app" >/dev/null
docker push -q "$VIRTAX_REGISTRY_PUSH/golden3:live" >/dev/null
types=application/vnd.oci.image.index.v1+json,application/vnd.oci.image.manifest.v1+json
types+=,application/vnd.docker.distribution.manifest.list.v2+json
types+=,application/vnd.docker.distribution.manifest.v2+json
digest=$(curl -fsSI -H "Accept: $types" "http://$VIRTAX_REGISTRY_PUSH/v2/golden3/manifests/live" |
    tr -d '\r' | sed -n 's/^docker-content-digest: //Ip')
[ -n "$digest" ] || die "the registry of the VM has no image"
export GOLDEN3_IMAGE=$VIRTAX_REGISTRY/golden3@$digest
cp "$folder/$TARGET/release/doorman" "${work:?}/doorman"
printf 'FROM scratch\nCOPY doorman /doorman\nENTRYPOINT ["/doorman"]\n' >"${work:?}/Dockerfile"
docker build -q -t "$VIRTAX_REGISTRY_PUSH/doorman:golden3" "${work:?}" >/dev/null
docker push -q "$VIRTAX_REGISTRY_PUSH/doorman:golden3" >/dev/null

say "== the doorman as a host service, and its way to control"
exec {input}> >(in_vm -o ExitOnForwardFailure=yes -R "127.0.0.1:$PORT:$DATA" 'cat >/dev/null')
tunnel=$!
store=$(printf %s "$key" | vx secret store create --name "$RUN" --label "yours=$RUN" --secret key=- --json | made)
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

say "== golden path 3 on virtax $(vx --version)"
timeout 600 "$program"
