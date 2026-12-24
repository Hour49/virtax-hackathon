# Pixelfed, before and after a real update

Two unmodified releases of [Pixelfed](https://github.com/pixelfed/pixelfed) (AGPL-3.0-only) with the same invented people, and
the plain update from one to the other. This is the ground for first test 3 in SPEC.md. Everything on this
page ran in plain containers, not on virtax.

| Server | Release | Address |
|---|---|---|
| `old` | v0.15.2 (`b19607f`) | http://127.0.0.1:8091 |
| `new` | v0.16.0-beta1 (`68b9443`), started empty | http://127.0.0.1:8092 |
| `updated` | v0.16.0-beta1 with a copy of `old`'s data | http://127.0.0.1:8091, so not together with `old` |
| `bakery` | v0.15.2 with a wish built in, see [../wish/v0.15.2](../wish/v0.15.2/README.md) | http://127.0.0.1:8093 |
| `rebuilt` | v0.16.0-beta1 with the same wish built in again, see [../wish/v0.16.0-beta1](../wish/v0.16.0-beta1/README.md) | http://127.0.0.1:8094 |
| `bakery-updated` | the same as `rebuilt`, with a copy of `bakery`'s data | http://127.0.0.1:8093, so not together with `bakery` |
| `merged` | v0.16.0-beta1 with what a plain `git merge` leaves of the wish, see [../wish/merge](../wish/merge/README.md) | http://127.0.0.1:8095 |

## Run it

Needs Docker, Git, Node 22 and Bash (Git Bash works on Windows). First `npm ci` and `npx playwright install chromium`, for
the browser in `pages.mjs`.

```bash
./lab.sh build old      # once per release, 5 to 6 minutes, the builder is capped at 4 GB
./lab.sh setup old      # from empty volumes: database changes, keys, city list, start
./lab.sh seed old       # the people and their photos
./lab.sh update old     # copies old, runs the new release's database changes on the copy, starts "updated"
./lab.sh facts old      # what "update" compares: people, avatars, follows, posts, and a checksum of every picture
./lab.sh measure old    # one cold start, memory when idle and after 50 pages
./lab.sh stop old       # keeps the data. "destroy" deletes it, "start" brings it back
```

The same commands work for `new`, and for the servers with the wish once their image is there: `../wish/build.sh v0.15.2` for
`bakery`, `../wish/build.sh v0.16.0-beta1` for `rebuilt`, and `../wish/merge/image.sh` for `merged`. `./lab.sh update bakery`
updates a copy of `bakery` in the same way and starts "bakery-updated". Pixelfed's source and the generated passwords go to
`data/`, or to the folder in `PIXELFED_LAB`. Everyone logs in as `<name>@` + `example.test` with the `LAB_PASSWORD` from
`secrets.env` in that folder.

`./test.sh` breaks one thing at a time and checks that these scripts fail, so that a broken run never looks like a result.

| Person | What they have |
|---|---|
| `morningcrust` | The baker: a profile, 9 photos, follows Pia |
| `pia.outdoors` | An ordinary user: 5 photos, follows the bakery |
| `noor.visits` | A visitor: no photos, follows the bakery |
| `site.owner` | The admin that Pixelfed's setup guide asks for |

Federation is off, mail goes to a log file, and only the web server's container can reach the internet. The database
changes never run by themselves; `lab.sh` runs them as a step of its own.

## Results, 24 December 2026

AMD Ryzen 9 9900X with 24 threads, 64 GB of memory, Windows 11, Docker 29.6.1 on WSL 2, with other work running on the
PC. No virtax. Each number is the range of three runs, for the update of five. The raw output is in `results/`.

**Memory in MiB** (`./lab.sh measure old` and `new`, `docker stats`). A page is the home feed or a profile, opened in
Chromium by a logged-in visitor until nothing loads any more.

| Container | v0.15.2 idle | after 50 pages | v0.16.0-beta1 idle | after 50 pages |
|---|---|---|---|---|
| Web server | 99-101 | 127-132 | 104-105 | 150-152 |
| MariaDB | 125-127 | 128-130 | 126-127 | 130-133 |
| Redis | 8-9 | 9 | 8-9 | 9-10 |
| Scheduler | 69-71 | 69 | 75-76 | 76-198 |
| One queue worker | 69 | 69-74 | 76 | 75-76 |
| **All** | **373-374** | **403-410** | **389-392** | **442-563** |
| All, with Horizon as Pixelfed ships it | 1793-1794 | not measured | 2164-2168 | not measured |

The scheduler starts one more PHP process every minute, which is the 198. Horizon keeps 22 PHP processes on
v0.15.2. On the beta, with a limit of 2.2 GB, one was killed in the middle of a photo, and that photo stayed unfinished
without an error (seen once).

**Cold start to the first page**, with the data in place: 5.3 to 6.6 s for v0.15.2, 4.6 to 5.5 s for v0.16.0-beta1.

**The plain update** (`./lab.sh update old`). It worked, and all 4 people, 3 follows, 14 posts and 32 picture files were
the same afterwards. (The raw output says 34 files, because it also counted two `.gitignore` files.)

| Step | Time |
|---|---|
| v0.15.2 finishes its jobs and stops | 2.9-3.3 s |
| Database, Redis and files are copied | 2.2-2.5 s |
| Database starts on the copy | 2.3-3.3 s |
| **65 database changes** | **8.2-8.8 s** |
| v0.16.0-beta1 starts and gives the first page | 3.1-3.6 s |
| **No server answers** | **19.6-21.0 s** |

An update in place needs no copy, so it would take about 14 to 15 s (the sum of the other steps, not measured). An
earlier try took 76 s, probably because other work kept the disk busy.

## What we learned

- **A copy needs the address of the original.** Pixelfed keeps full picture addresses in Redis. A copy under another
  address showed the pictures of the original server.
- **The first user can't use the API.** Passport refuses a token when user and API client have the same ID, and on a fresh
  server both are 1. The admin takes that place here.
- **Pixelfed's own health check asks for `/up`, which answers 404 in both releases.** We use the one of the base
  image.
