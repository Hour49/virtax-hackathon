#!/usr/bin/env bash
# Makes, starts, stops and removes the VM that virtax runs in. See README.md.
#
# Everything lives in $VIRTAX_VM_DIR. Nothing here needs root, changes this
# computer's network, or listens anywhere but on 127.0.0.1.
set -euo pipefail
. "$(dirname "$0")/lib.sh"

DIR=${VIRTAX_VM_DIR:-$HOME/.local/share/virtax-vm}
UNIT=${VIRTAX_VM_UNIT:-virtax-vm}
CPUS=${VIRTAX_VM_CPUS:-8}
MEMORY_MIB=${VIRTAX_VM_MEMORY_MIB:-8192}
DISK=${VIRTAX_VM_DISK:-60G}

# Ports on this computer's 127.0.0.1, and where they lead inside the VM.
SSH_PORT=${VIRTAX_VM_SSH_PORT:-22522}
API_PORT=7400                                   # virtax API; vx takes no other port
HTTP_PORT=${VIRTAX_VM_HTTP_PORT:-17080}         # virtax ingress, 80
HTTPS_PORT=${VIRTAX_VM_HTTPS_PORT:-17443}       # virtax ingress, 443
REGISTRY_PORT=${VIRTAX_VM_REGISTRY_PORT:-15000} # image registry, 5000
CONTROL_PORT=${VIRTAX_VM_CONTROL_PORT:-18080}   # our own `control`, 8080

IMAGE=ubuntu-26.04-server-cloudimg-amd64.img
IMAGE_URL=https://cloud-images.ubuntu.com/releases/resolute/release-20261212/$IMAGE
IMAGE_SHA256=3deac6366b7ab3a2f0c60e96292362ec707ea245c8a5d3cbdff02f5afaa6f1c0

VIRTAX_VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$INFRA/guest/cluster.toml")
VX_SHA256=35f9487cbcbf395872c7928c2d453637c234dcfc4b2b291fada2a5ab9cf49dd6

running() {
    local state
    state=$(systemctl --user is-active "$UNIT") || true # also fails for a unit that is not active
    case "$state" in
    active | activating | deactivating | reloading) return 0 ;;
    inactive | failed | unknown) return 1 ;;
    *) die "systemd does not say whether the VM runs" ;;
    esac
}

in_vm() {
    ssh -F none -i "$DIR/ssh/id_ed25519" -p "$SSH_PORT" \
        -o IdentitiesOnly=yes -o BatchMode=yes -o ConnectTimeout=5 \
        -o StrictHostKeyChecking=accept-new -o UserKnownHostsFile="$DIR/ssh/known_hosts" \
        ubuntu@127.0.0.1 "$@"
}

checked_download() { # URL FILE SHA256
    if ! printf '%s  %s\n' "$3" "$2" | sha256sum --check --status >/dev/null 2>&1; then
        say "downloading $1"
        curl -fsSL --retry 3 -o "$2.part" "$1"
        printf '%s  %s\n' "$3" "$2.part" | sha256sum --check --status || die "wrong checksum: $2.part"
        mv "$2.part" "$2"
    fi
}

create() {
    local tool
    for tool in qemu-system-x86_64 qemu-img xorriso curl jq ssh-keygen; do
        command -v "$tool" >/dev/null || die "$tool is missing"
    done
    [ -w /dev/kvm ] || die "no access to /dev/kvm"
    grep -qE '^(1|Y)$' /sys/module/kvm_{amd,intel}/parameters/nested 2>/dev/null ||
        die "nested virtualization is off on this computer"
    [ ! -e "$DIR/disk.qcow2" ] || die "$DIR/disk.qcow2 exists; use it, or run: $0 destroy"

    mkdir -p "$DIR"/{images,ssh,seed,bin}
    chmod 700 "$DIR"
    checked_download "$IMAGE_URL" "$DIR/images/$IMAGE" "$IMAGE_SHA256"
    checked_download \
        "https://storage.googleapis.com/virtax-releases/releases/$VIRTAX_VERSION/vx-linux-x86_64.tar.gz" \
        "$DIR/images/vx-$VIRTAX_VERSION.tar.gz" "$VX_SHA256"
    tar -xzf "$DIR/images/vx-$VIRTAX_VERSION.tar.gz" -C "$DIR/bin" vx

    [ -e "$DIR/ssh/id_ed25519" ] ||
        ssh-keygen -q -t ed25519 -N '' -C virtax-vm -f "$DIR/ssh/id_ed25519"
    rm -f "${DIR:?}/ssh/known_hosts" # a new VM has new host keys

    printf 'instance-id: virtax-vm-%s\nlocal-hostname: virtax-vm\n' "$(date +%s)" >"$DIR/seed/meta-data"
    cat >"$DIR/seed/user-data" <<YAML
#cloud-config
ssh_pwauth: false
ssh_authorized_keys:
  - $(cat "$DIR/ssh/id_ed25519.pub")
YAML
    xorriso -as mkisofs -quiet -V cidata -J -r -o "$DIR/seed.iso" "$DIR/seed" 2>/dev/null
    qemu-img create -q -f qcow2 -F qcow2 -b "$DIR/images/$IMAGE" "$DIR/disk.qcow2" "$DISK"
    say "created: $DIR/disk.qcow2 ($DISK, sparse)"
}

start() {
    [ -e "$DIR/disk.qcow2" ] || die "no VM yet, run: $0 create"
    if running; then say "already running"; return; fi
    local free
    free=$(awk '/^MemAvailable:/ {print int($2 / 1024)}' /proc/meminfo)
    [ "$free" -ge $((MEMORY_MIB + 3072)) ] ||
        die "only $free MiB of memory are free; the VM needs $MEMORY_MIB and 3072 must stay free"

    local ports="hostfwd=tcp:127.0.0.1:$SSH_PORT-:22"
    ports+=",hostfwd=tcp:127.0.0.1:$API_PORT-:7400"
    ports+=",hostfwd=tcp:127.0.0.1:$HTTP_PORT-:80"
    ports+=",hostfwd=tcp:127.0.0.1:$HTTPS_PORT-:443"
    ports+=",hostfwd=tcp:127.0.0.1:$REGISTRY_PORT-:5000"
    ports+=",hostfwd=tcp:127.0.0.1:$CONTROL_PORT-:8080"

    # A unit of its own, so that its memory has its own cap and it does not end
    # with the terminal it was started from.
    systemctl --user reset-failed "$UNIT" 2>/dev/null || true
    systemd-run --user --quiet --unit="$UNIT" --description="virtax in a VM" \
        -p MemoryMax=$((MEMORY_MIB + 1024))M -p CPUWeight=30 -p TimeoutStopSec=60 \
        qemu-system-x86_64 -name virtax-vm -machine q35,accel=kvm -cpu host \
        -smp "$CPUS" -m "$MEMORY_MIB" \
        -drive "file=$DIR/disk.qcow2,if=virtio,format=qcow2,cache=none,aio=native,discard=unmap" \
        -drive "file=$DIR/seed.iso,if=virtio,format=raw,readonly=on" \
        -netdev "user,id=net0,$ports" -device virtio-net-pci,netdev=net0 \
        -device virtio-balloon-pci,free-page-reporting=on -device virtio-rng-pci \
        -display none -serial "file:$DIR/console.log" \
        -monitor "unix:$DIR/monitor.sock,server=on,wait=off"

    local try
    for try in $(seq 90); do
        running || die "the VM ended: journalctl --user -u $UNIT"
        if in_vm true 2>/dev/null; then
            in_vm 'sudo cloud-init status --wait >/dev/null' || true
            say "running; ssh answered on try $try"
            return
        fi
        sleep 1
    done
    die "no ssh after 90 tries, see $DIR/console.log"
}

install_virtax() {
    running || die "the VM is not running"
    tar -C "$INFRA/guest" -cf - . | in_vm 'mkdir -p ~/virtax && tar -C ~/virtax -xf -'
    in_vm 'bash ~/virtax/setup.sh'
    # The old key stays until a complete new one is here: `stop` needs it.
    local key kept
    key=$(in_vm 'cat ~/virtax/.virtax-state/api-key') || die "cannot read the API key; the old one is kept"
    [[ $key =~ ^[^[:space:]]{16,}$ ]] || die "that is not an API key; the old one is kept"
    (umask 077 && printf '%s\n' "$key" >"$DIR/api-key.new")
    mv -f "$DIR/api-key.new" "$DIR/api-key"
    say "the API key is in $DIR/api-key"
    # A disk is made from a private address only when the cluster keeps a sign-in
    # for the registry there. Ours asks for none, so what it says is not used.
    use_our_vm
    kept=$(ids registry-credential --registry "$VIRTAX_REGISTRY") || die "cannot tell whether the registry's sign-in is kept"
    if [ -z "$kept" ]; then
        printf unused | vx registry-credential create "$VIRTAX_REGISTRY" --username unused \
            --password-stdin --name local
    fi
    vx node list
}

stop() {
    if ! running; then say "not running"; return; fi
    if [ -s "$DIR/api-key" ]; then
        "$INFRA/machines.sh" sleep-all || die "not every machine is known to be asleep; the VM still runs"
    else
        # Without the key nobody can say whether machines are awake. Only a VM
        # that never got virtax may stop then.
        local installed
        installed=$(in_vm 'if [ -e /var/lib/virtax ]; then echo yes; else echo no; fi') ||
            die "the API key is missing, and the VM does not say whether virtax is installed; it still runs"
        [ "$installed" = no ] ||
            die "the API key is missing, so machines may be awake; the VM still runs. Get the key back with: $0 install"
    fi
    in_vm 'sudo systemctl poweroff' || true
    local try
    for try in $(seq 60); do
        running || { say "stopped"; return; }
        sleep 1
    done
    die "still running after 60 seconds; to pull the plug: systemctl --user stop $UNIT"
}

destroy() {
    if running; then systemctl --user stop "$UNIT"; fi
    # The downloaded images stay, so that the next create is quick.
    rm -f "${DIR:?}"/{disk.qcow2,seed.iso,api-key,api-key.new,asleep,console.log,monitor.sock} \
        "${DIR:?}"/ssh/{id_ed25519,id_ed25519.pub,known_hosts} "${DIR:?}"/seed/{meta-data,user-data}
    say "removed the VM; the downloads stay in $DIR/images"
}

environment() {
    [ -s "$DIR/api-key" ] || die "virtax is not installed yet, run: $0 install"
    printf 'export VIRTAX_API=127.0.0.1\n'
    printf 'export VIRTAX_API_KEY=%s\n' "$(cat "$DIR/api-key")"
    printf 'export VIRTAX_REGISTRY=10.0.2.15:5000\n'
    printf 'export VIRTAX_REGISTRY_PUSH=127.0.0.1:%s\n' "$REGISTRY_PORT"
    printf 'export PATH=%q:$PATH\n' "$DIR/bin"
}

case "${1:-}" in
create) create ;;
start) start ;;
install) install_virtax ;;
stop) stop ;;
destroy) destroy ;;
ssh) shift; in_vm "$@" ;;
env) environment ;;
status) if running; then say running; else say stopped; exit 1; fi ;;
*) die "usage: $0 create|start|install|stop|destroy|ssh [COMMAND]|env|status" ;;
esac
