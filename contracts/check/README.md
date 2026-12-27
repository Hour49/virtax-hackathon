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
appear in the matching list in `names` or in that vocabulary. Only a link can have
another text: [one that the check typed](#a-link-by-a-text-that-the-check-typed).
Labels also include submit button captions and radio-group legends. Keep names
free of leading or trailing whitespace and line breaks. Comparison is
case-sensitive. A new release keeps the names, or its owner says which label has
another text now (`label_renames` in `contracts/release`). A step then looks for
the new text. The frozen check itself stays as it is, and the code writer can
change neither.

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

Nine rules hold for every check, and the code-writing call is always told them:

- Show several things of one kind as table rows or as list items.
- Use a declared heading once on a page, and a declared link or label once on a
  page or once in each row or list item. A second one makes the target ambiguous.
- Put a declared heading first in its own `section`.
- Give each field a `label`, wrapping the control or linked by `for` to its ID.
- Put radio buttons in a `fieldset` with a `legend` naming the group.
- Let a field for something that can be saved show what is saved now.
- Give a new page a link in the menu, unless the person's own words say where to
  find it.
- Let the text of a declared link, heading, label or button be exactly its name,
  with nothing added, such as an arrow or a number.
- When a page lists things that people make, the title of each is a link with exactly
  that title.

Release 1 breaks the rule about exact names with an arrow in a link on its start page.
That link stays as it is, because the release is locked.

Checks and code come from separate calls. Freeze the check after testing it on
the base. Rebuilds and repairs follow the same projection rule, even though the
older update spec says the AI gets the locked check. The trusted runner retains
the whole check. Send failures using [failure v1](../failure/README.md).

## Finding things

Decode HTML entities, exclude script/style content, and collapse HTML whitespace
(space, tab, LF, CR, form feed) to one space before comparing visible text. Do not
fold case, accents, punctuation or non-breaking spaces. Ignore attribute order,
not text order. Preserve whitespace in preformatted content and form values.

For normalized visible text, every element separates words at its boundaries,
except this exact closed list of elements inside a line of text: `a`, `abbr`, `b`,
`bdi`, `bdo`, `cite`, `code`, `data`, `dfn`, `em`, `i`, `kbd`, `mark`, `q`, `s`,
`samp`, `small`, `span`, `strong`, `sub`, `sup`, `time`, `u`, `var`, `wbr`.
Those elements add no separator; their existing text whitespace still counts.
`br` separates words too. Collapse the separators with HTML whitespace as above.
Thus `<td>Ana</td><td>7b</td>` is "Ana 7b", while `An<b>a</b>` is "Ana".

What stands in a text field or a choice list is that field's value, and not text of the page.
Otherwise a page that refuses a form and shows again what was typed would look as if it
had saved it. Read such a value with `expect_field`.

| Selector | Meaning |
|---|---|
| `{"page":true}` | The page's single `main` element |
| `{"link":"Assignments"}` | An `a` element with exactly that normalized visible text |
| `{"heading":"Short steps"}` | A `section` or `main` whose first direct heading (`h1`–`h6`) has that text |
| `{"label":"Work"}` | A control with that explicit wrapping label or `label[for]` text; a radio group's `legend` names the group |
| `{"data_id":"assignment-5"}` | The element for that data record, with exactly that HTML ID |

An **item** is a `tr` with a `td`, or an `li`. A check never says which of the two
it means, because the code writer isn't told which one the check expects.

A link or label can repeat, such as a "Done" box for each step. Its selector then
takes an optional `within`, which limits the search to one place on the page:

```json
{"label": "Done", "within": {"item": "Choose a plant near your window."}}
{"label": "Done", "within": {"data_id": "assignment-5"}}
```

| `within` | Meaning |
|---|---|
| `{"item":"..."}` | The innermost item whose normalized visible text contains that literal text. An item is left out if an item inside it contains the text too |
| `{"data_id":"..."}` | The element with exactly that HTML ID |

The place itself must be found exactly once, by the same rules. Its text is data,
like expected text: it does not belong in `names`, and the code writer never sees
it. The label beside it is still a name and must be declared, and so must a link,
unless the check typed its text.

Three rules for whoever writes a check:

- To follow a link or send a form in a row, name it: `{"link": "Open", "within":
  {"data_id": "assignment-5"}}`, or the form's button in the same way. A data ID
  alone stops working when a wish or a release adds a second link or form to the
  row, and the code writer can't know why.
- The text of `item` comes from the test data, or from something that the check
  typed in earlier. A row that the new page has to invent, such as "Total", would
  be a name that the code writer was never told.
- Don't set one control twice in a `submit`. "Done" and "Done" within an item can
  be the same box. The schema can't see that, so the runner refuses such a check.
  Two different labels for one control are the page's doing: see `submit` below.

Exactly one match is required, except when an expectation explicitly counts
items. Zero matches produces `not_found`. Several matching forms, links, headings,
fields or items produces `ambiguous_target`, not a missing target. Never choose the
first silently, even when their text is equal.
The data IDs allowed in v1 are `assignment-<positive integer>`,
`submission-<positive integer>`, `message-<positive integer>` and
`person-<person ID>`. They must denote real data visible to the scene's person.
Both app releases preserve them. A wish may not invent other selector IDs, such
as `risk-box`. Arbitrary IDs used internally by HTML labels are fine; the check
still selects by visible label, not those IDs.

The schema checks the spelling of data IDs. Names in expected text or record
values are data, not selectors, and do not belong in `names`.

### A link by a text that the check typed

A check can make something, such as an assignment, and then open it by its title. That
title is data too, so it does not belong in `names`. Therefore the text of a `link` may
also be one that an earlier step of the same check typed into a text field: the whole
`value`, exactly as the check has it.

Earlier means earlier in the run, whoever did it: any step of a scene before, or a step
further up in the same scene. So a teacher can set an assignment in scene 1, and a pupil
opens it by its title in scene 2. Everything else is refused as a bad check: a part of a
text, another spelling, a text that a later step types, and one that was only chosen from
a list, a radio group or a checkbox. The document does not show which fields those are.
`contracts/validate.py` lets them through, and the runner refuses the check at the step
with the link, once a page has shown it.

If the form was missing or its step was not reached, as on the base, nobody made the
thing. Then the link is `not_found`, and the check is not at fault. The failure says that
a link was missing, and never which text. Take a title that the test data doesn't have.
Otherwise two links fit.

## Steps

Each step has exactly one of these keys. See the [examples](examples) for complete
documents.

| Step | Value and result |
|---|---|
| `open` | A relative path beginning with `/`, at most 512 characters; GET that page |
| `follow` | A link-text or data-ID selector; GET the selected link's destination. A data ID means that element if it is a link, otherwise the only link inside it |
| `submit` | `form`, `fields`, optional `button`; submit the selected form. The GET page after its 301, 302 or 303 response, or its own page if it answers without a redirect, is then the current page; 307 and 308 after POST are refused |
| `expect_status` | Integer 100–599; compare the last final page's HTTP status |
| `expect_text` | `target` selector and `contains` (1–4,096 characters); literal substring of normalized visible text |
| `expect_count` | `in` scope, exactly one of `exactly`, `at_least`, `at_most` (0–1,000); how many items the scope has |
| `expect_order` | `in`, `texts` (1–1,000 strings); the scope has as many items as `texts`, and each item's normalized text contains the text at the same place |
| `expect_absent` | `target`, `text`; that literal substring must be absent; a missing target fails |
| `expect_field` | `label`, optional `within`, `value` (0–4,096 characters); compare the field state using the value rules below |
| `expect_record` | Declared `record` name, `parameters` and `equals`; read this wish's saved extra through a trusted test port |

For counts and order, `in` allows a heading, data ID or page. Collect the items in
document order within that scope, both kinds together, leaving out an item that is
inside another one. A list of tasks inside a pupil's row therefore does not count.
These are fixed meanings, not selectors supplied as code.

`submit.form` allows a heading, label or data ID. A heading scope must contain
exactly one form; a label identifies its control's owning form; a data ID means that
element if it is a form, otherwise the only form inside it. `fields` has at most 32
entries of `label`, optional `within` and `value`, without the same label and place
twice. Fields are looked up inside the selected form. Values are strings of at most
4,096 characters. The same value rules apply to `submit` and `expect_field`: a
checkbox uses `"on"` for checked and `""` for unchecked; other values fail. A choice
list or radio group uses the selected option's visible text, not its HTML `value`.
Normalize that text as visible text above, and require exactly one matching option.
A radio group is found by its visible `legend` label, with options named by their
visible labels. Multiple groups with that label fail as ambiguous. Other inputs and
textareas take their text exactly, including whitespace. Multiple-selection lists
are not supported. An invalid value produces `invalid_field_value`, not an invented
successful save. The optional `button` is its visible caption. Without it, a form
that was selected by the label of a submit control is submitted with that control;
otherwise there must be exactly one. Keep the form's hidden fields, including the
router's `_form_id`; a check cannot replace them. Use the actual action and field
names from the page. Only same-origin POST forms with the supported encoding may
run. The runner sends the matching origin and keeps its router session outside the
VM.

Two entries of `fields` with different labels can end at the same control or radio
group. Then the page gave one thing two names, and the step fails with
`ambiguous_target`. Radio groups with the same HTML `name` in one form are one group,
whatever their legends say. The same label twice at one control is a bad check.

Paths and link/form/redirect destinations stay on the same origin. For targets
found on a page (link destinations, form actions and redirect locations), cut off
the literal `#` and everything after it before requesting the target. Resolve the
remaining address against the current page; an empty address uses the current
page. A percent-encoded `#` is not a fragment delimiter to strip. A path written
in a check or journey (`open`) must not contain a fragment at all.

Reject scheme-relative URLs, dot segments (including encoded ones), backslashes,
controls, invalid UTF-8 escapes and nested percent encoding. Apply those rules
after one strict percent decoding as well as checking the route's spelling;
encoded backslashes, controls and fragment delimiters are refused. Follow at
most five redirects; GET navigation follows 301/302/303/307/308 as GET. A POST
may redirect with 301, 302 or 303, always to a GET. Refuse 307 and 308 after a POST,
so the runner never repeats a write. A final 4xx/5xx page is observable by
`expect_status`. On a final 5xx page, which the router never shows to people, every
expectation that would pass is `expectation_failed`, also `expect_absent`, and so is
every `follow` or `submit` that would be sent; `open`, `expect_status` and
`expect_record` work as on any other page.

A failed action (`open`, `follow` or `submit`) ends its scene, and the later steps
of that scene are not reached. A failed expectation does not: the next step runs.
All scenes of one run share one fresh test database and run in order, so a pupil in
scene 2 sees the assignment that a teacher set in scene 1.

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
candidate; no step may fail on the candidate. The two runs must agree. Compare
each expectation by scene and step number.

An expectation also fails on the base if it was not reached because an earlier
action of its scene ended with `not_found`: a new page is behind a new link, and
the base has neither. No other reason for not reaching a step counts. Do not
`open` a route that the wish adds: the code writer isn't told that route.

`ambiguous_target` on the base is a bad check, and it is revised before freezing. If
only the candidate has it, the change put something on the page twice or gave one
control two names. Then it goes back to the code writer like any other failure, and
after the last try a person looks at it. Never rewrite a frozen check to make a patch
pass. Remove one change block at a time to report untested blocks; that report does
not automatically reject a visual-only change.

An accepted check is evidence with limited reach. It does not establish that the
implementation computes its answer correctly in every case.
