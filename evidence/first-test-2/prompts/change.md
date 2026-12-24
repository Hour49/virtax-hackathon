{{app}}

# The task

A {{who}} uses this app and asks for a change, in their own words:

"{{words}}"

Write the code for it. It becomes a version of the app that only this person uses. What they didn't mention stays as it is.

# What your code must keep to

Afterwards our program checks your version. You can't see the check. It uses the app like a person: it opens pages, follows links, fills in forms and reads the texts. It finds what you added by these names, so use them letter for letter:

{{names}}

`links` are texts of links, `headings` are headings of sections, and `labels` are labels of fields, names of groups of radio buttons or captions of buttons. `records` is what your code has to remember. Fill in the places in `{...}` of the key. The `example` shows only the shape: use the same fields and the same types.

The check also relies on these rules:

{{rules}}

So that it runs:

- The app can't keep anything itself: no files, no sessions, no cookies. What it has to remember goes into records: `$api->saveExtra('family-steps', $key, $value)`, `$api->extra('family-steps', $key)` and `$api->deleteExtra('family-steps', $key)`. The first word is always `'family-steps'`, whatever the change is about. A key has at most 128 characters, and a value at most 4,096 bytes as JSON, with whole numbers only. Records belong to the person who uses the page, and they can only be read by their key.
- Saving works only when a form is sent, with `form_start()` and POST. Then go to `/page` or `/page?name=number` with a redirect, because the router refuses every other one.
- The router also refuses a form that sends one name twice. So give each field its own `name`, and not `name="box[]"`.
- The browser blocks scripts and styles inside a page. Styles go into `public/app.css`.

# Your answer

The change alone, in the format below. Our program reads it as it is, so no other words, no code fence and no blank lines between the blocks. This example changes one line of a file and adds a new file:

{{example}}

- SEARCH has whole lines from the file as it is above, and they must fit exactly one place in it. If they fit in two, add the lines before or after them.
- The blocks are applied one after another, so a block sees what the earlier ones changed. If one of them doesn't fit, nothing is changed.
- You can change and add files in `pages/`, `lib/` and `public/` that end in `.php`, `.css` or `.html`. Their names have only letters, digits, `-` and `_`.
- There can be 1 to 32 blocks, 16 files and 2,000 lines.
- If a line of code is one of the words `CHANGE 1`, `SEARCH`, `REPLACE`, `CONTENT`, `END` or `DONE`, or starts with `FILE ` or `NEW `, put a `\` in front of it.
