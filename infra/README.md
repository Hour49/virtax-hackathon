# virtax in a VM

virtax has no uninstall, so we never install it on a computer we use. These scripts put it inside a VM: one Ubuntu server that is virtax's control node, worker and ingress node at once. Our machines and forks then run inside that VM (nested virtualization).

**It works.** Forks, sleep and wake were tried on 23 December 2026 with virtax 0.1.19, guest kernel 7.0.0-48, on an AMD desktop with QEMU 10.0.

**virtax has more than one licence** ([its text](https://github.com/boxd-sh/virtax/blob/main/LICENSE), read on 24 December 2026). The crates and the `vx` command that we use are Apache-2.0. The core of the server that these scripts install is not open source: it is under PolyForm Noncommercial 1.0.0, with an exception for small companies. Its kernel code is GPL-2.0-only. Read it before you use this at work.

## Start

You need Linux on x86-64 with KVM and nested virtualization, about 11 GiB of free memory, and `qemu-system-x86_64`, `qemu-img`, `xorriso`, `curl` and `jq`. No root.

```bash
infra/vm.sh create     # downloads Ubuntu 26.04 (checksum pinned here) and makes the disk
infra/vm.sh start      # about 10 seconds
infra/vm.sh install    # installs virtax inside the VM, about 1 minute
infra/try.sh           # forks, sleep and wake, checked; about 15 seconds
```

| Command | What it does |
|---|---|
| `vm.sh stop` | Puts every machine to sleep, then shuts the VM down |
| `vm.sh start`, then `machines.sh wake-all` | Brings the VM and the machines back, with their memory |
| `vm.sh destroy` | Removes the VM and everything in it. The downloads stay |
| `vm.sh ssh [COMMAND]` | A shell or a command in the VM |
| `vm.sh env` | Prints what `vx` and the SDK need |
| `room.sh` | Finds how many forks fit |
| `test.sh` | Tests these scripts without a VM, with a fake `vx`. A few seconds |

The VM's disk, keys and API key are in `~/.local/share/virtax-vm`, never in the repo. `VIRTAX_VM_DIR` changes that. The VM has 8 processors, 8 GiB of memory and a 60 GB disk that only takes the space it uses.

`virtax-install` runs **inside** the VM and only knows the VM's own address. `guest/setup.sh` refuses to run anywhere else.

## Connect

Every agent on the same computer can use the running VM:

```bash
eval "$(infra/vm.sh env)"   # VIRTAX_API, VIRTAX_API_KEY, VIRTAX_REGISTRY, and vx on the PATH
vx node list
```

This works from any worktree. All ports are on 127.0.0.1 only:

| On this computer | Leads to |
|---|---|
| 7400 | The virtax API. `vx` accepts no other port for a plain address |
| 17080, 17443 | virtax's own web entrance (ports 80 and 443) |
| 18080 | Port 8080 of the VM, kept free for our `control` |
| 15000 | The image registry |
| 22522 | SSH |

The API key can do everything on the cluster. Don't print it or commit it.

A program that runs on the VM itself can call a machine at its own address (`10.64.x.x`) without a public port, even when the machine's outgoing traffic is blocked. From this computer, use `vx machine tunnel`.

## Sharing the VM

There is one VM and everyone uses it at the same time.

- Label everything you make, and remove only what has your label. `try.sh` shows how.
- The scripts here always use this VM, whatever `VIRTAX_API` and `VIRTAX_API_KEY` your shell has.
- **`machines.sh`, `vm.sh stop` and `vm.sh install` touch everyone's machines.** Agree on it first.
- Measure only when nobody else uses the VM.

## How many live users at once

virtax starts a machine only while the **declared** memory of all awake machines stays under the server's memory (7.7 GiB here, ratio 1.0). Measured with `room.sh`, with forks that do nothing:

| Machine size | Awake at once | virtax's answer to one more |
|---|---|---|
| 512 MiB | 15 | `no worker has room for the machine` |
| 256 MiB | 30 | the same |

The main app and the database take part of that. With 512 MiB app machines and a 1 GiB database, **12 people can have an awake private fork at once** (15 places, less two for the database and one for the main app). With 256 MiB app machines it is 25. This is arithmetic from the table, not a run with real apps. Real apps use more memory, and virtax also refuses a machine when the server's free memory is smaller than the machine. Sleeping forks don't count.

A test of an update needs room as well. Five app copies (A, A2, A+, B, B+), each with a 1 GiB database, would take 7.5 GiB at 512 MiB per app, which is this whole VM. Start with 256 MiB apps and 512 MiB databases (3.75 GiB), or test in turns.

## Choices

| Choice | Value | Why |
|---|---|---|
| virtax version | 0.1.19, pinned in `guest/cluster.toml` | With `latest`, any change to the cluster could also upgrade it. The `virtax` crate must match |
| Overcommit ratio | 1.0 | A hostile machine can fill all the memory it was given. With the default of 2.0, a few of them could fill the server |
| Machine size | 512 MiB, 1 processor. Try 256 MiB | A fork has the size of its point, so this is fixed before the first point |
| Ranges | `ports` (30000 to 32767) and `hosts` (80, 443) | The names say what each gives out. Both are the VM's one address |
| Wildcard name | `*.apps.localhost` | Browsers and curl send every name under `localhost` to 127.0.0.1, so random names need no DNS here. Tried with curl on virtax's entrance and on port 18080. Not yet tried in browsers. A public demo needs a real domain and a wildcard certificate |
| Pool | 32 GiB file | Takes space only when used |

## Images

The registry runs on the VM. It has two names, one for each side:

```bash
docker tag my-app:1 127.0.0.1:15000/my-app:1 && docker push 127.0.0.1:15000/my-app:1   # from this computer
vx disk from-image 10.0.2.15:5000/my-app:1                                              # the same image, for virtax
```

- It has no sign-in, because virtax fetches the image of a host service (our doorman) without one. Machines can't reach it (checked by `try.sh`).
- virtax fetches from a private address only if it keeps a sign-in for that registry. `vm.sh install` saves an unused one.
- `images/postgres` is the database for our machines. Its README says what is in it and how it was tried.
- **The doorman must be one static program.** virtax takes the files out of the image and starts the program on the server itself, without the image's libraries around it.

## Change the cluster file

A change to the worker, such as a new host service or another ratio, needs every machine asleep or stopped. Otherwise `up` refuses and changes nothing.

1. Edit `guest/cluster.toml`.
2. Run `infra/machines.sh apply`. It puts all machines to sleep, applies the file and wakes the ones it put to sleep.

The list of sleeping machines is kept until virtax confirms that none of them sleeps any more. If the file is refused, the machines stay asleep: correct it and run `apply` again, or run `machines.sh wake-all`.

Tried once by adding a small host service from the local registry, and once more by removing it. Each took about 13 seconds, and the machine kept its memory. A machine with outgoing traffic blocked reached the service. The first call after waking was refused and the next one, a second later, worked, so callers must try again.

## Times

**Nested VM, one server, a tiny program (busybox). Not for publishing.** Three runs of `infra/try.sh`:

| Step | Milliseconds |
|---|---|
| Make a disk from an image | 1271 to 1495 |
| Start a machine | 1619 to 2061 |
| Take a point | 9 to 24 |
| Wait until the point is ready | 189 to 962 |
| Fork: copy the disk and start from the point | 62 to 175 |
| Put to sleep | 188 to 491 |
| Wake | 67 to 112 |

`vx` runs once for each step, and its start is included.

## Known limits

- One worker: no moving of machines, and one copy of every disk.
- If the VM ends without `vm.sh stop`, running machines lose their memory, as in a power cut. So `stop` refuses when it can't confirm that every machine is asleep, also when the API key is missing or when a machine is still on its way, for example one that was just asked to wake.
- `net.ipv4.conf.all.rp_filter` must not be 1 on the server, or machines reach no host service and nothing outside. Ubuntu 26.04 has 2, and `guest/setup.sh` sets it as well.
- Automatic updates are off in the VM, so that they don't disturb a measurement.
