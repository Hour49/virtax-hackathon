# Invented school

[../seed.json](../seed.json) is the one hand-written source loaded by the fake
server and real database. [schema.json](schema.json) and the reference validator
check types, role counts, unique keys, references, class membership, message
participants and time ordering. IDs are stable. Do not generate a different
school at test startup. Every name and address is invented; email domains are
restricted to `example.test`.

The fixed clock is **2026-12-23T12:00:00Z**. This week is the UTC half-open interval
`[2026-12-21T00:00:00Z, 2026-12-28T00:00:00Z)`: Monday through the next Monday.
Live data uses the control clock supplied through `/v1/me`; guests do not ask
their own clock. Each test world gets this same fixed time.

| Field | Contents and limits |
|---|---|
| `version`, `school`, `now` | Format 1; invented school ID/name; fixed UTC time |
| `people` | Exactly 10 records: 2 teachers, 6 pupils, 2 parents; ID/name/role/email |
| `classes` | Exactly 2: `class-7a` and `class-7b`, with a `teachers` list and pupil list each |
| `parents` | Exactly 2 parent-to-children records |
| `assignments` | 1–1,000 public assignment records |
| `submissions`, `messages`, `extras` | 0–1,000 records each, with the API's field limits |

Every pupil belongs to exactly one class. A class has one or two teachers, and
every teacher teaches at least one class. `teacher-1` teaches both classes;
`teacher-2` also teaches 7b. Parent links point to pupils; all parents appear once in the link table.
`parent-1` has a child in each class. Submission pupils must belong to the
assignment's class, and `(assignment,pupil)` is unique. Message participants follow
the API rules. Extras have unique `(family,person,key)` values and the normal
4,096-byte limit. These are seed rules; they do not add another guest read API.

## Hard cases

| Case | Records |
|---|---|
| Two latest missed deadlines in a row | `pupil-1`, assignments 3 and 4; 1 and 2 handed in on time |
| Two missed, separated by successes | `pupil-2`, assignments 1 and 3; 2 and 4 on time |
| Only the latest missed | `pupil-3`, assignment 4 |
| Late hand-in | `pupil-4`, assignment 1, one hour late |
| Exactly at deadline | `pupil-4`, assignment 4; counts as on time |
| Two equal deadlines | Assignments 5 and 6, both 24 December at 16:00 UTC |
| Not yet due | Assignments 5, 6 and 8 |
| Nothing due this week | `pupil-5` and `pupil-6` in class 7b; deadlines on 18 and 29 December |
| One teacher across both classes | `teacher-1` teaches 7a and 7b |
| A pupil writing to both teachers | `pupil-5`, messages 5 and 6; both recipients teach 7b |
| An existing parent message | Message 3 is addressed to `parent-2` |
| Nonconsecutive misses from one teacher | Assignments 1, 2 and 3 are all set by `teacher-1` |
| A parent spanning two classes | `parent-1`, children `pupil-1` and `pupil-5` |
| Diacritics and an apostrophe | Ana Mără, Élia Vânt, Dorian O'Vale |
| Very long title and numbered steps | Assignment 5, title longer than 200 characters and six numbered sentences |
| Literal unsafe-looking text | Message 1 contains `<script>` and must be escaped |
| Same extra key, different people | Two `family-steps` records, one true and one false |

For the deadline cases, an assignment is due when `deadline < now`. A submission
counts as on time when `submitted_at <= deadline`. A late submission still
missed its deadline. Ignore future assignments when finding missed deadlines.
Order assignments by `(deadline,id)`; ties remain distinct assignments in that
order. These definitions remove date-dependent and tie-order ambiguity without
embedding an expected answer in the app.

The two valid seed examples show the populated school and the same school before
any wish has extras. They are format examples; the canonical school remains
`contracts/seed.json`. The behavior tests pin its hard cases so an accidental edit
cannot silently erase a test case.

## The school of the demo

[../demo-school.json](../demo-school.json) has the same format and the same rules. Only
the live database of a demo begins with it; no test world and no check uses it. It is
the canonical school with a shorter title and a later deadline for assignment 5, a later
deadline for assignment 6, five more messages (7 to 11) and no extras. Everything else is
equal, because an update runs checks that name the canonical rows on a copy of the live
data. `test_contracts.py` pins this list. The reasons are in
[spec 07](../../docs/specs/07-class-app.md#the-school-of-the-demo).
