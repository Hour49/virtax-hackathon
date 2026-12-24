# Golden path 1: from a sentence to an app of one's own

"A user makes a wish, tries it on a fork, accepts it, and is routed to their version. Others stay on the main app."

| Where | What is real | How it was run |
|---|---|---|
| `apps/control/tests/golden_1` | All of `control`, through its front door. virtax, the databases, the clock and the AI are fakes | In every `cargo test` |
| `evidence/golden-1/rehearse.sh` | The same, and Chromium and Firefox. The people are also stopped in the middle, and no browser may be left | By hand, one to two minutes |
| `evidence/golden-1/live.sh` | Everything: `control`'s own wiring, virtax, Postgres, the class app, `claude -p` and Chromium | **Not yet** |

## The live run

This plan was written before the first run.

```bash
KEEP=<folder> BESIDE="<what else runs on this computer>" evidence/golden-1/live.sh
```

A test program starts `control`'s own wiring (`golden-1-live serve`), and nothing stands in for a part of it. It isn't the program `control`
itself, because the script has to read the ledger, and whoever opens the file a second time holds up its commits. So the script asks for it,
and the answer comes through the connection that is already there.

**Which kind of build it is.** The live profile uses no fake: virtax, the databases, the ledger, the clock and the AI are the real ones.
But the program contains the test kit with its fakes, because its offline profile and the rehearsal need them. The live profile takes
two things from there, both of the invented school: the people whom one can choose at the sign-in, and the fixed time of the test worlds.

It needs the VM of [infra](../../infra/README.md), and nobody else may use it. It also needs `npm ci --ignore-scripts` in
[evidence/browser](../browser/README.md), and a `claude` that is signed in. That sign-in is for the owner's own wishes only (spec 04).

**Who is in it.** Each has a browser of their own.

| Person | What they do |
|---|---|
| `parent-1` | Makes the wish, tries it, says yes, and uses their version until the end |
| `parent-2` | Makes the same wish afterwards, tries it, and says no |
| `pupil-3` | Never makes one. Has the app open from the beginning to the end |

**The wish** is "Show me one page with everything for this week.", wish 3 of the [ten wishes](../ten-wishes/README.md). Our builder has made it
once before, without virtax, with a new link "This week" in the menu. `WORDS` changes it. It has to put something on the first page or behind
a new link there, because that is where the people look.

**What is checked, and what it would show:**

| Check | How it is seen | If it were broken |
|---|---|---|
| Others stay on the main app | `pupil-3` opens it in a new tab and reloads the one that was always open: while the wish is built (the open one every few seconds, a new one at growing intervals, because the router keeps 32 views for each person), when it is ready, during the trial, after the yes and in the end. All other rows of the live database are compared | A word of the wish on their page, another label in our bar, a page of ours in place of the app, or a row that changed |
| Nothing goes live without a yes | During the trial, `parent-1` opens their own app too, and their row still says `main` | Their app has the wish already |
| They try what passed the test | The hash of each changed file in the machine of the trial, against the ledger's hashes of the tested build | Another file |
| They get exactly what they tried | The hashes of **all** files of the app in both machines, and the build and the clean point in the ledger | A file or a build that differs |
| The page of the wish shows rows, not only headings | A moment before each look, `teacher-1` sets a task for class 7a with a deadline of today, 23:59 UTC. The page of the wish has to show it, and not "Observe the winter sky", which was handed in long ago. If a message that she sends is on it too is only written down | A page without rows, or with those of another week |
| The wish's own test ran, and passed | The builder writes one line into the log for each run with the whole change. The last try needs exactly two, and both passed | No line, or a run that did not pass |
| They are routed to their version | Our bar has the words of the wish, and the app shows what the trial showed | "The normal app", or a page without it |
| It is theirs alone | `pupil-3` and somebody who is not signed in open the address of the trial, `manage` and `try` | The words of the wish or something from its pages |
| A no changes nothing | The rows are as before the wish. The ledger has no build and no machine of it, and `try` says that there is no trial | Something is left |

The people find out what to look for from the names of the wish's own test (new links and headings), because nobody knows beforehand
what the AI will call them. They look for these exact words and don't judge if the wish is well done.

If a machine needs longer than a page waits (10 seconds), "The app is starting" stands in the frame. The people load exactly this page again, for
2 minutes at most, and the output says each time and how often in all. Any other page of ours in the place of the app is written
down with its time, its address and a picture. The people go on, so that we learn the rest too, but the run has failed then. A wish that "has
to wait" for the fifth time, or for 3 minutes, ends the run.

**The AI** is `claude-opus-5-6` through `claude -p`. Its ledger stops at 5 dollars at list prices. Two wishes with up to three tries for
each answer are 2 to 12 questions. On a subscription nobody pays these dollars.

**What is kept,** in `results/`: everything the script says, also when it fails, and the wishes from the ledger with their tests and their
code. The people and the school are invented. `KEEP` gets the pictures, the logs (also the whole one of the doorman, and
what happened in the cluster), the last look into the ledger with its open operations, the ledger itself (once `control` has ended), and the answers of the AI with their costs. If a wait runs out, there is also the address, the beginning of the text and a picture of each open tab. The folder stays out of the repo. A run that fails keeps them without `KEEP` too, in a new folder that it names. No file may have the name of the account that
`claude` is signed in with, the part before the @, in it or in its own name (the path of the home folder doesn't count). The script looks for it at the end, and a search that fails counts
as a failure.

**When it is cut off** with ctrl+c, or somebody in it dies, it stops the people and `control`, and then removes everything from the VM. A second
ctrl+c doesn't end that.

**What it can't show:** what happens at the same moment as an update (golden path 2), or with a hostile version (golden path 3). The times
are of a nested VM and not for publishing.
