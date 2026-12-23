# Router pass v1

[schema.json](schema.json) describes the decoded claims. It does not validate
signature, current time, request liveness or database state. All claims are
required, and no extra claims are accepted.

| Field | Type and limit | Meaning |
|---|---|---|
| `version` | Integer, exactly 1 | Pass format |
| `person` | Shared ID | Logged-in person |
| `app_version` | Shared ID | Version selected by the router; separate from format version. `main` means the main app and is never the ID of a version |
| `epoch` | Integer 1–9,007,199,254,740,991 | Current or trial epoch, never reused |
| `release` | Shared ID | Current live release, even for an old app version retained after an update |
| `machine` | Shared ID | Exact VM allowed to use the pass, mapped to its virtax identity in the ledger |
| `action` | 64 lowercase hex characters | Identity of this form action, or a fresh random read action |
| `request` | Shared ID | Unique active page-request ID made by the router |
| `issued_at` | Integer Unix seconds, 0–9,007,199,254,740,991 | Time of forwarding |
| `expires` | Same type; `issued_at < expires <= issued_at + 60` | Exclusive expiry time |

The router keeps an active-request record binding `request` to these claims,
the submitted form ID if any, the selected session and whether the request may
write. That record ends when the full page response is read, the request fails,
or the connection is cancelled. It never lives beyond expiry. New requests get
new request IDs and passes, including retries with the same action. The service
uses the recorded deadline, never a guest claim of whether a page is still open.

## Wire representation

The `x-app-pass` header is:

```text
v1.<payload>.<tag>
```

`payload` is unpadded base64url of the UTF-8 JSON claims, with no duplicate keys.
`tag` is unpadded base64url of the full 32-byte HMAC-SHA-256 of the ASCII bytes
`v1.<payload>`. Use the established HMAC implementation and its constant-time
verification API; this contract introduces no new cryptographic algorithm.
Reject other prefixes, padding, non-canonical base64url, wrong lengths and headers
over 4,096 bytes. Verify the received bytes before using the decoded claims; do
not reserialize JSON to verify the tag. The schema limits remain in force.

`control` creates a random 32-byte key at startup and keeps it only in memory.
No key enters a guest or stored fixture. A restart invalidates old passes and
the active-request table. The test token strings in the API fixtures are only
shape examples; they are not signed passes and must fail real authentication.

## Action identity

For a POST form, the router computes SHA-256 over this exact UTF-8 JSON array:

```text
["form-id","POST","raw-path-and-query","base64url-of-raw-body"]
```

Use compact JSON, ASCII escaping, no spaces outside strings, no slash escaping,
and unpadded base64url. The route and method are those actually forwarded. The
body is the original form body, including `_form_id`, before parsing or rewriting.
V1 accepts only the form media type described in the API contract, so content
type cannot change the interpretation under the same action. Encode digest bytes
as 64 lowercase hex characters. An identical resend has the same action; edited
content has another. Byte-different encodings count as different submissions.

The form ID is issued and checked by the router as described in the
[API headers](../class-app-v1/README.md#headers-and-the-form-id). A GET receives a
fresh random 32-byte action, formatted as hex, and its active request is read-only.
Action identity does not authorize a save; all normal access checks still apply.

## Runtime checks

Use the trusted control clock. Accept only `issued_at <= now < expires`, with no
expiry grace. The request must still be active and all claims must match that
record. Then check VM identity, running state and ledger version; private owner;
current release; and the person's current pair or unexpired trial pair. On `main`,
the epoch of the person's current version is right too, because everyone may fall
back to the main app. No
boolean `trial` claim can grant trial access. There is no guest-selected world.

For a save, check the gate, release, epoch, trial rules and app permission in the
same database transaction as the mutation. Do not return an old repeat answer
before these checks. Epoch counters must fail closed on exhaustion, never wrap.
Restarted or retained old code receives a newly authorized pass for the active
release. The old release's pass cannot write after a switch.
