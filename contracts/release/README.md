# Release v1

[schema.json](schema.json) is the owner's immutable release manifest, not an
AI reply and not a switch decision. IDs use the shared 64-character limit.
Artifact paths are relative to the trusted release bundle, at most 240 ASCII
characters, without dot segments or symlinks. Verify all hashes before using a
bundle. Example hashes and image references are placeholders, not real artifacts.

| Field | Type and limit |
|---|---|
| `version` | Exactly 1, the manifest format |
| `id` | New release ID |
| `previous` | Expected previous release ID, or `null` for initial installation |
| `app` | Source archive `{kind:"source",path,sha256}` or immutable image `{kind:"image",reference}` |
| `migrations` | Ordered array, 0–100 entries `{id,path,sha256}` |
| `data_contract` | `{name,version,schema:{path,sha256},keeps:[...]}` |
| `policy_revision` | ID of the current data permission rules |
| `owner_checks` | 1–100 `{path,sha256}` check documents for the plain new app |
| `operation_renames` | 0–100 reviewed rename entries described below |
| `label_renames` | 1–100 reviewed label entries described below, or no key at all |

A SHA-256 digest is 64 lowercase hex characters. An image reference ends in
`@sha256:<digest>`; a floating tag alone is invalid. The source archive may only
unpack under its app workspace, never to absolute paths or through links. It is a
tar. Every text file in it has LF line ends only and one at its end, because the
change of a wish is applied to these files; a file with a zero byte is no text.
`previous` cannot equal `id`. Release IDs cannot be reassigned to changed content.

The list holds only the migrations that lead from `previous` to this release, and
all of them run, in array order. Their IDs and paths are unique, and an ID that an
earlier release used is an error. They affect only
the database, with no emails or other outside effects. The manifest itself
contains no command, script text, credentials, connection address or rollback
instruction. The executor verifies the files and records which migrations ran.

The data contract's `name` is the app: `class-app`, or the `app` of a package's `contract.json`, which is its
schema then (docs/specs/10-app-packages.md). Its version is 1–1,000. `keeps` is a distinct list of at most 20
older API versions still served through adapters. This is an owner's declaration
to test, not proof that an old app is safe. Every version obeys `policy_revision`,
including an old version using `/v1`. Owner check paths are unique and resolve to
locked check documents; plain B must pass them before testing wishes.

## Reviewed operation renames

Each entry has these fields. `renamed_fields` and `new_fields` can be left out:

```json
{
  "from_contract": "class-app-v1",
  "to_contract": "class-app-v2",
  "from": "messages.create",
  "to": "messages.send",
  "kind": "write",
  "renamed_fields": { "text": "words" },
  "new_fields": { "urgent": false },
  "reviewed_by": "owner-1",
  "reviewed_at": "2026-12-23T12:00:00Z"
}
```

This example shows the format, not a required v2 operation name. Operation names
are at most 64 ASCII characters matching `[a-z][a-z0-9_]*.[a-z][a-z0-9_]*`, where
the dot is literal. `kind` is `read` or `write`. Each source `(contract,name)` and
each destination `(contract,name)` occurs at most once. Entries go from an older
contract to this manifest's contract. This rules out chains, cycles and many-to-one
maps in one release. An operation with the same name and the same fields needs no entry.

`renamed_fields` maps an old field name of the request to the new one, with an unchanged
value. `new_fields` holds each field that the old contract does not have, with the
value that means "as before". A field name matches `[a-z][a-z0-9_]*`, at most 64
characters, and no two fields may get the same new name. An old field that is not
renamed keeps its name, so no other field may get that one. An operation that only
has new fields keeps its name: `from` and `to` are equal then. A field that is not in the
recording counts as `null`, so it is "as before" only if the entry says `null`. The recording
has the value that the service used, also when a contract gives a field a default. The person who
reviews the entry reviews its fields too.

The owner reviews the list before use. Verify that both operation names exist in
the respective trusted catalogs and have the same kind. The offline validator can
verify the v1 side; a later version's adapter must provide its catalog. A rename
changes only the names of the operation and its fields used by comparison. It cannot
change a person, data scope, value, order, number of writes or privacy rule; it cannot
hide a new write as an old read, and a new field with any other value than the one
for "as before" is a difference. Other payload/schema changes need a separately reviewed adapter
and compatibility tests, not a broader rename or an automatic noise exception.
Reject an unrecognized rename rather than guessing that two operations are equal.

## Reviewed label renames

Labels are the names of fields, the captions of buttons and the legends of groups.
An entry says that one of the app's labels has another text in this release, so that
the locked check of a wish can look for that one. It needs all four fields:

```json
{
  "from": "Title",
  "to": "Headline",
  "reviewed_by": "owner-1",
  "reviewed_at": "2026-12-23T12:00:00Z"
}
```

This example shows the format, not a label that a release really renames. Both texts
follow the rules for a name in a check. `from` is exactly one of the `labels` of the
app in [app-names.json](../check/app-names.json), and `to` is none of them. Each old
text and each new text occurs at most once. This rules out chains, circles and swaps
in one release. A link, a heading or an option of a list cannot be renamed here.

At least one step of an owner check must look for each new text as a label: a form,
one of its fields, its button, or the target of an expectation. A text that is only
declared in `names` proves nothing, because no step fails when the page does not have
it. The owner checks pass on the plain new app before any wish is tested, so a wrong
word in this list shows there and not in the wishes. For the same reason no step may
still look for an old text: that label is still there, so it was not renamed. The
offline validator sees only the manifest. Whoever reads the whole release enforces
both rules.

A release that renames no label leaves the key out, and an empty list is an error.
Otherwise one release could be written in two ways, each with another hash.

## Limits of the manifest

No field grants permission to switch or mark old code safe. An old-version safety
result must be tied to the exact code, new release, adapter and policy revision.
Unknown compatibility means unsafe. The switch is the live database transaction
that changes release and all affected epochs. The ledger records intent, but does
not override that transaction. After its commit, recover forward; never restore
the old database point. A migration failure before it follows the recorded
rollback plan while the gates remain closed. These are executor rules, not facts
that a schema can verify.
