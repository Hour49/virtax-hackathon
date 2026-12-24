# Contracts, version 1

These are the boundaries between the router, data service, class app, wish builder
and update tester. The JSON schemas define shape. The rules in each README define
meaning and checks that need runtime state. Both are part of the contract.

We use [JSON Schema 2020-12](https://json-schema.org/draft/2020-12/json-schema-core)
instead of OpenAPI: most of these documents are passed between modules, and one
schema vocabulary can validate both those documents and the HTTP operation data.
[The operation catalog](class-app-v1/operations.json) supplies the HTTP methods and
paths. It is not a new RPC endpoint.

## Validate everything

Install Python 3.10 or later and `uv`. From the repository root, run:

```sh
UV_CACHE_DIR="${TMPDIR:-/tmp}/virtax-formats-uv" uv run --locked --script contracts/validate.py
```

The first run downloads the locked packages from public PyPI. Later runs can use
`uv run --offline --locked --script contracts/validate.py` with the same cache.
There are no keys, paid services, model calls, Rust builds or live VMs involved.
The Python files are validation tools, not runtime service code. The only direct
dependency is [jsonschema 4.26.0](https://pypi.org/project/jsonschema/4.26.0/), an
MIT-licensed library with support for this schema draft. Its dependencies and
download hashes are in [validate.py.lock](validate.py.lock).

The command checks all schemas, validates the hand-written school, runs the
behavior tests, and checks every example against [examples.json](examples.json).
Each invalid example must fail with both the listed error code and the reason in
its name. An example missing from the manifest fails the suite. Every format has
at least two valid and three invalid examples; every API operation has a valid
request and response. A final `PASS:` line gives the counts.

[route-examples.json](route-examples.json) is the shared list of accepted and
refused `open` paths. Python validates each in both check and journey documents;
core tests read the same list through `Route::new` and both document types.

## Files and readers

| Format | Definition | Main readers |
|---|---|---|
| Class app API | [class-app-v1](class-app-v1/README.md) | App, access, fake server, database adapter |
| Check | [check](check/README.md) | Check writer and trusted runner; only names go to the code writer |
| Check failure | [failure](failure/README.md) | Trusted runner and code writer |
| Code change | [change](change/README.md) | Code writer and host applier |
| Pass | [pass](pass/README.md) | Router and access; the app only forwards it |
| Save | [save](save/README.md) | Access and the database transaction |
| Journey | [journey](journey/README.md) | Update tester and sharing factory |
| Release | [release](release/README.md) | Owner, update tester and database adapter |
| School | [seed.json](seed.json), [seed rules](seed/README.md) | Fake server, database loader, checks |
| School of the demo | [demo-school.json](demo-school.json), [what differs](seed/README.md#the-school-of-the-demo) | Only the live database of a demo |

[Decisions](DECISIONS.md) lists the gaps and conflicts settled here.

## Shared rules

- JSON is UTF-8, without duplicate keys, non-finite numbers or unknown fields.
  Omitted and `null` are different; use `null` only where the schema allows it.
- `version: 1` is the document format version. API contract versions such as
  `class-app-v1`, app version IDs, and release IDs are separate things.
- IDs are case-sensitive ASCII strings of 1–64 characters matching
  `[a-z0-9][a-z0-9_-]*`. Numeric record IDs and counters are positive integers no
  greater than 9,007,199,254,740,991. Zero is allowed only where specified.
- Times are real UTC dates in `YYYY-MM-DDTHH:MM:SSZ` form, with no fractional or
  leap seconds. The pass uses whole Unix seconds instead. No guest clock decides
  access, expiry or what counts as this week.
- String lengths in schemas count Unicode characters. Byte limits count compact
  UTF-8 JSON with literal Unicode, sorted keys and no spaces outside strings.
  Limit raw input to 1 MiB before parsing. Check and journey documents also have
  a 64 KiB compact JSON limit. The change format has its own byte limit.
- `$id` values under `https://example.test/contracts/` are local identifiers.
  Register the schemas from this folder; never fetch a reference from the
  network based on a supplied document.
- Text is data. Escape it when rendering HTML. A JSON string containing markup
  does not grant permission to render that markup or execute it.

Schema validity does not prove authorization, a valid signature, a working wish,
a safe migration, a real owner approval or a correct filesystem transaction.
Those checks belong to the runtime packages and are listed in the format docs.
The examples use invented data, placeholder artifact hashes and unauthentic pass
strings. No live behavior or performance is claimed by this validation suite.
