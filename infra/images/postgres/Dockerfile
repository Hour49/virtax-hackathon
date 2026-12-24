# Postgres 17 for our machines, see README.md. The same base as crates/adapters/postgres/tests/run-postgres.sh.
FROM postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325

# The base image has a volume at its usual place, and what a build writes there gets lost.
# `psql` finds the socket there.
ENV PGDATA=/var/lib/postgresql/ours PGHOST=/var/lib/postgresql

COPY postgresql.conf pg_hba.conf /etc/postgresql/

# The database is made here and not at the first start: a machine is then ready sooner, and its program is
# the server itself. The password is worth nothing, see README.md.
USER postgres
RUN echo starting-password >/tmp/password \
    && initdb --username=postgres --pwfile=/tmp/password --auth=scram-sha-256 \
        --encoding=UTF8 --locale=C.UTF-8 --data-checksums \
    && rm /tmp/password

EXPOSE 5432
# Ends the connections and writes everything down. After the usual signal, the server would wait for its
# clients to leave.
STOPSIGNAL SIGINT
ENTRYPOINT ["postgres", "-c", "config_file=/etc/postgresql/postgresql.conf"]
