# yours-pages

Reads a page that nobody trusts, and stops as soon as a page costs too much. It knows nothing about checks or updates and
uses none of our crates, so that both can use it.

- `read` is for whoever looks for something on a page: its elements in the order of the page, and the text that a person
  sees.
- `tree` is for whoever compares two pages: all that the parser made of it, also comments, the doctype and what stands in
  templates.

## What whoever uses it has to know

- **Keep `html5ever` out of the log, warnings too.** It writes a warning for each tag and text that has no place in a table:
  one page made it write 209,302. At debug level it also logs the words of the page. `control` drops all of it.
- Reading is plain computing and blocks its thread. The slowest page of 3,490 KiB that we tried took about 0.3 s of a processor
  in a release build and 2.3 s in a debug build (25 December 2026, five pages at once on a busy desktop, one run).
- It knows no styles and no scripts. A page can hide a text with a style, and we still see it.

- `tree` gives out types of `scraper`. Take the same version of it, without its default features.
- The parser leaves out what has no place, such as the second attribute of one name or a cell without a table. In a tree that
  shows only in `errors`, which says how often and not what. It leaves out text in two places, in or after a `frameset` and
  behind a `<col>` in a `template`, and that isn't in the number.

## What counts as visible

Asked of Chromium 147. A person doesn't see, with everything inside:

- what has `hidden`, a `dialog` that isn't `open`, anything else with `popover`, and `<input type="hidden">`
- `audio`, `canvas`, `datalist`, `head`, `iframe`, `meter`, `noembed`, `noframes`, `noscript`, `progress`, `rp`, `script`,
  `style`, `template`, `title` and `video`, and in an SVG also `desc` and `metadata`
- anything in a `select` that is no `option` or `optgroup`.

What stands in a `textarea` or a `select` is the value of that field and no text of the page. `Page::text` leaves it out, and
`Page::text_of` that field has it.

**An element of an SVG has no name,** except for a link. So an `<input>` inside an `<svg>` is no field, as in a browser, and
the same holds for forms, labels and headings there.

## The limits

A page over one of them is `TooMuch`. We don't know then what stands on it, so it must never count as an empty page.

| Limit | Why |
|---|---|
| 3,500 KiB of source | The largest page. The longest list of messages has to fit (spec 02, "Long lists"): 400 KiB of text, in which each `"` needs six bytes, are 2,400 KiB. 1 KiB of markup for each of the 1,000 messages, and 100 KiB for the rest of the page |
| 100,000 parts: elements, attributes and comments | A few bytes can become many elements, because the parser opens each `<b>` that was never closed again in every paragraph. 27 KB can become 4 million elements |
| 256 elements inside each other | We go through the page by calling ourselves. Without an end, that would crash the whole program |
| 64 KiB of source that adds nothing to the page | One huge tag, or end tags of nothing. The parser works, and nothing else counts it |
| 500 different names of over 7 bytes | The parser keeps them in a table with short lists, and a page can choose names that all end up in one list |

Some things cost the parser more than their size, so they count as more parts:

| What | Counts as | Why |
|---|---|---|
| A new `<b>`, `<i>`, `<a>` or one of 11 others | 1 more for each 16 open ones of its name, counted with their attributes | The parser compares it with all of them |
| Each 64 bytes of an attribute | 1 more | The parser copies some elements with all they have |
| A tag with 1,000 attributes or more | its attributes, once for each full 1,000 | The parser compares each one with all others |
| An attribute of a second `<html>` or `<body>` | 100 | Each one moves all others of the element |

Every tag is counted before the parser uses it, also end tags and tags that it leaves out, such as a cell without a table. The
parser gets 256 bytes at once, and then we look. Each limit has a page under it and one over it, in
[hostile_pages.rs](tests/pages/hostile_pages.rs) or in the tests of [lib.rs](src/lib.rs).
