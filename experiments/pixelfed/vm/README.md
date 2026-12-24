# Pixelfed in one virtax machine

The question for 27 December: can the whole of Pixelfed be forked and updated in one machine? **Yes.** One image holds
v0.15.2 running, v0.16.0-beta1 beside it, and invented people with pictures. `start.sh` puts it into a machine, and
`try.sh` forks that machine, runs the real update in the fork and checks both.

- **It ran on virtax** on 24 December 2026 (virtax 0.1.19, commit `d65cfaa`), once with 2 GiB and once with 1 GiB. All 13 checks
  passed at the first try, and nothing was changed in between. The raw output is in `results/` (`start-*.txt`, `try-*.txt`). The
  computer was busy and each size ran only once, so we quote none of its times.
- **With a user's wish in it** (below) it has only run in ordinary containers so far.

## Run it on virtax

On the computer around our VM (`infra/README.md`), with Docker, `jq` and `curl`:

```bash
experiments/pixelfed/vm/start.sh     # builds the image, brings it to the registry, starts the machine
experiments/pixelfed/vm/try.sh       # point, fork, update in the fork, checks, one table
```

With the wish it is `WISH=bakery experiments/pixelfed/vm/start.sh`, and `try.sh` stays the same. `BROWSER=1` in front of it adds the locked
check in a real browser (below).

| | |
|---|---|
| Memory | 2 GiB for the machine and 2 GiB more for a fork while `try.sh` runs. `MEMORY=1G ./start.sh` halves both |
| Processors | 2 for each |
| Disk | The image is 0.73 GB in the registry and 2.4 GB unpacked. A fork shares it |
| Time for the disk | **About 2.5 minutes** until virtax has made the disk from the image. It is needed once for each release, so make it before anybody waits for it |
| Downloads for the build | 1.1 GB from ghcr.io (Pixelfed's own images), 30 MB from Debian, a few MB from github.com |
| The wish needs also | About 3 more minutes for the first build, with at most 2 GB of memory, and downloads from Docker Hub (Node), npm and github.com |
| Outgoing traffic of the machines | None, and it is blocked. Everything is in the image |

- `start.sh` ends with the way to look at it in a browser. It removes its own earlier machine first.
- `try.sh` removes the forks and the points at the end. With `KEEP=1` the last fork stays, and it says how to look at both.
- The local ports 18081 and 18082 have to be free, and with the wish also 18083 to 18085.
- `start.sh remove` and `try.sh remove` remove what each one made, by its label.
- Each run writes everything to one file in `results/`, also when it fails. **That file is what we need back.**

The finished image holds its own passwords and keys, new ones in every build. Don't push it to a public registry.

`./test.sh` tries both scripts without virtax, against a `vx` that is faked with Docker. Then it breaks things (no disk, no
point, a failed update, a lost post, a way to the internet, a standstill, a broken wish), and the scripts have to notice.

## With a user's wish

A user said: **"Turn my profile into a shop window for my bakery, with pickup times."** [../wish](../wish/README.md) has that change
for v0.15.2, and built again for v0.16.0-beta1. `WISH=bakery` puts both into the image. The old release has it from the start. For
the new one it lies ready, and `pixelfed update URL bakery` adds it. Then `try.sh` also does this:

1. The baker logs in and saves pickup times, for two random days. After that the point is taken.
2. **A fork is updated without the wish.** It loses nothing: people, posts and pictures are the same. But the pickup times are gone from
   the profile, so the check from outside says **no**, and nobody would be sent there.
3. **Another fork of the same point is updated with the wish,** and frozen in a second point.
4. **The check runs in a copy of that,** because it saves other pickup times and a comment. The copy is thrown away.
5. **People get another copy, which nobody touched.** Without a login one sees the times that the baker had saved on the old release, and
   the check says **yes**. The original has run all the time and still shows its own times.

Each fork is removed before the next one starts, so there are never more than two machines.

The check comes from outside, with curl through the tunnel, because what a machine says about itself is only a claim. It asks for
what the profile page asks for, without a login, and compares the days and times. A profile that doesn't answer is a failure and
never a "no". It can't see whether the browser draws the times. That is for the locked check.

### The locked check

It was written before anybody built the wish, and it uses a real browser: [../wish](../wish/README.md). With Node on the computer:

```bash
(cd experiments/pixelfed/wish && npm ci && npx playwright install chromium)
BROWSER=1 experiments/pixelfed/vm/try.sh
```

It has to say no in the fork without the wish, and to pass in the copy. It saves pickup times itself, so it never runs in the
original or in the fork for people.

### For a real switch

Here nobody is switched: both machines stay side by side, each with an address of its own. After a switch people come with the old
address. For that, leave out the URL: `pixelfed update bakery` keeps the address of the original, and the fork answers under it as
soon as the way there leads to the fork. What people save on the original after the point isn't in the fork.

### How it gets into the image

The patches change the source of each release, and the Dockerfile builds the browser files from that source. Only the changed
files are laid over Pixelfed's official images, whose source files are those of the release, byte for byte. We compared the result
with the images on which the wish was accepted: every file of Pixelfed is the same, except composer's list of classes, which
also names the tests there.

**The wish was built again before, not in the fork.** The image holds the finished files, and the fork only gets them.

## What is in the image

- **Both releases as Pixelfed publishes them,** by digest. Nothing is compiled, except the browser files of a wish. PHP, ffmpeg and libvips are those of
  v0.15.2, also after the update: the beta's image has PHP 8.5.14 and slightly newer versions of the other two.
- **MariaDB 11.8, Redis 8, the web server with PHP, one queue worker and the scheduler,** started in this order.
  MariaDB and Redis listen on 127.0.0.1 only. The settings are those of [../base](../base/README.md): no federation, and
  mail goes to a log file.
- **A program that ends is started again** and counted (`pixelfed state`). One that can't be started again stops the whole
  machine with code 1, after the last lines of every log went to the machine's log.
- **Database, people and pictures** are made while the image is built, without a network, by [../base/seed.php](../base/seed.php).
- **Everything that changes** is in `/var/lib/pixelfed`.

Inside the machine, for `vx machine exec MACHINE -- ...`:

| Command | What it does |
|---|---|
| `pixelfed update [URL] [WISH]` | The update. Jobs are finished, the wish is laid over the beta if one is named, the database is changed as a step of its own, and the beta starts, under the new address if there is one |
| `pixelfed address URL` | Only a new address |
| `pixelfed facts` | People, avatars, follows, posts and checksums of all pictures, to compare |
| `pixelfed visit [TEXT...]` | Saves comments, then loads every picture as a visitor would |
| `pixelfed state`, `pixelfed logs` | What runs, memory, deaths, and the last lines of all logs |
| `pixelfed wish` | The wish that lies ready, if there is one |
| `pixelfed login` | Name and password of a visitor, and of the baker if there is a wish |

### A fork needs an address of its own

Web pages answer only under the name in `APP_DOMAIN`, and Pixelfed keeps full picture addresses **in Redis and in the
database** (`media.thumbnail_url`). A fork under a new address therefore showed the thumbnails of the original, even with
an empty Redis. `update` and `address` change both, and fail if the old address is still anywhere.

### A changed build of a release

Build an image with Pixelfed's own Dockerfile, and name it: `docker build -f vm/Dockerfile --build-arg NEW=my-build ..`.
`OLD` works the same way. The change has to be in `/var/www/html`.

## In a container

`./trial.sh 2g` tries the image without virtax, with 2 processors and no way to the internet. It needs what
[../base](../base/README.md) needs for `pages.mjs`. Each part has a container of its own.

Three runs each on 24 December 2026, on an AMD Ryzen 9 9900X with Docker 29.6.1 on WSL 2 (`results/container.txt`), with the image of commit
`b392c09`. **The PC was busy with other work, up to 100 % CPU, so the times are rough.** The memory was the same in every run.

| | 2 GiB | 1 GiB | Five containers ([../base](../base/README.md)) |
|---|---|---|---|
| Memory in MiB, v0.15.2 idle | 391-393 | 391-392 | 373-374 |
| after 50 pages in a browser | 416-418 | 416-418 | 403-410 |
| after the update and 50 more pages | 487-489 | 483-490 | 442-563 (started new) |
| Programs killed for memory | 0 | 0 | |
| First page after a start | 3.9-8.7 s | 4.3-5.9 s | 5.3-6.6 s |
| Update: no page for | 15.0-22.4 s | 11.1-29.7 s | |
| of that, the 65 database changes | 9.7-16.5 s | 7.9-23.1 s | 8.2-8.8 s |

Every run also checked:

- After the update, all people, follows, posts and pictures are the same, and all 31 picture addresses lead to the new address and load.
- **A copy of the files taken while people save starts again, and nothing is lost:** all 102 to 105 saves that were confirmed before the
  copy are there, and MariaDB finds all 162 tables whole.
- A stop is clean, and nothing has to be killed.
- A killed worker comes back and is counted. Without its data, Redis can't come back, and the machine stops with code 1.
- The machine can't reach the internet.

**With the wish** (`IMAGE=pixelfed-vm:bakery ./trial.sh 1g`, one run, `results/container-bakery.txt`) all of this holds too. It used 395 MiB
idle and 503 MiB after the update and 50 pages. The locked check ran there in a real browser:

| | The wish | Everything else as before |
|---|---|---|
| v0.15.2 with the wish | Passes | Passes |
| the same after the update with the wish | Passes | Passes |
| the same after the update without it | **Fails: "THE WISH IS MISSING"** | Passes |

## What virtax showed

- The machine starts there, on virtax's own kernel and with the disk that virtax makes from the image.
- A fork goes on with all five programs: MariaDB and Redis kept their process IDs and their running time, and nothing had died.
- No page of the original failed while the point was taken and the fork was updated.
- 1 GiB is enough for these few people.
- **The first page of a new machine takes longer than in a container.** The raw output shows where the time goes: between the start of
  the web server and its first page. It doesn't show why. Since then the machine's log names three moments of the start, for the next run.

Not measured: what the memory of a fork costs the server.

## Known limits

- One app, one update and one wish. Everything about the wish on virtax is still to be tried.
- The address step looks through every text column of the database. That is quick with 4 people and not with a million posts.
- The "power cut" is milder than a real one: all programs end at one instant, but everything they had written is there.
- Two copies of one machine share the keys and passwords that were made in the build.
