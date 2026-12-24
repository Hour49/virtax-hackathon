# Class app data API v1

[schema.json](schema.json) describes every request and response.
[operations.json](operations.json) binds their operation names to HTTP. The
`kind`, `operation`, `parameters`, `query`, `headers` and `status` fields are a
normalized representation for adapters and tests. On the wire only `body` is JSON;
path parameters, query parameters, headers and status use their normal HTTP places.
There is no endpoint that accepts an operation name from the guest.

## HTTP rules

- Requests and JSON replies use `application/json; charset=utf-8`. A bodyless
  request has `body: null` in fixtures and zero body bytes on HTTP. A 204 reply
  also has zero body bytes. GET requests cannot save.
- Operation names are stable names for trusted traces. Unknown methods, paths,
  parameters, query keys, fields, contract versions and duplicate query keys are
  refused. No SQL, arbitrary filters, includes or field selection are accepted.
- Parse numeric query values as canonical positive decimal integers, without
  signs, spaces or leading zeros. Filter IDs use the shared ID rules. A query
  filter restricts the allowed rows; it never broadens access.
- Lists contain `{"items": [...]}`. An authorized empty list is a success.
  Sort assignments by `(deadline, id)`, submissions by `(assignment, pupil, id)`,
  and messages by `(sent_at, id)`, ascending. There is no pagination. See
  "Long lists and senders" for the limits.
- One request has at most 1 MiB of raw input. The router caps a page response at
  5 MiB. Data responses also fit 5 MiB before sending; larger results are refused.
- `/health` is a guest endpoint with no data or pass, outside this data API.

## Long lists and senders

These rules belong to the data, so they are the same in every version of this
contract. The reasons are in `docs/specs/02-data-service.md`, "Long lists".

- Text size is the UTF-8 bytes of the stored text a person typed: `text` of a
  message, `title` plus `instructions` of an assignment. JSON escapes, other fields
  and field names do not count.
- `assignments.list` and `messages.list` return the newest items within 1,000 items
  and 409,600 bytes (400 KiB) of text, both inclusive. Take items by
  `(created_at, id)` or `(sent_at, id)`, descending, and stop before the first one
  that exceeds a limit. Never use `deadline` for this. Then sort as above.
  This is the only exception to "complete or refused": the answer has no field that
  says that older items are missing.
- `submissions.list` is never cut. Refuse it over 1,000 items or over 5 MiB.
- Apply rights and filters first. Rows they leave out do not count.
- One person may create 50 messages with 73,728 bytes (72 KiB) of text in 24 hours,
  and separately 50 assignments with 73,728 bytes, all inclusive. Count the rows of
  this author with `now - created_at` (or `sent_at`) below 86,400 seconds, to all
  receivers and classes and through every contract version, plus the new one. Refuse
  a save over a limit with the usual 403; it saves nothing and consumes no repeat
  key. Submissions and small records are not counted.
- Check the sender's limit after the repeat record, in the transaction of the save.
  Concurrent saves of one sender must not both take the last place.

## Headers and the form ID

Header names below are lowercase in normalized fixtures. HTTP names are
case-insensitive; reject duplicate identity or save headers, even with other case.

| Header | Sent by | Rule |
|---|---|---|
| `x-app-pass` | Router to app; app to data service | Required on every data request; at most 4,096 ASCII characters. Forward unchanged. See [pass](../pass/README.md) |
| `x-app-form-id` | Router to app; app to data service on writes | 32 lowercase hex characters, made from 16 random bytes by the router. Required on writes |
| `x-app-step` | App data client to data service on writes | Canonical decimal `1` through `1000`, encoded as a header string |

The router drops browser-supplied `x-app-*` and identity headers. On a page GET it
makes a form ID and sends it to the app in `x-app-form-id`. The HTML helper puts
that value in a hidden `_form_id` input in each form. The guest never makes this
ID, including after a fork. Forms use POST and `application/x-www-form-urlencoded`;
there are no file uploads in v1. A page may reuse its ID across forms: the method,
target and body also distinguish their actions.

On a submitted form the router reads exactly one `_form_id`, checks that it was
issued for this session, person, version, epoch and release, and checks the same
origin. It then supplies that ID in the header to the guest. The registry entry
lives at most 24 hours; expired or unknown forms are refused and must be opened
again. It remains usable for a double click. The router computes the action as
specified in [pass](../pass/README.md), signs when forwarding, and records the
submitted form ID with that active page request. The data service checks the
write's form header against that record. It does not trust a header by itself.

The app's data client numbers writes 1, 2, 3 within one page request. Reads do not
consume a number and must omit both save headers. A retry of one write keeps its
number and identical content; a different write gets the next number. The page
client cannot save from a GET. A failed page save is never automatically resent
by the router. A held POST is returned to the user if the release or version
changed before dispatch; its old form is never fed to new code.

Doorman gets the caller's address from the connection, resolves it with `WhoIs`
for every request, removes claimed identity headers and adds its own machine
identity over the authenticated local connection. That internal identity is not
an API field. The database world comes from the machine ledger, not the guest.

## People and operations

Every operation first requires a known running machine, a live valid pass tied
to that machine and version, the correct private-fork owner if applicable, and
the current release plus the person's current or unexpired trial version/epoch.
Only then apply the rules below. A school's owner is not an extra data role.

| Operation and HTTP route | Allowed reader or writer | Input and successful result |
|---|---|---|
| `me.get`, `GET /v1/me` | The person in the pass | No input. 200: person, `now`, classes, children and message contacts |
| `assignments.list`, `GET /v1/assignments` | Teacher's taught classes; pupil's class; parent's linked children's classes | Optional `class` filter. 200: assignments |
| `assignments.create`, `POST /v1/assignments` | Teacher of the supplied class | Class, title, instructions, deadline. 201: new assignment |
| `submissions.list`, `GET /v1/submissions` | Pupil's own; teacher's class; parent's linked children's | Optional `assignment` and `pupil` filters. 200: submissions |
| `submissions.create`, `POST /v1/submissions` | Pupil, for an assignment in their class | Assignment and work. 201: new submission for the pass's person |
| `messages.list`, `GET /v1/messages` | Sender, recipient, or parent of a pupil who is sender/recipient, subject to current privacy rules | Optional `about_pupil` filter. 200: messages |
| `messages.create`, `POST /v1/messages` | Pupil to a teacher of their class; teacher to their pupil or a parent linked to that pupil | Recipient, subject pupil and text. 201: message from the pass's person |
| `extras.get`, `GET /v1/extras/{family}/{key}` | Person in pass, for a family contained in that version | 200: `{"found":true,"value":...}` or `{"found":false}` |
| `extras.put`, `PUT /v1/extras/{family}/{key}` | Same owner/family rule; trial restriction below | `{"value":...}` replaces one value. 200: saved value wrapper |
| `extras.delete`, `DELETE /v1/extras/{family}/{key}` | Same owner/family rule; trial restriction below | No body. 204, including an already absent key |

For `me`, the person's public fields are `id`, `name`, `role`. A class contains its
ID, name, `teachers` (a list of public IDs/names), and a pupil roster. A teacher sees their full
class roster; a pupil sees only themself; a parent sees only their linked children
in that class. `children` is empty for non-parents. It lists a parent's linked
children. `contacts` lists only permitted message recipients, each with a public
person and the pupil IDs that may be used as `about_pupil` for that recipient.
Parents have no send permission and an empty contacts list. No API returns emails.
These fields let the app render names and forms without an unrestricted directory.

An assignment contains `id`, `class`, `title` (1–512 characters), `instructions`
(1–16,384), `deadline`, `created_by`, `created_at`. The service chooses the ID,
author and creation time. Creating it requires a deadline after `now`.

A submission contains `id`, `assignment`, `pupil`, `work` (1–16,384 characters)
and `submitted_at`. The service chooses the ID, pupil and time. A late submission
is allowed. There is one submission per `(assignment, pupil)`; another action
cannot replace it. A retry with the same save key returns the stored answer.
There are no assignment or submission edit/delete endpoints in v1.

A message contains `id`, `from`, `to`, `about_pupil`, `text` (1–8,192 characters)
and `sent_at`. The service chooses ID, sender and time. A pupil must use themself
as `about_pupil`; a teacher must teach that pupil, and the recipient must be that
pupil or their linked parent. Parents read but do not send. No teacher can
read a class's messages merely by teaching there. A parent cannot see another
parent's correspondence. Any later teacher-only privacy rule filters all these
paths, including `/v1/messages`; old contracts never override new privacy rules.

## Extras and trials

The owner of an extra is always the pass's person. Its full key is
`(family, person, key)`. A family ID survives rebuilds. The key is 1–128 ASCII
characters, starts with a letter or digit, and then allows letters, digits,
underscore, dot and hyphen. The JSON value is at most 4,096 UTF-8 bytes and 16
container levels deep. Numbers inside values must be integers between
-9,007,199,254,740,991 and 9,007,199,254,740,991, with no decimal point or exponent.
This keeps save fingerprints identical across PHP and Rust. Strings can represent
other numbers. Allow at most 1,000 records per `(family, person)`; overwriting an
existing key at the limit is allowed. Check quota and write in
the same transaction. Unknown families are refused even when the key is absent.

A trial may read authorized app data and extras of its included families. It may
write or delete only extras of its new wish family, in a trial-owned namespace kept
separate from accepted records. All app writes and writes to inherited families are
refused. In a trial, a read gives the trial's own record if there is one, otherwise
the accepted one. A delete in a trial is kept as "deleted": the key then reads as
absent in the trial, and accepting removes the accepted record too. The current
version reads and writes only accepted records. Accept promotes the new records in
the same transaction as the version change. No/expiry removes only the trial's
records. Restarting a trial clears its previous trial records. This prevents a
rejected trial from overwriting accepted ticks. A shared version's record copy is a
separate trusted transaction; these endpoints cannot copy another person's or
family's data.

## Refusals and repeats

Every request refusal returns status 403, `Content-Type: application/json`,
`Cache-Control: no-store`, and exactly this body:

```json
{"error":"refused"}
```

Do not vary the body, add a reason header, echo the pass, or reveal whether an
unauthorized record exists. This also covers malformed operations, state checks,
closed save gates, exceeded quotas and changed content under a repeat key. Only
the trusted log holds a typed reason, without page data or tokens. If no HTTP
answer arrives, the client reports an unknown outcome, never an empty success.
The uniform reply does not claim to hide timing differences.

Recheck access, release/epoch, trial rules and app permission before returning a
stored save answer. Gate, access row, permission rows, repeat record and mutation
belong to one transaction. See [save](../save/README.md) for the normalized record.
Each operation is one transaction; several writes from one page are not a single
transaction. The page must handle partial success without inventing success for
the remaining writes.
