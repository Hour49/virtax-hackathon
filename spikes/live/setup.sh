#!/usr/bin/env bash
# Prepares the VM of infra/ for the experiments: the doorman as a host service,
# the `control` stand-in, the PHP image, and the tools. Nobody else may be using
# the VM: adding a host service needs every machine asleep or stopped.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
VM=$HERE/../../infra/vm.sh
BUILD=${VIRTAX_VM_DIR:-$HOME/.local/share/virtax-vm}/build
TARGET=x86_64-unknown-linux-gnu
eval "$("$VM" env)"

(cd "$HERE/doorman" && CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=$BUILD/doorman-target \
    RUSTFLAGS="-C target-feature=+crt-static" \
    systemd-run --user --scope -q -p MemoryMax=6G nice -n 15 cargo build -q --release --locked --target "$TARGET")
context=$(mktemp -d)
cp "$BUILD/doorman-target/$TARGET/release/doorman" "${context:?}/doorman"
printf 'FROM scratch\nCOPY doorman /doorman\nENTRYPOINT ["/doorman"]\n' >"${context:?}/Dockerfile"
docker build -q -t "$VIRTAX_REGISTRY_PUSH/doorman:spike" "${context:?}"
rm -f "${context:?}/doorman" "${context:?}/Dockerfile"
rmdir "${context:?}"
docker build -q -t "$VIRTAX_REGISTRY_PUSH/standin:spike" "$HERE/php"
docker push -q "$VIRTAX_REGISTRY_PUSH/doorman:spike"
docker push -q "$VIRTAX_REGISTRY_PUSH/standin:spike"

"$VM" ssh 'mkdir -p ~/live/results ~/live/bin'
(cd "$HERE" && tar -cf - -- *.py) | "$VM" ssh 'tar -C ~/live -xf -'
tar -C "$(dirname "$(command -v vx)")" -cf - vx | "$VM" ssh 'tar -C ~/live/bin -xf -'
if [ -x "$BUILD/target-look/release/virtax-module-look" ]; then
    tar -C "$BUILD/target-look/release" -cf - virtax-module-look | "$VM" ssh 'tar -C ~/live/bin -xf -'
fi
"$VM" ssh bash -s <<'REMOTE'
set -euo pipefail
dpkg -s podman python3-psycopg >/dev/null 2>&1 ||
    { sudo apt-get -qq update; sudo DEBIAN_FRONTEND=noninteractive NEEDRESTART_SUSPEND=1 apt-get -qq install -y podman python3-psycopg >/dev/null; }
# On the server's 127.0.0.1 for the doorman. The second, on every address, is
# only for the containers that the forks are compared with.
sudo systemctl reset-failed control control-open 2>/dev/null || true
systemctl is-active -q control || sudo systemd-run -q --unit=control -p User=ubuntu python3 /home/ubuntu/live/control.py 9000 /home/ubuntu/live/results/calls.jsonl
systemctl is-active -q control-open || sudo systemd-run -q --unit=control-open -p User=ubuntu python3 /home/ubuntu/live/control.py 9001 /dev/null open
cd ~/virtax
if ! grep -q '"doorman"' cluster.toml; then
    cat >>cluster.toml <<'TOML'

[[cluster.host_services]]
name = "doorman"
at = "10.64.255.201"
image = "10.0.2.15:5000/doorman:spike"
args = ["--control=127.0.0.1:9000"]
TOML
    ./virtax-install up cluster.toml | tail -8
fi
REMOTE
vx host-service list
