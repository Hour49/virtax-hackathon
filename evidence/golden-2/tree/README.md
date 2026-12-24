# The tree of run 8

`tree.svg` is the owner's page `/map/tree` after the first live update that passed: run 8, 24 December 2026, `../results/golden-2-2026-12-24-150835*`.

| File | What it is |
|---|---|
| `live.ledger` | The ledger of `control`, copied after the run had ended and `control` had stopped. Unchanged |
| `people` | How many people used each version then, from the live database. No other stored file has these numbers |
| `tree.svg` | The page's own drawing, cut out of the page. Nobody edits it. Only its timing is another one: release 1 stands there from the beginning, and the update grows in 2 seconds |

```bash
evidence/golden-2/tree/draw      # draws tree.svg again
```

The test `the_picture_in_the_readme_is_what_the_page_draws_from_the_ledger` in `apps/control/tests/manage_tree/kept.rs` draws it too and compares. If you change
how the page looks, it turns red: run the command, and look at the new picture before you commit it.

**A changed ledger has to be searched for private data by hand again,** in its rows, in the files that it holds as lists of bytes, and in its free pages. gitleaks
doesn't look into it, because it is a binary file. This one (sha256 `fe293668...`) was searched by three agents on 24 December 2026: no key, no
path of a computer and no name of a real person. The only address in it is `10.0.2.15:5000`, the registry inside our VM.

**What it doesn't show:** machines are drawn as the ledger had them at the end. The release that was live isn't in the ledger, so the command names it. The run's
own file says that release 2 was live. The people are the invented ones of our test school.
