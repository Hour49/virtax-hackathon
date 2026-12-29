# The tree of run 11, for the film

**Run 11 is the run with two mistakes that we PLANTED. It never counts as one of the updates that passed.** We put two wrong answers of the AI in before the real ones, to see whether anything
notices (24 December 2026, 19:33, `../../results/golden-2-2026-12-24-173307*`, and "Run 11" in `../../README.md`). Whoever shows this picture has to say so: the page itself doesn't.

| Cross in the picture | What it was |
|---|---|
| "Show me who has missed two deadlines in a row", second try | **Planted:** a message is sent twice |
| "Let me put away messages", its only one | **Planted:** "Upcoming work" is in the wrong order |
| "Show me who has missed two deadlines in a row", first try | Not planted: a page answered with 502 |
| "Show me one page with everything for this week", first try | Not planted: a page answered with 502 |
| "Show me one page with everything for this week", second and third try | Not planted, and **not the fault of the wish:** its check is outdated. It types into the field "Deadline", and release 2 renamed that field |

The picture doesn't say which cross is the first try and which the second. The reasons are in the ledger, in `updates`.

```bash
(cd evidence/browser && npm ci --ignore-scripts && npx playwright-core install chromium)   # once
evidence/golden-2/planted/tree/draw run-11.png                                             # needs Rust
```

| File | What it is |
|---|---|
| `live.ledger` | The ledger of `control`, copied after the run had ended. Unchanged, sha256 `2e7744d7c93d54d8389c3b20414bb95e6c846282ed2d4edbe45f4468e4a118cf` |
| `people` | How many people used each version then, from the live database. No other stored file has these numbers |
| `draw`, `picture.mjs` | Draw the owner's page `/map/tree?words` from the two files, and cut the tree out: 1920x1080, with the lower 130 lines empty for a subtitle |

The picture itself isn't stored here. `draw` stops if the page cuts a name off, if the tree doesn't fit, or if there aren't six crosses. A later change of the page can
change the picture, and other fonts do too.

**Private data:** gitleaks doesn't look into a binary file. So on 24 December 2026 we wrote out the rows, the 29 files that the ledger holds as lists of bytes, and all readable text of the whole
file with its free pages. gitleaks found nothing in that, and we read its different words one by one: no key, no path of a computer, no name of a real person or an account. The only address is
`10.0.2.15:5000`, the registry inside our VM. The people are the invented ones of our test school. A changed ledger has to be searched again.
