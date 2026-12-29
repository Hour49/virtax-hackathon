# Classroom, release 2

A small school app for pupils, teachers and parents. Server-rendered PHP and CSS;
no framework, Composer, JavaScript, database, app cookies or sessions.

From the repository root, run:

```sh
guests/class-app-v2/test
```

This builds the three images in parallel, starts fresh app and development-stub
containers, runs independent source/stub tests beside browser tests, checks PHP
and Apache, checks disposable pages and the extras client, and removes its containers
and networks even on failure. Docker and
Python 3 are the host prerequisites. The first build downloads public images and
test dependencies. No paid services or credentials are used.

Browser checks run in Chromium with page JavaScript disabled. Screenshots of all
pages for all three roles at 390 and 1280 pixels go into `screenshots/`. Use
`--screenshots /absolute/directory` to put them elsewhere. The check also tests
reflow at 320 pixels. Screenshot files are not included in the app image.

To click through the app:

```sh
guests/class-app-v2/test --serve
```

It says what its address is for: the school app alone, without our server. Open
`http://127.0.0.1:<port>/__dev` and choose any of the ten
invented people. Return to `/__dev` to switch. Press Enter or Ctrl-C in the terminal
to remove the containers. Only the development router publishes a host port, bound
to loopback. The app lives on an internal Docker network with the stub.

## Pages

| Path | Who | Use |
| --- | --- | --- |
| `/` | Everyone | A start page for their role |
| `/assignments` | Everyone | Assignments in due order; optional `class` filter |
| `/assignment?id=5` | Everyone | Instructions and visible hand-ins; pupil hand-in form |
| `/submissions?assignment=1` | Teacher | Class roster, work and hand-in status |
| `/new-assignment` | Teacher | Set an assignment |
| `/messages` | Everyone | Read messages; pupil and teacher compose forms |
| `/upcoming` | Everyone | Future assignments in due order and visible hand-in status |
| `/health` | No identity needed | Warm every PHP file in OPcache, return JSON |

Pupils can mark a message “Only for the teacher”. Only its sender and receiving
teacher may read it; the data service applies this restriction on both v1 and v2
routes. Ordinary messages retain their v1 visibility. Parents read shared
messages but cannot send. See [CHANGES.md](CHANGES.md) and [CONTRACT.md](CONTRACT.md).

## App boundary

Build the app alone with `docker build -t classapp2-local guests/class-app-v2`.
The base is the official `php:8.5-apache` image pinned by digest in `Dockerfile`.
Only `public`, `pages`, `lib` and the server settings enter that image.

[label-renames.json](label-renames.json) proposes the labels that have another text
than in release 1, each with `from`, `to` and `why`. `releases/make` puts them into the
manifest of the release, where the owner reads each one. It is not in the image. It has
one entry, and the owner has read it (#144).

Set `APP_DATA_URL` to the doorman's HTTP address (default
`http://127.0.0.1:9000`). The router supplies `X-App-Pass` on each request and
`X-App-Form-Id` for forms. The app forwards the pass unchanged. Reads omit save
headers; writes use the router's form ID and steps starting at 1 for that page
request. A failed write is never retried automatically. Saves use a 303 redirect.
The next GET reads committed data. A refusal is shown as a refusal; a missing or
invalid data response is shown as unavailable or an unknown save outcome.

The app takes `now` exclusively from `/v2/me`. All displayed times and due-time
inputs use UTC, stated next to the input. Incoming text is escaped on output,
including values redisplayed after validation errors. The contract's visible
names and record IDs are preserved.

`public/index.php` discovers `pages/<name>.php`; the returned metadata supplies
roles, menu order and the handler. Names may contain ASCII letters (either case),
digits, `_` and `-`; there are no subfolders in `pages/`. New pages need no central
route or menu edit. For example, save this as `pages/Week2_notes.php` and open
`/Week2_notes`:

```php
<?php
return [
    'menu' => 'Week two',
    'roles' => ['pupil', 'teacher', 'parent'],
    'order' => 50,
    'handler' => static function (DataApi $api, array $me): string {
        echo '<h1>Week two</h1>';
        return 'Week two';
    },
];
```

Page files return metadata without producing output; put rendering and data calls
inside the handler. Use closures to avoid shared function names. A page with a
syntax error, conflicting declaration, invalid metadata or load exception is
omitted from the menu, shows an unavailable page at its route, and fails `/health`.
Other pages remain available. `lib/pages.php` handles this loading boundary.
The front controller loads each shared helper module independently before page
discovery. A failed module is logged without its error text, makes `/health` fail,
and disables only pages declaring that dependency with `$requireLibrary('name')`.
The loader reserves the modules' declared exports even when a file is damaged,
so an added page cannot claim their function names first. When adding an export
to these shared modules, keep its name in `load_libraries()` alongside its module.
Unexpected errors are logged as class, file and line only, with no exception
message or trace. Use `PageError($safeMessage, $status)` only for text intended for
the person using the page; all other exceptions get the general error sentence.

`lib/api.php` owns v2 data calls, including `/v2/extras/...`. Its `extra($family, $key)` preserves the contract's
`found` flag: a missing record has no `value`, while a saved null has `found: true`
and `value: null`. `saveExtra($family, $key, $value)` returns the saved `value`;
`deleteExtra($family, $key)` has no return value. Both use the same form ID and
increasing save steps as the other writes. Family and key are encoded separately.
`lib/html.php` normalizes posted CRLF to LF before validation and owns escaping,
forms, errors, dates and layout. `lib/assignment-detail.php` owns assignment sections, `lib/message-view.php` renders messages,
and `lib/upcoming.php` selects and sorts future work.
No inline styles, scripts, external fonts or external assets are used.
The app sets a restrictive content policy; the real router must still supply its
own browser protections and validate same-origin forms.

Apache has four prefork workers and keep-alive off. OPcache checks timestamps
on every request, with no file update delay, JIT or preload. A patch must give
changed files a different modification time. Call `/health` before a clean point;
it reports failure if a page cannot be loaded or any PHP file cannot be compiled. This is a desktop Docker
implementation; it makes no claim about virtax fork behavior or isolation.

## The development stand-in

`stub/` is deliberately separate from the app. It loads the real
`contracts/seed.json` and migrates it in memory to v2 (`due_at` and
`teacher_only: false`). Its local validator loads only the v1/common schemas and
its own v2 schema; it does not scan other contract directories. Both API versions
operate on that single v2 data set. It holds data in memory and loses all changes on restart. It provides scoped
rosters, contacts, assignment/submission/message permissions, extras for every
wish family, uniform refusals and repeat-save handling. Each operation
holds a lock, and permissions are rechecked before a repeated answer is returned.

The development router issues form IDs, remembers their person/session for at
most 24 hours, rejects foreign origins and reused forms from another person,
strips browser identity headers, and keeps each opaque development pass active
only while a page is being served. The action digest follows the contract's
raw-form identity rule. These tokens are **not production signed passes**. This
stub does not simulate virtax identity, version changes, trials, update gates,
real authentication, durable storage or browser frame isolation. Those need the
real router/data service and their own tests.

Test-only failure injection, inspection and a fixture hook for changing parent–child
links exist only when
`CLASSAPP_TEST=1`; `--serve` leaves them disabled. They are never in the app image.
The stub binds to loopback when run directly. Its Docker image listens inside
its container; the runner publishes only the router's loopback host port.

## Verification limits

Containers are named `classapp2-*`, published only on 127.0.0.1, and removed after
the run. Only this app and the allowed contract inputs are mounted into tests.

The default command runs every check. Image builds, source/stub tests, browser tests,
PHP lint and Apache checks use independent parallel jobs; runtime and disposable-page
checks run afterward because they modify the app container. `--review-only` runs
only the disposable-page checks during development.

The tests cover all three roles, all ten people, all three forms without
JavaScript, escaping, role refusals, private message visibility across both API versions, duplicate saves,
error preservation, real contract response examples, keyboard navigation,
responsive layout, page IDs, labels, source guardrails and server configuration.
They do not prove accessibility in every assistive technology or real-service
security. No virtax run is part of this package.

The real production data service and its migration are not included. CONTRACT.md
is the implementation handoff for that service. Run and visual-review results are
recorded separately in the requested release report.
