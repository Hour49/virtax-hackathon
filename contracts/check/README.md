# Check document v1

[schema.json](schema.json) is the locked check. It has exactly three fields:
`version: 1`, `names`, and `scenes`. A scene has `as` (an invented seed person ID)
and an ordered `steps` array. Use 1–10 scenes, 1–50 steps per scene, at most 200
steps total, and at most 64 KiB of compact UTF-8 JSON. Each scene starts with
`open`; at least one step in the document is an expectation. There is no script,
regular expression, CSS selector, XPath, loop or evaluation. Record key patterns
have only the literal parameter substitution described below.

## Names are public to the code writer; scenes are not

`names` has exactly `links`, `headings`, `labels` and `records`. The first three
are lists of at most 32 distinct strings of 1–120 characters. They describe the
visible names the new code needs to implement. [app-names.json](app-names.json)
is the existing app's versioned visible vocabulary. Names used as selectors must
appear in the matching list in `names` or in that vocabulary. Labels also include
submit button captions and radio-group legends. Keep names free of leading or
trailing whitespace and line breaks. Comparison is case-sensitive. A new release
must preserve existing names or have the owner revise the locked check explicitly;
the code writer cannot change it.

`records` is a list of at most 32 descriptions of this wish's small records:

```json
{
  "name": "step",
  "key_pattern": "assignment-{assignment}.step-{n}",
  "meaning": "Whether this pupil has ticked this assignment step.",
  "example": {"done": false}
}
```

Each name is unique, 1–64 ASCII characters matching `[a-z][a-z0-9_-]*`. `meaning`
is 1–1,000 characters. `example` is a generic value showing the record's shape,
subject to the extras byte, depth and integer limits. It is not the expected
answer to a scene. `key_pattern` is 1–128 characters made from literal ASCII
letters, digits, dot, underscore and hyphen, and `{parameter}` placeholders.
A parameter name matches `[a-z][a-z0-9_]{0,31}`. Use at most 16 distinct
placeholders, each occurring once. Substitution must produce a valid extra key
starting with a letter or digit and no more than 128 characters. There are no
expressions, optional parts, escaping rules or regular expressions in a pattern.
Keep these descriptions unchanged during rebuilds so saved ticks are still found.

The code-writing call gets only `{"version":1,"names":{...}}`, produced by an
allow-list projection such as `code_names` in [rules.py](../rules.py). It gets the
wish, app code and invented seed separately. It never gets scenes, actors, steps,
counts, ordered names, expected record values or a check summary derived from
them. Names describe interfaces, not expected people or answers. The check
reviewer must keep that boundary too: a schema cannot decide whether arbitrary
prose or a record example is an answer disguised as an interface description.

Checks and code come from separate calls. Freeze the check after testing it on
the base. Rebuilds and repairs follow the same projection rule, even though the
older update spec says the AI gets the locked check. The trusted runner retains
the whole check. Send failures using [failure v1](../failure/README.md).

## Finding things

Decode HTML entities, exclude script/style content, and collapse HTML whitespace
(space, tab, LF, CR, form feed) to one space before comparing visible text. Do not
fold case, accents, punctuation or non-breaking spaces. Ignore attribute order,
not text order. Preserve whitespace in preformatted content and form values.

| Selector | Meaning |
|---|---|
| `{"page":true}` | The page's single `main` element |
| `{"link":"Assignments"}` | An `a` element with exactly that normalized visible text |
| `{"heading":"Short steps"}` | A `section` or `main` whose first direct heading (`h1`–`h6`) has that text |
| `{"label":"Work"}` | A control with that explicit wrapping label or `label[for]` text; a radio group's `legend` names the group |
| `{"data_id":"assignment-5"}` | The element for that data record, with exactly that HTML ID |

Exactly one match is required, except when an expectation explicitly counts
items. Zero matches produces `not_found`. Several matching forms, links, headings
or fields produces `ambiguous_target`: the check fails as a bad check, not as a
missing target. Never choose the first silently, even when their text is equal.
The data IDs allowed in v1 are `assignment-<positive integer>`,
`submission-<positive integer>`, `message-<positive integer>` and
`person-<person ID>`. They must denote real data visible to the scene's person.
Both app releases preserve them. A wish may not invent other selector IDs, such
as `risk-box`. Arbitrary IDs used internally by HTML labels are fine; the check
still selects by visible label, not those IDs.

The schema checks the spelling of data IDs. The runner must check that the data
record exists and the element really represents it. Names in expected text or
record values are data, not selectors, and do not belong in `names`.

## Steps

Each step has exactly one of these keys. See the [examples](examples) for complete
documents.

| Step | Value and result |
|---|---|
| `open` | A relative path beginning with `/`, at most 512 characters; GET that page |
| `follow` | A link-text or data-ID selector; GET the selected link's destination |
| `submit` | `form`, `fields`, optional `button`; submit the selected form and follow its 303 response |
| `expect_status` | Integer 100–599; compare the last final page's HTTP status |
| `expect_text` | `target` selector and `contains` (1–4,096 characters); literal substring of normalized visible text |
| `expect_count` | `in` scope, `items` (`rows` or `list_items`), exactly one of `exactly`, `at_least`, `at_most` (0–1,000) |
| `expect_order` | `in`, `items`, `texts` (1–1,000 strings); the complete ordered sequence of normalized item text must equal `texts` |
| `expect_absent` | `target`, `text`; that literal substring must be absent; a missing target fails |
| `expect_field` | `label`, `value` (0–4,096 characters); compare the field state using the value rules below |
| `expect_record` | Declared `record` name, `parameters` and `equals`; read this wish's saved extra through a trusted test port |

For counts and order, `in` allows a heading, data ID or page. Collect data rows
(`tr` with a `td`, not header-only rows) or `li` in document order within that
scope, excluding rows/items nested inside another selected row/item. These are
fixed meanings, not selectors supplied as code.

`submit.form` allows a heading, label or data ID. A heading scope must contain
exactly one form; a label identifies its control's owning form; a data ID must
identify a form. `fields` has at most 32 `{label,value}` pairs, without repeated
labels. Values are strings of at most 4,096 characters. The same value rules apply
to `submit` and `expect_field`: a checkbox uses `"on"` for checked and `""` for
unchecked; other values fail. A choice list or radio group uses the selected
option's visible text, not its HTML `value`. Normalize that text as visible text
above, and require exactly one matching option. A radio group is found by its
visible `legend` label, with options named by their visible labels. Multiple groups
with that label fail as ambiguous. Other inputs and textareas take their text
exactly, including whitespace. Multiple-selection lists are not supported.
An invalid value produces `invalid_field_value`, not an invented successful save.
The optional `button` is its visible caption. Without it there must be exactly
one submit control. Keep the form's hidden fields, including the router's
`_form_id`; a check cannot replace them. Use the actual action and field names
from the page. Only same-origin POST forms with the supported encoding may run.
The runner sends the matching origin and keeps its router session outside the VM.

Paths and link/form/redirect destinations stay on the same origin. Reject
scheme-relative URLs, dot segments, backslashes, fragments, controls, invalid
UTF-8 escapes and nested percent encoding. Follow at most five redirects; GET
navigation follows 301/302/303/307/308 as GET. A POST may redirect only with 303
to a GET, so the runner never repeats a write after 307/308. A final 4xx/5xx page
is observable by `expect_status`; a transport failure ends the scene.

## Trusted record expectations

The port uses the scene's person and test world, and applies current permissions.
It is not a guest endpoint. A check never contains a family ID. Every named
record means **this wish**, resolved from the trusted owner of this frozen check.
When inherited checks run, each keeps its own wish binding, not the newest wish's
family. The builder binds the generated code's extras client to the same family
through trusted build context outside the check. The family survives rebuilds.

```json
{
  "expect_record": {
    "record": "step",
    "parameters": {"assignment": 5, "n": 1},
    "equals": {"done": true}
  }
}
```

`record` must match a name in `names.records`. `parameters` must contain exactly
the placeholders in that definition, with no extras or missing entries. Each
value is a positive safe integer or a 1–64 character ASCII key segment starting
with a letter/digit and then allowing letters, digits, dot, underscore and hyphen.
Render integer parameters as decimal digits, without a decimal point or exponent;
replace the braced names literally. This example resolves to
`assignment-5.step-1`. With no placeholders, require an empty parameter object.
No step can override the family or person.

Read committed state after the preceding request. `equals` compares the entire
extra value: object order does not matter, while array order and JSON types do.
A missing record produces `record_not_found`, even when `equals` is `null`.
Use the trusted operation trace for comparisons of ordinary assignment,
submission and message writes; this step is for a wish's named small records.

## Model port boundary

The core model port carries the try number (starting at 1) and a last-failure
enum: `CheckFailed(Failure)` or `NotUsable { why }`, absent before the first try.
The try number and the last-failure variant/content are part of the reply-cache
input. Thus a change that cannot apply does not get the same cached broken reply
on the next try. `Failure` is [the bounded document](../failure/README.md);
`NotUsable.why` must describe parsing, application or build failure without frozen
expectation data. This contract does not add fields to the frozen check for retry
state. The core worker owns the Rust port and its cache-key tests.

## Acceptance is a runtime decision

Run the base and candidate twice, each time with a fresh fork and fresh seed
database. At least one expectation must fail on the base and pass on the
candidate; none may fail on the candidate. The two runs must agree. Merely
failing to find a link in the base is an action failure, not a discriminating
expectation: that check must be revised before freezing. Use `open` on the new
route followed by an expectation when necessary to test an absent base feature.
Compare each expectation by scene and step number. Never rewrite a frozen check
to make a patch pass. Remove one change block at a time to report untested blocks;
that report does not automatically reject a visual-only change.

An accepted check is evidence with limited reach. It does not establish that the
implementation computes its answer correctly in every case.
