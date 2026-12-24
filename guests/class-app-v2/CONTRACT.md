# Classroom data contract v2

V2 is the v1 contract with the changes below. The normative request/response
shapes are [stub/schema-v2.json](stub/schema-v2.json); the HTTP catalog is
[stub/operations-v2.json](stub/operations-v2.json). Both use the same normalized
envelopes as v1; only `body` travels as JSON. The schema is self-contained.
This document specifies the real service implementation; the Python stub is a
local demonstration and does not implement production authentication or storage.

## Routes and operation names

All v2 routes start `/v2/`. V1 routes remain available to old clients. Operation
names are trusted trace names, not guest-controlled input. The only rename is:

| Old operation | V2 operation | Kind | V2 HTTP |
| --- | --- | --- | --- |
| `assignments.create` | `assignments.schedule` | write | `POST /v2/assignments` |

The other operations retain their names and read/write classification:

| Operation | Kind | V2 HTTP |
| --- | --- | --- |
| `me.get` | read | `GET /v2/me` |
| `assignments.list` | read | `GET /v2/assignments` |
| `submissions.list` | read | `GET /v2/submissions` |
| `submissions.create` | write | `POST /v2/submissions` |
| `messages.list` | read | `GET /v2/messages` |
| `messages.create` | write | `POST /v2/messages` |
| `extras.get` | read | `GET /v2/extras/{family}/{key}` |
| `extras.put` | write | `PUT /v2/extras/{family}/{key}` |
| `extras.delete` | write | `DELETE /v2/extras/{family}/{key}` |

There is no new endpoint for Upcoming work: it reads authorized assignments and
submissions, and uses `now` from `me.get`. There are no operation renames for
submissions, messages, extras or identity. Renamed PHP functions are internal and
are not data operations.

## Due date and time

Every stored v2 assignment and every v2 assignment request/response uses
`due_at` instead of `deadline`. Example:

```json
{"class":"class-7a","title":"Observe a leaf","instructions":"Describe its shape.","due_at":"2026-12-30T16:00:00Z"}
```

`due_at` is a real Gregorian date and UTC time, precisely
`YYYY-MM-DDTHH:MM:SSZ` (years 0001–9999, seconds 00–59). No offsets, fractional
seconds, leap seconds, missing time, `24:00`, or timezone inference. Validate the
calendar as well as the shape. Creation requires `due_at > now`, using the
service clock. Equality is refused on creation. A submission at the exact due
instant is on time; only a later submission is late. Missing work is overdue only
when `due_at < now`. Late hand-ins remain allowed.

Migration replaces each `deadline` key with `due_at`, preserving its exact value,
record ID, authorship, creation time and all submission references. Sort lists by
`(due_at, id)` ascending. No migration recomputes dates from the app's clock.
Reject missing, mixed (`deadline` plus `due_at`) or incorrectly typed fields.
The form asks for UTC date and time to the minute and sends seconds `00`.

## Teacher-only messages

V2 message create bodies and returned records require `teacher_only`, a JSON
boolean. It has no implicit default in v2. Nulls, numbers and strings are refused.
Existing messages migrate with `teacher_only: false`.

```json
{"to":"teacher-1","about_pupil":"pupil-5","text":"May we talk after class?","teacher_only":true}
```

A true value is permitted only for a pupil writing to a teacher of that pupil's
class, about that same pupil. Teachers may still write ordinary messages to their
pupils or linked parents. Parents still cannot send. Attempts by teachers or
parents to create a teacher-only message are refused. There are no message-edit
or visibility-edit endpoints in this release.

For **each** read, filter on the canonical record before any projection:

| Stored message | Allowed readers |
| --- | --- |
| `teacher_only: false` | V1 rules: sender, recipient, or linked parent of a pupil who is sender/recipient |
| `teacher_only: true` | The sending pupil and named receiving teacher only |

Being another teacher in the class, the pupil's parent, or a parent linked to
`about_pupil` never grants access to a private message. A filter only narrows
these rows. Private bodies, IDs and other fields must not appear in disallowed
list responses or derived counts. V1 and v2 share this policy. Membership/role,
pass, machine and version checks from v1 still apply; the private rule is not an
alternative authorization path. The sender retains a readable copy so they can
check that their message was sent.

## V1 requests against v2 data

Validate the incoming request using its declared version before translation.
Reject unrecognized versions, fields, methods, routes and query parameters.

- `/v1/me`, `/v1/submissions` and `/v1/extras/...` retain their exact v1 shapes
  and behavior; `now`, scopes, identity and save headers are unchanged.
- `GET /v1/assignments` reads authorized v2 records, preserves order, and emits
  `deadline = due_at`, omitting `due_at`. The same projection applies to the
  successful v1 assignment-create response.
- `POST /v1/assignments` requires `deadline`, validates it and maps it to
  `due_at`. It applies the same teacher permission and future-time check as v2.
- `GET /v1/messages` applies the privacy table **first**, then removes
  `teacher_only` from each allowed row. There are no placeholders for hidden
  rows. Authorized sender/teacher clients still receive ordinary v1 shapes.
- `POST /v1/messages` does not accept `teacher_only`. A valid v1 write becomes
  an ordinary v2 record with `teacher_only: false`; the response omits that field.
  It cannot overwrite, downgrade or expose any existing private message.

One request is one transaction. Recheck permissions before returning any stored
repeat-save answer. Include contract version and canonical operation in the
repeat fingerprint so the same save key cannot cross versions and receive an
incompatible response. A changed body, including a changed privacy flag, under a
repeat key is refused. Hold permission checks, mutation and repeat bookkeeping
under the same transaction. The stub uses a lock and restores its in-memory state
if validation of the saved result fails.

## Unchanged guarantees and limits

V1 role scopes, contact rules, field limits, positive numeric IDs, canonical query
integers, list limit (1,000), 1 MiB request and 5 MiB response limits all remain.
Lists refuse oversized results rather than truncate. Duplicate JSON/query/header
fields are refused. Text, IDs, authorship and timestamps retain their v1 types.
The app forwards `X-App-Pass` unchanged; v2 does not change the pass format.
Reads carry no save headers. Writes carry the router-issued `X-App-Form-Id` and
`X-App-Step` in 1–1000. The guest never creates form IDs or retries writes.

Every data refusal is HTTP 403 with exactly `{"error":"refused"}`, JSON content
and `Cache-Control: no-store`; no access reason or private data is returned.
No network answer is an unknown outcome, not a successful empty result.
Extras ownership, family quotas, trials, update gates, pass validation and the
real router's protections retain their v1 requirements. This stub implements
neither VM identity nor real passes, trials, update gates or durable migration.
The real service must implement those before production use.
