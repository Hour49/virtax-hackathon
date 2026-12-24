# All of Pixelfed in one image, for one virtax machine. Nothing is compiled: both releases are Pixelfed's own images. Build it in
# experiments/pixelfed:  docker build -f vm/Dockerfile -t pixelfed-vm .
#
# For a changed build of a release, name another image here: --build-arg NEW=... It has to come from Pixelfed's own Dockerfile.
ARG OLD=ghcr.io/pixelfed/pixelfed:v0.15.2@sha256:e95f23f061d48b5c1d1df57fe7516d05a763679822445ef4b0623f3d9d92447e
ARG NEW=ghcr.io/pixelfed/pixelfed:v0.16.0-beta1@sha256:56bc7320f934f4c17a940b95c33012ef7b9d72fe57a0a123628da61b1f5773aa

FROM ${NEW} AS new

# PHP, ffmpeg and libvips are those of the old release, also after the update.
FROM ${OLD}
USER root
RUN apt-get update \
 && apt-get install -y --no-install-recommends mariadb-server redis-server supervisor \
 && rm -rf /var/lib/apt/lists/* /var/lib/mysql
COPY --from=new /var/www/html /var/www/new
# The default avatars and headers. Pixelfed leaves them out of its images, because its own setup takes them from a checkout.
# They are the same in both releases. This is the commit of v0.15.2.
ADD --chown=www-data:www-data https://github.com/pixelfed/pixelfed.git#b19607f1315b45aead25bc827c5e691a62317894:storage/app/public /var/www/html/storage/app/public
COPY vm/supervisord.conf /etc/supervisor/
COPY base/pixelfed.env base/seed.php vm/visitor.php /etc/pixelfed/
COPY --chmod=755 vm/pixelfed /usr/local/bin/

# Database, city list, keys, people and pictures: an ordinary start, the seed and an ordinary stop, without a network.
# So every image has its own passwords, and it must not go to a public registry.
RUN --network=none --mount=type=tmpfs,target=/run pixelfed build

ENTRYPOINT ["pixelfed"]
CMD ["serve"]
