# yours-steps

What a step of a check or a journey means on a page that nobody trusts: which link, field or form it names, what a browser
would send, and where an address leads. It sends nothing itself. The rules are in
[contracts/check](../../contracts/check/README.md), and `checks` and `updates` use the same ones.

- `find::address` gives the address of a link as the page writes it, and `address::destination` says where that leads.
- `form::fill` fills in a form. `NotFilled::FieldTwice` is the fault of whoever wrote the step, all else that of the page.
- **One thing has to fit.** With two it is `AmbiguousTarget`, and never the first of them.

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
