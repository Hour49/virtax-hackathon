# Normalized save v1

[schema.json](schema.json) is an internal request to the save transaction. Access
constructs it after checking the pass and the calling VM; the guest cannot submit
this envelope directly. It deliberately contains no pass or signature to persist.

| Field | Type and limit |
|---|---|
| `version` | Exactly 1 |
| `person` | Shared ID, from the checked pass |
| `action` | 64 lowercase hex characters, from the checked pass |
| `step` | Integer 1–1,000, parsed from `x-app-step` |
| `contract` | Exactly `class-app-v1` |
| `operation` | One of the five write operations in the API catalog |
| `parameters` | The operation's typed path parameters; empty except for extras |
| `body` | That operation's typed input; `null` for extras deletion |

The repeat key is `(person, action, step)` within the machine's trusted database
world. With it store a fingerprint and the original status/body result. The
fingerprint is SHA-256 of compact UTF-8 JSON for
`{"body":...,"contract":...,"operation":...,"parameters":...}` with object keys
sorted recursively by Unicode scalar value, no whitespace outside strings and
literal Unicode. Escape only quote, backslash and the JSON control characters;
use `\b`, `\f`, `\n`, `\r`, `\t` for those five controls, lowercase `\u00xx`
for the others, and never escape slash. Extras allow only safe integers, with
no decimal point or exponent; encode them in shortest decimal form. Do not
normalize Unicode. Access computes the fingerprint once; storage compares it.

In one database transaction:

1. Take the gate's shared advisory lock and check that saving is open.
2. Lock/read the person's access row and check the current release and epoch.
3. Check current app and trial permissions, locking the rows those rules use.
4. Insert or inspect the repeat key. Same fingerprint: return its stored result.
   Different fingerprint: refuse. A prior answer cannot bypass revoked rights.
5. Check the rules that the save itself can change: one submission per pupil and
   assignment, a deadline after `now`, the extras quota. Then save the mutation and
   its successful result together, and commit.

Rules about rights come before the repeat key, so a stored answer never gets past
rights that were taken away. Rules about content come after it. Otherwise the second
click on "Hand in" would be refused, because the first one already handed in.

Retain repeat records for 24 hours and the life of a pass after the successful
save. Forms expire at most 24 hours after issue; a form must be rejected before purging its repeat
records could allow a second save. A failed operation does not consume a repeat
key. A transport failure may have committed; reuse the same action, step and
content only through a still-valid request and normal access checks.

The schema checks fields and bounds, not transaction isolation or retention.
The database adapter needs real transaction tests. This format is not a trusted
observation until the data service records its outcome; the guest cannot supply
the comparison trace used by the update tester.
