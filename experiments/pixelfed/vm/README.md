# Pixelfed in one virtax machine

The question for 27 December: can the whole of Pixelfed be forked and updated in one machine? This is one image with
v0.15.2 running, v0.16.0-beta1 beside it, and invented people with pictures. `start.sh` puts it into a machine, and
`try.sh` forks that machine, runs the real update in the fork and checks both.

**So far it ran only in ordinary containers** ("In a container", below). Nothing here is a result of virtax yet.

## Run it on virtax

On the computer around our VM (`infra/README.md`), with Docker, `jq` and `curl`:

```bash
experiments/pixelfed/vm/start.sh     # builds the image, brings it to the registry, starts the machine
experiments/pixelfed/vm/try.sh       # point, fork, update in the fork, checks, one table
```

| | |
|---|---|
| Memory | 2 GiB for the machine and 2 GiB more for the fork while `try.sh` runs. `MEMORY=1G ./start.sh` halves both |
| Processors | 2 for each |
| Disk | The image is 0.73 GB in the registry and 2.4 GB unpacked. A fork shares it |
| Downloads for the build | 1.1 GB from ghcr.io (Pixelfed's own images), 30 MB from Debian, a few MB from github.com |
| Outgoing traffic of the machines | None, and it is blocked. Everything is in the image |

- `start.sh` ends with the way to look at it in a browser. It removes its own earlier machine first.
- `try.sh` removes the fork and the point at the end. With `KEEP=1` they stay, and it says how to look at both.
- `start.sh remove` and `try.sh remove` remove what each one made, by its label.
- Each run writes everything to one file in `results/`, also when it fails. **That file is what we need back.**

The finished image holds its own passwords and keys, new ones in every build. Don't push it to a public registry.

`./test.sh` tries both scripts without virtax, against a `vx` that is faked with Docker. Then it breaks one thing at a time (no
disk, no point, a failed update, a lost post, a way to the internet, a standstill), and the scripts have to notice.

## What is in the image

- **Both releases as Pixelfed publishes them,** by digest. Nothing is compiled. PHP, ffmpeg and libvips are those of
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
| `pixelfed update URL` | The plain update. Jobs are finished, the database is changed as a step of its own, and the beta starts, under the address of the fork |
| `pixelfed address URL` | Only a new address |
| `pixelfed facts` | People, avatars, follows, posts and checksums of all pictures, to compare |
| `pixelfed visit [TEXT...]` | Saves comments, then loads every picture as a visitor would |
| `pixelfed state`, `pixelfed logs` | What runs, memory, deaths, and the last lines of all logs |
| `pixelfed login` | Name and password of a visitor |

### A fork needs an address of its own

Web pages answer only under the name in `APP_DOMAIN`, and Pixelfed keeps full picture addresses **in Redis and in the
database** (`media.thumbnail_url`). A fork under a new address therefore showed the thumbnails of the original, even with
an empty Redis. `update` and `address` change both, and fail if the old address is still anywhere.

### A changed build of a release

Build an image with Pixelfed's own Dockerfile, and name it: `docker build -f vm/Dockerfile --build-arg NEW=my-build ..`.
`OLD` works the same way. The change has to be in `/var/www/html`.

## In a container

`./trial.sh 2g` tries the image without virtax, with 2 processors and no way to the internet. It needs what
[../base](../base/README.md) needs for `pages.mjs`. Each part has a container of its own, and all run at the same time.

Three runs each on 24 December 2026, on an AMD Ryzen 9 9900X with Docker 29.6.1 on WSL 2 (`results/container.txt`). **The PC was
busy with other work, up to 100 % CPU, so the times are rough.** The memory was the same in every run.

| | 2 GiB | 1 GiB | Five containers ([../base](../base/README.md)) |
|---|---|---|---|
| Memory in MiB, v0.15.2 idle | 391-393 | 391-392 | 373-374 |
| after 50 pages in a browser | 416-418 | 416-418 | 403-410 |
| after the update and 50 more pages | 487-489 | 483-490 | 442-563 (started new) |
| Programs killed for memory | 0 | 0 | |
| First page after a start | 3.9-8.7 s | 4.3-5.9 s | 5.3-6.6 s |
| Update: no page for | 15.0-22.4 s | 11.1-29.7 s | |
| of that, the 65 database changes | 9.7-16.5 s | 7.9-23.1 s | 8.2-8.8 s |

So 1 GiB is enough for these few people in a container. A virtual machine needs some more for its own kernel.

Every run also checked:

- After the update, all people, follows, posts and pictures are the same, and all 31 picture addresses lead to the new address and load.
- **A copy of the files taken while people save starts again, and nothing is lost:** all 102 to 105 saves that were confirmed before the
  copy are there, and MariaDB finds all 162 tables whole.
- A stop is clean, and nothing has to be killed.
- A killed worker comes back and is counted. Without its data, Redis can't come back, and the machine stops with code 1.
- The machine can't reach the internet.

After these runs the image changed in three small points: `update` and `state` wait until a start is over, `pixelfed login` is new,
and the logs of the build are emptied. `test.sh` ran with that image.

## What only virtax can show

- Whether the machine starts there: another kernel, another init, and the disk that virtax makes from the image.
- How long a point and a fork take, and what the fork's memory costs the server.
- Whether the fork goes on with all five programs running. In a container a copy always starts again.
- How long the original stands still while the point is taken.

## Known limits

- The address step looks through every text column of the database. That is quick with 4 people and not with a million posts.
- The "power cut" is milder than a real one: all programs end at one instant, but everything they had written is there.
- Two copies of one machine share the keys and passwords that were made in the build.
