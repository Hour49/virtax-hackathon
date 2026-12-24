# yours-checks

Runs a check document against a version, from outside its VM. `run::Runner` is the only door in. The rules are in
[contracts/check](../../contracts/check/README.md) and [contracts/failure](../../contracts/failure/README.md).

## What whoever uses it has to know

- **Keep `html5ever` out of the log, warnings too.** The parser writes a warning for each misplaced tag: one page made
  it write 209,302. At debug level it also logs the words of the page. The runner itself logs nothing.
- Reading a page is plain computing and blocks its thread, for up to about 0.25 s on a hostile page.

## Where it differs from a browser

It reads pages and fills in forms like Chromium 147, but it knows no styles and no scripts, and:

| What | A browser | Here |
|---|---|---|
| `<input type="submit">` without `value` | shows a word of its own, such as "Submit", and sends it | has no caption, so no check finds it by name |
| `required`, `min`, `max`, `step`, `maxlength`, `pattern` | can refuse to send the form | not looked at |
| `email`, `url` | drop spaces at both ends | keep them |
| `color`, `range` | always hold a value, such as `#000000` or the middle | hold what the page says |
| Years after 275760 | no date | a date |
| An empty file field | sends its name | sends nothing |

What stands in a `textarea` or a `select` is the value of that field and never text of the page, for `expect_text` as for
`expect_absent`. The same holds for the `value` of an `input`.
