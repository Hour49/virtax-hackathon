# A stand-in for the class app (W0-7), with the server settings of
# docs/specs/07-class-app.md. It is not the class app.
FROM php:8.5-apache@sha256:482f5e761acf3dae9115046094165205ec33f6492de9d0f1fc714a634f2b2d5e
RUN a2dissite -q 000-default
COPY standin.conf /etc/apache2/conf-enabled/zz-standin.conf
COPY standin.ini /usr/local/etc/php/conf.d/zz-standin.ini
COPY app /app
EXPOSE 80
