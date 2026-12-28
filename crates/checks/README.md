# yours-checks

Runs a check document against a version, from outside its VM. `run::Runner` is the only door in. The rules are in
[contracts/check](../../contracts/check/README.md) and [contracts/failure](../../contracts/failure/README.md).

## What whoever uses it has to know

- It reads pages with [yours-pages](../pages/README.md): what a person sees, the limits of a page, how long reading can
  block a thread, and why its parser stays out of the log.
- The runner itself logs nothing.
- Some bad checks show only on a page, so a refusal can also come after requests were sent: `BadCheck` for one label twice at
  one control, and `NotTyped` for a link by a text that was chosen from a list and not typed.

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

## For the app of a package

`Runner::of` takes the app's names and people from its package ([spec 10](../../docs/specs/10-contract-format.md)). `examples/play_package.rs` plays
checks against the app with the stand-in of `guests/team-app/stub`, without our server.
