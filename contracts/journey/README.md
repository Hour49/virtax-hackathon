# Journey v1

[schema.json](schema.json) describes replay inputs, not an observed result or
an expected answer. It reuses the check's `open`, `follow` and `submit` actions,
selector meanings, visible-name rules and limits. It contains no expectations.

| Field | Type and limit |
|---|---|
| `version` | Exactly 1 |
| `id` | Shared ID for this journey |
| `now` | Fixed UTC time supplied by the tester to the data service |
| `source` | `{"kind":"seed"}` or `{"kind":"person","person":"..."}` |
| `names` | The visible-name lists and record descriptions defined by check v1 |
| `scenes` | 1–10 `{as,steps}` scenes, 1–50 action steps each, at most 200 total |

The document fits 64 KiB of compact UTF-8 JSON. For a seed journey, every actor
must be in [seed.json](../seed.json) and `now` equals its fixed clock. For a real
person's journey, every scene must use exactly `source.person`. A real journey
is private data: it is never sent to the model, committed as evidence or replayed
in another person's world. Our valid person example still uses invented data.

Start each run with a fresh test database and fresh app forks, the same clock,
and the same seed or authorized person's checkpoint. Scenes run in order with
shared database state within that run. Each scene gets its own authenticated
router session for `as`; a scene may not change person halfway through. Failures
are recorded, not silently skipped. An action failure stops that scene, unless it
is a step that can't be done.

A step can't be done if the page has no link, form, field or button that fits, or
several. The scene goes on then, because otherwise the pages of a wish would have
nothing to be compared with. The world records the step as not possible and opens,
with a GET, the address where the step ended with the wish, in A+. If the wish
took the step away, A+ can't do it either, and it is the address where the step
ended in A. After A come A2, B and B+, in this order. If no world can do the step,
nobody knows an address: each world records the page that it is on once more, as
not possible, and goes on from there.

For A, A2, A+, B and B+, each world has its own database. Use the same input
journey in each. Start A/A2/A+ from old data; migrate B/B+ independently before
replay. Reset all databases before testing another version. Derived journeys
take only navigation/submission steps from locked checks, preserving their order.
They retain the check's actor and names; they do not carry its expectations to
the code writer.

The tester records the final page status, relevant headers, parsed page and
trusted data-operation trace after each action. Writes compare operation, subject,
content, count and order exactly after the release's reviewed operation-name map.
Reads compare sets of `(operation kind, authorized data scope)`; repeated reads
and their order may differ, but access to another person's or class's data may
not. Raw pass, request, form and action tokens are transport metadata, not
business data to compare. They are never published in an observation.

A repeated form in a journey must reuse the actual form ID from that world's
page; never copy a token between worlds. Saved extras of a real person are checked
only inside that person's copy. Journey validity does not establish that the
journey reaches every relevant page; report unreached pages separately.
