# yours-checks

Runs a check document against a version, from outside its VM. `run::Runner` is the only door in. The rules are in
[contracts/check](../../contracts/check/README.md) and [contracts/failure](../../contracts/failure/README.md).

## What whoever uses it has to know

- It reads pages with [yours-pages](../pages/README.md): what a person sees, the limits of a page, how long reading can
  block a thread, and why its parser stays out of the log.
- The runner itself logs nothing.
- Some bad checks show only on a page, so `BadCheck` can also come after requests were sent: one label twice at one control,
  and a link by a text that was chosen from a list and not typed.
- What a step means on a page, and where that differs from a browser, is in [yours-steps](../steps/README.md).
