# All of Pixelfed in one image, for one virtax machine. Nothing is compiled: both releases are Pixelfed's own images. Build it in
# experiments/pixelfed:  docker build -f vm/Dockerfile -t pixelfed-vm .
#
# With a user's change to both releases, from ../wish: --build-arg WISH=bakery. Only its browser files are built then.
# For a changed build of a release, name another image here: --build-arg NEW=... It has to come from Pixelfed's own Dockerfile.
ARG OLD=ghcr.io/pixelfed/pixelfed:v0.15.2@sha256:e95f23f061d48b5c1d1df57fe7516d05a763679822445ef4b0623f3d9d92447e
ARG NEW=ghcr.io/pixelfed/pixelfed:v0.16.0-beta1@sha256:56bc7320f934f4c17a940b95c33012ef7b9d72fe57a0a123628da61b1f5773aa
ARG WISH=

FROM ${NEW} AS new

# PHP, ffmpeg and libvips are those of the old release, also after the update.
FROM ${OLD} AS machine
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

# The wish as files to lay over a release: those that its patch changes, and the browser files, built from the source of the
# release with the patch. The images of the releases hold the same source, so the files fit. The steps and the folder are those of
# ../wish/build.sh, and so the files are the same, byte for byte. With 4 processors, a build stays under 2 GB of memory.
FROM node:22.24.0-bookworm-slim@sha256:c88745c2d38bc82ba20d2bdfdb18423b1d2b8968dbcfc6dbae140044ed14b31e AS wish-old
SHELL ["bash", "-eo", "pipefail", "-c"]
RUN apt-get update && apt-get install -y --no-install-recommends patch
WORKDIR /app
ADD https://github.com/pixelfed/pixelfed.git#b19607f1315b45aead25bc827c5e691a62317894 .
RUN npm ci --no-audit --no-fund
ARG WISH
COPY wish/v0.15.2/${WISH}.patch /wish.patch
RUN patch -p1 --fuzz=0 </wish.patch \
 && taskset -c 0-3 npm run production \
 && mkdir /files \
 && { sed -n 's,^+++ b/,,p' /wish.patch; printf '%s\n' public/js public/css public/mix-manifest.json; } | tar -c -T - | tar -x -C /files

FROM node:26.15.1-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e AS wish-new
SHELL ["bash", "-eo", "pipefail", "-c"]
RUN apt-get update && apt-get install -y --no-install-recommends patch
WORKDIR /app
ADD https://github.com/pixelfed/pixelfed.git#68b94434fbbe2efef3ac7b3067da0d7ff44f066e .
RUN npm ci --no-audit --no-fund
ARG WISH
COPY wish/v0.16.0-beta1/${WISH}.patch /wish.patch
# Not needed here, but so this build waits for the other one.
COPY --from=wish-old /files/public/mix-manifest.json /tmp/
RUN patch -p1 --fuzz=0 </wish.patch \
 && taskset -c 0-3 npx vite build \
 && mkdir /files \
 && { sed -n 's,^+++ b/,,p' /wish.patch; echo public/build; } | tar -c -T - | tar -x -C /files

# The old release has the wish from the start. For the new one it only lies ready: "pixelfed update URL bakery" adds it.
FROM machine AS machine-with-wish
ARG WISH
COPY --from=wish-old --chown=www-data:www-data /files /var/www/html
COPY --from=wish-new --chown=www-data:www-data /files /var/www/wishes/${WISH}

FROM machine${WISH:+-with-wish}
# Database, city list, keys, people and pictures: an ordinary start, the seed and an ordinary stop, without a network.
# So every image has its own passwords, and it must not go to a public registry.
RUN --network=none --mount=type=tmpfs,target=/run pixelfed build

ENTRYPOINT ["pixelfed"]
CMD ["serve"]
