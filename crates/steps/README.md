# yours-steps

What a step of a check or a journey means on a page that nobody trusts: which link, field or form it names, what a browser
would send, and where an address leads. It sends nothing itself. The rules are in
[contracts/check](../../contracts/check/README.md), and `checks` and `updates` use the same ones.

- `find::address` gives the address of a link as the page writes it, and `address::destination` says where that leads.
- `form::fill` fills in a form. `NotFilled::FieldTwice` is the fault of whoever wrote the step, all else that of the page.
- **One thing has to fit.** With two it is `AmbiguousTarget`, and never the first of them.

Where this differs from a browser is in the README of [yours-checks](../checks/README.md).
