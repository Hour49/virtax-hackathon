{{app}}

# The task

A {{who}} uses this app and asks for a change, in their own words:

"{{words}}"

Write a check for it: a JSON document that our program runs against the app, first without the change and then with it. Someone else writes the change. They don't see your check, only its `names`.

- The check must fail on the app as it is above, and pass on every right solution.
- Test what the person asked for, with the people and the work of the invented school. Pick the cases that a wrong solution would get wrong.
- Don't ask for more than the person did. A right solution can look different from the one you have in mind.
- Our program reads the texts, links and forms of a page. It can't see colours, sizes or positions. If nothing of what the person asked for can be seen that way, don't make something up. Answer with this one line: NO CHECK

Whoever writes the change gets the person's words, the app, your `names` and these rules. So you can rely on this, and on nothing else:

{{rules}}

# The document

It has three fields: `version`, which is 1, `names` and `scenes`.

## `names`

`links`, `headings` and `labels` are lists of texts that the new code must use: for a link, for the heading of a section, and for a field, a group of radio buttons or the caption of a button. Each has at most 32 texts of 1 to 120 characters. These are in the app already, so you can use them without listing them:

{{vocabulary}}

`records` lists what the new code must remember for a person, if anything. Every person has records of their own. An entry has four fields:

- `name`: small letters, digits, `_` and `-`, starting with a letter.
- `key_pattern`: the key of the record, made of letters, digits, `.`, `_` and `-`, with places to fill in, such as `shelf-{number}`. A name of a place has small letters, digits and `_`.
- `meaning`: what is remembered, in one sentence.
- `example`: a value that shows the shape: any JSON, with whole numbers only.

Whoever writes the code reads `names`. So it says how to call things, and never what the right result is.

## `scenes`

A list of 1 to 10 scenes. A scene has `as`, the ID of a person of the invented school, and `steps`, a list of 1 to 50 steps, together at most 200. The first step is `open`. All scenes run one after another in the same school, which starts as shown above and without any records. So a later scene sees what an earlier one saved.

A step has exactly one of these fields:

| Step | Value | What it does |
|---|---|---|
| `open` | `"/assignment?id=5"` | Opens this address |
| `follow` | a link, or a data ID | Goes where this link leads. A data ID stands for the only link in that element |
| `submit` | `{"form": ..., "fields": [{"label": "Title", "value": "..."}], "button": "..."}` | Fills in a form and sends it. `form` is a heading, a label or a data ID: the only form in there, or the form of that field or button. `button` can be left out if the form has one button, or if `form` names it |
| `expect_status` | `200` | The HTTP status of the last page |
| `expect_text` | `{"target": ..., "contains": "..."}` | The target has this text somewhere in it |
| `expect_absent` | `{"target": ..., "text": "..."}` | The target is there, and doesn't have this text |
| `expect_count` | `{"in": ..., "exactly": 2}`, or `at_least`, or `at_most` | How many items are in there |
| `expect_order` | `{"in": ..., "texts": ["...", "..."]}` | There are as many items as texts, and each has its text in it, in this order |
| `expect_field` | `{"label": "...", "value": "..."}` | What a field holds now |
| `expect_record` | `{"record": "name", "parameters": {"number": 4}, "equals": ...}` | This person has a record with this key, and it is exactly this value. `parameters` fills in the places of the key |

If `open`, `follow` or `submit` fails, the rest of the scene is skipped. After a failed `expect_...` the scene goes on.

A target, or the place for `in`, is one of these:

| | |
|---|---|
| `{"page": true}` | The content of the page. The menu and the top of the page don't belong to it |
| `{"link": "..."}` | The link with exactly this text |
| `{"heading": "..."}` | The section whose first heading is exactly this. The content of the page counts as a section too |
| `{"label": "..."}` | The field with exactly this label, or the button with this caption |
| `{"data_id": "assignment-5"}` | The element for this thing. There are `assignment-`, `submission-` and `message-` with a number, and `person-` with the ID of a person, for example `person-pupil-1`. No other IDs |

`in` can't be a link or a label. An item is a table row or a list item. One that is inside another item doesn't count.

**There must be exactly one that fits.** With none, or with two or more, the step fails. Our program never takes the first of several. A link or a label that is there once in every row gets a `within`, which says in which row: `{"label": "Done", "within": {"item": "..."}}` is the one in the row or list item that has this text in it, and `"within": {"data_id": "..."}` the one in this element. `within` also works in `fields` and in `expect_field`.

Things to keep in mind:

- Don't open an address that the change adds, because nobody tells the other person which one you expect. Go there by a link.
- Whoever writes the code doesn't see the text of `item`. So take it from the invented school, or from something that your check typed in before.
- To follow a link or send a form in a row, name the link or the button, and the row. The change could put a second one there.
- Fields: a tick box has the value `"on"` or `""`. A list or a group of radio buttons has the text that is chosen. All others have their exact text.
- Texts are compared letter for letter. Line breaks and several spaces count as one space, except in fields. There is also one between two cells, rows or paragraphs.

## An example

For another school, where a pupil asked for a place to keep the number of their locker:

{{example}}

# Your answer

The JSON document alone. Our program reads it as it is, so no other words and no code fence.
