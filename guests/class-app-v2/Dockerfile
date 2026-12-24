FROM php:8.5-apache@sha256:482f5e761acf3dae9115046094165205ec33f6492de9d0f1fc714a634f2b2d5e
RUN a2enmod headers && a2dismod -f autoindex status
COPY config/apache.conf /etc/apache2/conf-enabled/class-app.conf
COPY config/php.ini /usr/local/etc/php/conf.d/class-app.ini
COPY public/ /var/www/html/public/
COPY lib/ /var/www/html/lib/
COPY pages/ /var/www/html/pages/
RUN rm -f /var/www/html/index.html && sed -i 's|DocumentRoot /var/www/html|DocumentRoot /var/www/html/public|' /etc/apache2/sites-available/000-default.conf
ENV APP_DATA_URL=http://127.0.0.1:9000
EXPOSE 80
