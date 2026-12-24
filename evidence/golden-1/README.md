# Golden path 1: from a sentence to an app of one's own

"A user makes a wish, tries it on a fork, accepts it, and is routed to their version. Others stay on the main app."

| Where | What is real | How it was run |
|---|---|---|
| `apps/control/tests/golden_1` | All of `control`, through its front door. virtax, the databases, the clock and the AI are fakes | In every `cargo test` |
| `evidence/golden-1/rehearse.sh` | The same, and Chromium and Firefox | By hand, about a minute |
| `evidence/golden-1/live.sh` | Everything: virtax, Postgres, the class app, `claude -p` and Chromium | **Not yet** |

## The live run

This plan was written before the first run.

```bash
evidence/golden-1/live.sh
```

It needs the VM of [infra](../../infra/README.md), and nobody else may use it. It also needs `npm ci --ignore-scripts` in
[evidence/browser](../browser/README.md), and a `claude` that is signed in. That sign-in is for the owner's own wishes only (spec 04).

**Who is in it.** Each has a browser of their own.

| Person | What they do |
|---|---|
| `pupil-2` | Makes the wish, tries it, says yes, and uses their version until the end |
| `pupil-4` | Makes the same wish afterwards, tries it, and says no |
| `pupil-3` | Never makes one. Has the app open from the beginning to the end |

**The wish** is ours: "I want a page with everything that I still have to hand in, the next deadline first." `WORDS` changes it. It has
to put something on the first page or behind a new link there, because that is where the people look.

**What is checked, and what it would show:**

| Check | How it is seen | If it were broken |
|---|---|---|
| Others stay on the main app | `pupil-3` opens it in a new tab and reloads the one that was always open: while the wish is built, when it is ready, during the trial, after the yes and in the end. All other rows of the live database are compared | A word of the wish on their page, another label in our bar, or a row that changed |
| Nothing goes live without a yes | During the trial, `pupil-2` opens their own app too, and their row still says `main` | Their app has the wish already |
| They try what passed the test | The hash of each changed file in the machine of the trial, against the ledger's hashes of the tested build | Another file |
| They get exactly what they tried | The hashes of **all** files of the app in both machines, and the build and the clean point in the ledger | A file or a build that differs |
| They are routed to their version | Our bar has the words of the wish, and the app shows what the trial showed | "The normal app", or a page without it |
| It is theirs alone | `pupil-3` and somebody who is not signed in open the address of the trial, `manage` and `try` | The words of the wish or something from its pages |
| A no changes nothing | The rows are as before the wish. The ledger has no build and no machine of it, and `try` says that there is no trial | Something is left |

The people find out what to look for from the names of the wish's own test (new links and headings), because nobody knows beforehand
what the AI will call them. They look for these exact words and don't judge if the wish is well done.

**The AI** is `claude-opus-5-6` through `claude -p`. Its ledger stops at 5 dollars at list prices. Two wishes with up to three tries for
each answer are 2 to 12 questions. On a subscription nobody pays these dollars.

**What is kept,** in `results/`: everything the script says, also when it fails, and the wishes from the ledger with their tests and their
code. The people and the school are invented. No file may have the address of the account that `claude` is signed in with. The script
looks for it in the answers and logs, and at the very end in the kept files. `KEEP=<folder>` keeps the pictures too.

**What it can't show:** what happens at the same moment as an update (golden path 2), or with a hostile version (golden path 3). The times
are of a nested VM and not for publishing.
