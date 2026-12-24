# Postgres for our machines

Postgres 17 with an empty database, for the live database, its copies and the test schools. It is made to run in a virtax machine with 512 MiB and one processor.

- **The password in the image is `starting-password`. It is no secret and protects nothing.** Whoever fills the database for the first time sets the real one in the same step. A machine can't be given a password from outside, so the first sign-in needs one that everybody knows.
- **It asks for the password from everywhere, also from `127.0.0.1`.** virtax's tunnel arrives from there. The official image lets everybody in from that address.
- Inside the machine, only the user `postgres` gets in without one, through the socket. It is in `/var/lib/postgresql`, because `/run` is empty when a virtax machine starts.
- The data is on the machine's own disk, in `/var/lib/postgresql/ours`. The official place is a volume, and what is written there while an image is built gets lost.
- Postgres answers a commit only after a flush (`fsync`, `synchronous_commit` and `full_page_writes` are on). **On virtax, that is not yet a real disk:** a flush returns as soon as virtax's storage server has the write ([its docs](https://docs.virtax.dev/internals/storage)). The save survives the death of the machine. If the whole server loses its power, it can be lost.
- **The log has no statements and no data in it.** An error message can repeat a value, so a statement that failed is not in the log at all: only its client hears why. What the server says about itself is there, such as a start, a stop, a recovery or a refused sign-in.
- It stops cleanly, also when somebody is connected (`STOPSIGNAL SIGINT`).
- All databases from this image have the same system identifier, because the database is made with the image. That matters only for replication, which we don't use.

`./test` tries this in a container in about 10 seconds. It says nothing about virtax. `./live.sh` does, in our own VM and in under a minute: start, clean stop, power cut, and a fork with its memory while four clients save.

```bash
infra/images/postgres/test
infra/images/postgres/live.sh
docker build -t postgres-ours infra/images/postgres
```
