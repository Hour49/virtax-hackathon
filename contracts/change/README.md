# Search-and-replace change v1

The AI reply is this text alone: no prose, Markdown fence, diff header or JSON
wrapper. This is an independently written format. It takes the search/replace
idea from the project research, not code from another tool.

## Grammar

UTF-8, no BOM, NUL or CR. Every line ends in LF (`U+000A`). Only the one after
`DONE` may be missing, because models usually stop after the last word.
Only LF separates lines; other Unicode line separators are ordinary text.
Keywords and paths are case-sensitive. There are no blank separator lines.

```ebnf
change       = "CHANGE 1", LF, block, { block }, "DONE", [ LF ] ;
block        = edit | create ;
edit         = "FILE ", path, LF,
               "SEARCH", LF, search,
               "REPLACE", LF, replacement,
               "END", LF ;
create       = "NEW ", path, LF,
               "CONTENT", LF, replacement,
               "END", LF ;
search       = payload-line, { payload-line } ;
replacement  = { payload-line } ;
payload-line = ordinary-line, LF | "\\", escaped-line, LF ;
path         = root, "/", { directory, "/" }, stem, extension ;
root         = "pages" | "lib" | "public" ;
directory    = safe-character, { safe-character } ;
stem         = safe-character, { safe-character } ;
safe-character = ASCII-letter | ASCII-digit | "_" | "-" ;
extension    = ".php" | ".css" | ".html" ;
```

An ordinary line is any possibly empty sequence of Unicode characters except LF, CR
and NUL, unless it is a reserved line or an escaped one. Reserved lines are exactly
`CHANGE 1`, `SEARCH`, `REPLACE`, `CONTENT`, `END`, `DONE`, or any line starting with
`FILE ` or `NEW `. An escaped line is either a reserved line or a line starting with
backslash. Prefix it with one backslash on the wire; the parser removes that one
backslash. Thus `\END` in a payload means the literal line `END`, and `\\END` means
the literal line `\END`. Before anything else a backslash is an ordinary character,
so the PHP line `\App\run();` means itself. A bare `END` closes the block.
Delimiters with spaces added are ordinary content, not delimiters. SEARCH must
contain something other than whitespace.

Limits: 256 KiB for the whole UTF-8 reply, 1–32 blocks, at most 16 distinct files,
at most 2,000 payload lines in total (search plus replacement/content), and at most
240 characters per path. A replacement can be empty, to remove the matched text.
`NEW` with empty content creates an empty file. V1 cannot delete, rename, chmod,
or create symlinks, directories outside the allowed paths, or binary files.

## Applying a change

1. Parse and validate the whole reply before touching files. Resolve each path
   relative to the selected guest app root, not the repository root. Reject
   symlinks in any path component, non-regular existing files, and any resolved
   path outside that root. The host must enforce this while opening files, not
   just with a string-prefix check. Do not follow a link created during a race.
2. Read the affected files into a private workspace. Files must be UTF-8 LF text
   with a final LF, or empty. Refuse an incompatible file; never silently convert
   its line endings. `NEW` requires the destination not to exist.
3. Apply blocks in their listed order against this in-memory result. Later blocks
   for the same file see earlier changes. A `FILE` block matches complete,
   contiguous lines, including blank lines; it cannot match half a line.
4. Find matches at the first successful level in this ladder:
   - Exact text, including indentation and line ends.
   - Remove ASCII spaces and tabs from the end of each line in both texts.
   - Also remove ASCII spaces and tabs from the start of each line.
   At each level zero matches means try the next level. One match means replace
   it. Two or more means refuse immediately; do not try a looser level. Count
   overlapping matches too. Never search another file, reorder lines, fold case,
   remove blank lines or use a similarity score.
5. Insert replacement text exactly as supplied after unescaping it. Do not infer
   indentation. If any block, limit or file check fails, discard the whole result.
6. Publish the entire result from the isolated workspace only after all blocks
   succeed. A sequence of direct overwrites is not an all-or-nothing transaction.
   Nothing running may observe part of a failed change. Each changed file gets an
   mtime different from the old value at PHP's timestamp precision. If the clock
   cannot supply that yet, use an explicit later mtime or wait in the adapter;
   never preserve it. Warm and check the new build before its clean point.

The reference `apply_change(text, files)` in [rules.py](../rules.py) returns a new
in-memory file map and leaves the input untouched. It checks matching and atomic
failure, but does not implement filesystem race protection or publishing. The
Rust workspace adapter must enforce those runtime rules.

Outside the guest, store the base release, the parsed change, and SHA-256 hashes of
every final changed file. The AI supplies no hash. Our own diff is not stored: it is
made again from the base release and the change, so nothing can disagree with the
change. Make the base and the result for an update's three-way merge the same way. Never run
`git apply` on AI text. An update that rebuilds code keeps the same frozen check.
