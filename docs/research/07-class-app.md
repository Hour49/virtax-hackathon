> Research result for [spec 07](../specs/07-class-app.md), December 2026. Ideas only, no copied code. What we decided is in the spec. It can differ from this text.

# R-7. Class app: PHP base, page parts, test data

23 December 2026. **[ran]** = tried today in Docker on a desktop (not virtax, not a fork). **[source]** = read in the linked page or code. **[ours]** = our proposal, unproven.

## 1. Answer

Use the official `php:8.5-apache` image (Apache prefork with mod_php): one process to start, no worker code that keeps state, no framework, no Composer, no JavaScript, with a fixed number of children and OPcache that checks file times on every request. Each page is one new file found by name, built from a few shared helpers that escape output, render forms with a random ID, and take both the data and **the current time** from the data service. Test data is one hand-written, fixed JSON school with a fixed "now", used by the stub, the real database and the test worlds.

## 2. Server options

| Option | What it does | Licence, activity | Fit |
|---|---|---|---|
| [Apache + mod_php](https://hub.docker.com/_/php) ([httpd](https://github.com/apache/httpd), [PHP](https://github.com/php/php-src)) | PHP runs inside a few forked Apache processes; all state is dropped after each request | Apache-2.0 and PHP Licence 3.01; both pushed today; PHP 8.5 has [security fixes to end 2029](https://www.php.net/supported-versions.php) | **Yes** |
| [FrankenPHP](https://github.com/php/frankenphp) | Go web server with PHP inside; classic or worker mode | MIT, v1.14.2 on 17 Dec 2026, 133 open issues and PRs | No. Much more memory touched (below). In [worker mode](https://frankenphp.dev/docs/worker/) statics, globals and the `mt_rand` seed survive requests, and changed files need a watcher or restart |
| [Built-in server](https://www.php.net/manual/en/features.commandline.webserver.php) | `php -S`, optionally several workers | Part of PHP | Measured about like Apache, but the manual says it is not for production, which a judge will notice |

PHP-FPM needs a second server (nginx or Caddy) and a second process to supervise, for the same PHP. Not measured.

**[ran]** Memory written by the server's user processes, from Linux soft-dirty bits, as a rough stand-in for what a fork would have to store itself. Tiny two-include page, 40 rows, 200 warm-up requests, 3 runs, range.

| Server | After 1 request | After 100 more | 10 s idle | PSS |
|---|---|---|---|---|
| Apache, 4 children | 0.38-0.40 MiB | 1.6-1.7 MiB | 0.02 MiB | 31-34 MiB |
| `php -S`, 4 workers | 0.36-0.41 MiB | 1.7 MiB | 0.06 MiB | 29-31 MiB |
| FrankenPHP classic, default threads | 14.3 MiB | 14.7-18.4 MiB | 6.0 MiB | 97-98 MiB |

Limits: no guest kernel or fork, thread count not matched, huge pages may inflate FrankenPHP. Not for publishing. Scripts: (local script, not kept).

## 3. State of the art, and how far we go

Snapshot-based systems warm the runtime, take the snapshot, then repair what must differ per copy. virtax already [reseeds the kernel's random pool, sets the clock and changes addresses and host name on a fork](https://docs.virtax.dev/concepts/points.md) **[source]**. We only add: warm before the clean point; keep nothing random, timed or connected inside PHP; no JIT or preload. For pages: server-built HTML that works without script, after the [W3C form notices tutorial](https://www.w3.org/WAI/tutorials/forms/notifications/), the [GOV.UK error summary](https://design-system.service.gov.uk/components/error-summary/) and [WCAG 2.2](https://www.w3.org/TR/WCAG22/) AA.

## 4. How ours should work [ours]

**Server settings.** `StartServers`, `MinSpareServers`, `MaxSpareServers`, `MaxRequestWorkers` all 4; `MaxConnectionsPerChild 0`; `KeepAlive Off`; `opcache.validate_timestamps=1`, `revalidate_freq=0`, `file_update_protection=0`, `jit=disable`; fixed `date.timezone`.

**Changed files. [ran]** With default settings a changed file was served stale at once and new after 3 s. With `revalidate_freq=0` it was new at once. With `validate_timestamps=0` it stayed old. With the **same modification time** as before, new content was never picked up: OPcache [compares only the time](https://github.com/php/php-src/blob/PHP-8.5/ext/opcache/ZendAccelerator.c). So whatever writes a patch must not preserve or pin file times. Also, files younger than [`file_update_protection`](https://www.php.net/manual/en/opcache.configuration.php) (2 s) are not cached at all, so a point taken right after a patch would be cold.

**Warm-up.** `/health` calls `opcache_compile_file` on every PHP file and returns. No data, no pass, nothing personal in the clean point. OPcache is shared by all children, so this warms all of them.

**Rules against fork surprises.**
- `random_bytes`/`random_int` only. `mt_rand`, `rand`, `uniqid`, `shuffle`, `array_rand` can repeat across forks if seeded before the point ([related PHP issue](https://github.com/php/php-src/issues/21351)).
- A new connection to the doorman per call; no persistent cURL or socket handles.
- Never `time()` or `date()` for "today": `/v1/me` returns `now`.
- No sessions, cookies or files written. No APCu.

A grep test in CI bans these calls, also in AI patches.

**Layout.**

```text
public/index.php   front controller (Apache FallbackResource), name ^[a-z-]+$ -> pages/<name>.php
public/app.css     about 100 lines of our own
pages/<name>.php   returns title, menu label, roles, handler. The menu is built from these
lib/api.php        one function per data operation
lib/html.php       h(), layout(), table(), form(), errors(), notice()
```

A new page is one new file: no route table or menu to edit ([FallbackResource](https://httpd.apache.org/docs/2.4/mod/mod_dir.html) is core Apache). Inside a page, keep short named functions (load, render one item), so a patch touches a few lines. No plugin or hook system. Elements carry stable IDs made from data IDs (`assignment-12`) for checks.

**Accessible parts.** `lang`, own `<title>`, viewport meta, skip link, `nav` with `aria-current`, one `main` and `h1`, table `caption` and `th scope`, a `label` on every control, real buttons for ticking. Errors: summary on top linking to each field, same text beside it, "Error: " in the title, [`autofocus`](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Global_attributes/autofocus) on the summary (`tabindex="-1"`). After a save: 303 redirect, notice before the `h1`. CSS: one column, reflow at 320 px, visible focus, 24 px targets, no inline styles (content policy). Check by hand with keyboard and phone width.

**Test data.** `seed.json`, typed by hand, no generator: school, classes 7a and 7b, 2 teachers, 6 pupils, 2 parents (one with a child in each class), a fixed `now`, emails under [`example.test`](https://datatracker.ietf.org/doc/html/rfc2606). Built-in cases: two missed deadlines in a row (positive); two missed but not in a row, and only the latest missed (negatives); late hand-in; assignment not yet due; two with equal deadlines; one child with nothing this week; a name with diacritics and one with an apostrophe; a very long title; a message containing `<script>`; long assignment text written as numbered sentences.

**Dependencies:** none beyond the image (curl, mbstring and DOM are in it **[ran]**). Pin it by digest. CSS alternative: [simple.css](https://github.com/kevquirk/simple.css) (MIT, v2.3.7, pushed 18 Dec 2026). Not [Pico](https://github.com/picocss/pico): archived.

## 5. Changes to spec, contracts and packages

1. **07 and D9:** name `php:8.5-apache` with mod_php, the OPcache settings, the layout, the fork rules and the warm-up.
2. **02 / W0-3:** `/v1/me` returns `now`. Live: database time. Test worlds and checks: a fixed time from the seed, the same in all four worlds. Without this, "this week" and "missed" checks change with the date.
3. **07 pupil wish:** the fork has no internet, so no AI splits tasks while the app runs. Say "split into its sentences or lines" (or the pupil types the steps).
4. **03:** the router drops app cookies, so the app cannot do CSRF tokens. The router must refuse app POSTs whose `Origin` / `Sec-Fetch-Site` is not the app's own, and the check runner must send it.
5. **07 data:** list the seed cases and the 2+6+2 split; one `seed.json` for stub (W0-7) and database (W1-6).
6. **01 "How a fork is made":** clean point only after `/health` has warmed OPcache.
7. **04:** patched files get a new modification time; never restore old times.
8. **W1-13:** measure Apache on virtax with real pages; also compare `apachectl graceful` after a patch against no restart, which tests D9's assumption.

## 6. Traps

- Preserved or pinned file times leave OPcache stale **[ran]**.
- Apache's default spare-server settings start and stop children, writing memory in an idle fork.
- The front controller builds file paths only from the allow-listed name.
- FrankenPHP worker mode had a [session leak between requests](https://osv.dev/vulnerability/CVE-2026-24894) (found by search, not read in full).

**Not checked:** anything on virtax (point, fork, clock, real memory after a fork); how virtax starts this image's command; PHP-FPM; memory after a graceful restart; whether `opcache_compile_file` under `/health` fills the cache as expected; the pages in a browser or screen reader.
