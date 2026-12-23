#!/usr/bin/env bash
# Runs INSIDE the VM, sent there by `vm.sh install`. Prepares the VM and
# installs virtax on it. Safe to run again; a changed cluster.toml is applied.
#
# virtax has no uninstall, so this refuses to run anywhere but in our VM.
set -euo pipefail
cd "$(dirname "$0")"

INSTALLER_SHA256=9fa414a5d63e4fe48225230ea908914ca34619ef5aaca1e48a1bffd9499771c4

die() { printf 'error: %s\n' "$*" >&2; exit 1; }

[ "$(hostname)" = virtax-vm ] || die "this is not the VM (host name $(hostname))"
[ "$(cat /sys/class/dmi/id/sys_vendor)" = QEMU ] || die "this is not a QEMU VM"
addresses=$(ip -4 -o addr)
[[ $addresses == *" 10.0.2.15/"* ]] || die "this machine does not have the address 10.0.2.15"
grep -q '^at = "10.0.2.15"$' cluster.toml || die "cluster.toml names another server"
[ -e /dev/kvm ] || die "no /dev/kvm in the VM: nested virtualization does not work"

# With 1, machines reach no host service and nothing outside, and the worker
# only logs a warning. 2 is the loose check.
echo 'net.ipv4.conf.all.rp_filter = 2' | sudo tee /etc/sysctl.d/90-virtax.conf >/dev/null
sudo sysctl -q -p /etc/sysctl.d/90-virtax.conf
[ "$(cat /proc/sys/net/ipv4/conf/all/rp_filter)" = 2 ] || die "rp_filter is not 2"

# Automatic updates would hold apt's lock now, and restart things under a
# measurement later.
sudo systemctl disable -q --now unattended-upgrades apt-daily.timer apt-daily-upgrade.timer 2>/dev/null

if ! dpkg -s docker-registry skopeo jq >/dev/null 2>&1; then
    sudo apt-get -qq update
    sudo DEBIAN_FRONTEND=noninteractive NEEDRESTART_SUSPEND=1 apt-get -qq install -y docker-registry skopeo jq >/dev/null
fi

# The registry for our images and the doorman's. No sign-in: a worker fetches
# the image of a host service without one. Only this VM, and the computer it
# runs on, reach it.
sudo tee /etc/docker/registry/config.yml >/dev/null <<'YAML'
version: 0.1
storage:
  filesystem:
    rootdirectory: /var/lib/docker-registry
  delete:
    enabled: true
http:
  addr: 10.0.2.15:5000
YAML
sudo systemctl enable -q docker-registry
sudo systemctl restart docker-registry

# The installer reaches its server over ssh, also when that is this very VM.
[ -e ~/.ssh/id_ed25519 ] || ssh-keygen -q -t ed25519 -N '' -C virtax-install -f ~/.ssh/id_ed25519
grep -qF "$(cat ~/.ssh/id_ed25519.pub)" ~/.ssh/authorized_keys || cat ~/.ssh/id_ed25519.pub >>~/.ssh/authorized_keys
ssh -o StrictHostKeyChecking=accept-new ubuntu@10.0.2.15 'sudo -n true'

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' cluster.toml)
if ! echo "$INSTALLER_SHA256  virtax-install" | sha256sum --check --status >/dev/null 2>&1; then
    curl -fsSL --retry 3 -o virtax-install \
        "https://storage.googleapis.com/virtax-releases/releases/$version/virtax-install-linux-x86_64"
    echo "$INSTALLER_SHA256  virtax-install" | sha256sum --check --quiet || die "wrong checksum: virtax-install"
    chmod +x virtax-install
fi

card=$(ip -4 route show default | awk '{print $5; exit}')
sed -i "s/^outside = \"CARD\"/outside = \"$card\"/" cluster.toml
./virtax-install up cluster.toml --dry-run
./virtax-install up cluster.toml
