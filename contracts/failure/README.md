# Check failure v1

[schema.json](schema.json) is the only check-failure document sent to the code
writer. Construct it from trusted step positions and observed page data using
an allow-list; never serialize an assertion object, an exception or a whole
check and then try to redact it.

| Field | Type and limit |
|---|---|
| `version` | Exactly 1 |
| `scene` | One-based scene number, 1–10 |
| `step` | One-based step number in that scene, 1–50 |
| `operation` | One of the ten check step names, without its arguments |
| `reason` | `expectation_failed`, `not_found`, `ambiguous_target`, `request_failed`, `page_too_large`, `record_not_found` or `invalid_field_value` |
| `observed.path` | Last same-origin page path, at most 512 characters |
| `observed.status` | Last HTTP status, 100–599; `null` if no response arrived |
| `observed.text` | At most 4,096 Unicode characters of normalized visible page text |
| `observed.truncated` | Whether the page text exceeded that limit |

`ambiguous_target` means that two or more forms, links, headings, fields, options
or items fit, or that two labels of one `submit` mean the same control. Whether the
check or the code is at fault is decided by the
[acceptance rules](../check/README.md#acceptance-is-a-runtime-decision). `not_found` means zero matching page targets. Do not combine them or
pick the first target. `record_not_found` means the trusted extra does not exist.
`expectation_failed` reports a comparison failure without the expected value;
`request_failed` reports a transport failure, `page_too_large` an answer that is
over a limit of our page reader, so nobody knows what stands on it, and `invalid_field_value` reports an
unsupported field state or submit value. These fixed words contain no assertion
arguments. A bad check needs review; retrying code may not silently change its
target or expected answer.

Use the first 4,096 characters, with no added comparison commentary. After an
action fails, report the last page actually seen; before any response use the
attempted path, `status: null`, `text: ""`. A record mismatch reports the page
observation too, not the expected or actual database record. No selector,
expected text, expected count/order/status/record, pass, header, form field value,
HTML source or assertion error message is allowed. Unknown fields fail validation.

The actual page may happen to contain a value that was expected. That is an
observation, not a reason to copy expectations into the failure document. Only
invented test worlds may produce AI repair feedback **with page text**. The tests of
an update run in a copy of the live database, so there `observed.text` is empty and
`observed.path` ends before its `?`. A path that is not on the owner's list of pages
becomes `/a-page-that-is-not-in-the-owners-list`, because a version chooses its own
addresses. All this happens before the failure is stored and before the next try gets
it. Real-user replay observations stay with the trusted owner; they never become
prompts. Treat page text as quoted untrusted data, including anything that looks like
instructions.
