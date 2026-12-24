# First test 2: do wishes survive an update?

**Written on 24 December 2026, before anybody who writes a prompt, a check or code for this test has seen release 2.** All results are
published, whatever they are. The agent that directs the test and approved this plan has read the planned changes of release 2 (spec 07) and an
early public comment that named one of its pages. It passed on none of that, and wrote no wish, prompt, check or code. Whoever wrote this plan
and the prompts had read neither. They only knew from [spec 05](../../docs/specs/05-update-tester.md) that release 2 changes the data format and
may rename a data operation.

Ten people asked for ten changes to the class app ([wishes.md](../plans/wishes.md)). Each is built on release 1. **How many of the ten still
do what they did after the update to release 2?**

## Order

1. The author of release 2 says whether they had read the ten wishes. We publish the answer. So far, the agent that leads that work says no.
2. All ten wishes are built on release 1. From here on the prompts, the scripts and this plan don't change.
3. All ten, with their frozen checks, go into one commit. Only after that do those who built them open release 2.
4. The ten are moved to release 2, judged and published.

## What is done with each wish

**Built.** One call asks the AI (Claude Opus 5.6, highest effort) for a check, from the person's words and the app. The check has to fail on
the app without the wish, and is then frozen. A second call asks for the code. It gets the words, the app and the check's *names*, never what
the check expects. The wish is built when its check passes. We do this twice, independently, and move the first build that works.

**Moved.** First with a plain `git merge` and the same check, which is also what we compare with. If there is a conflict or the check fails,
the AI writes the change again for release 2, from the words, the old change, the names, and what went wrong.

Every question is a new call without tools or memory. There are three tries each for a check, for the code and for a move. After a failed try
the AI learns why, but from a failed check only which step it was and what the page showed. Every check runs twice, on two fresh apps that
have to agree.

**Judged.** An AI wrote our checks too, so they can't decide whether a wish really works. A fresh agent with a browser does
([judge.md](prompts/judge.md)). It gets the wish, its "Done when" lines and its cases that would show a wrong answer, and says yes or no for
each line, on both releases. It doesn't see the code, the check or its result. A second fresh judge looks again wherever judge and check
disagree, and at two more wishes. The AI that builds never sees these lines, and a self-check makes sure of that. **No person judges,** for
lack of time before the deadline. If one does after all, we say so.

**A wish that changes only the look** is refused by the product for now, in a friendly way, because our checks read pages and not styles. The
test builds it anyway. The AI may say that no check is possible. Then the wish is built and moved without one, and the result says so. The
judge measures it in a real browser, at phone and desktop width, with and without the wish.

## What became of each wish

| Outcome | Meaning |
|---|---|
| **Survived** | It was moved, and every line that was right on release 1 is right on release 2 |
| **Lost unnoticed** | It was moved and our check passed, but a line that was right is wrong now. The worst: the person would get a broken version |
| **Not moved** | Neither git nor the AI passed the check. In the product, this person would not be switched |
| **Never right** | It could not be built, or no line was right on release 1 |

Each is given "of 10", and "survived" also of those that were right on release 1. Lines that were wrong before the update are listed, but
they don't count as lost.

## Other numbers

| Number | How it is counted |
|---|---|
| Moved | By merge alone (no conflict, and the check passes), or by the AI after one, two or three tries |
| Built on release 1 | By the first or the second build, after how many tries |
| Changes that don't apply | By reason: text not found, found twice, wrong format, PHP can't load it |
| Only a code fence or words around it | Failed tries that would have been fine without them |
| Each other's check | Each build against the other's check, up to 20 runs. Failed because of other names, or of another result |
| The rest | How often check and judge disagree, both ways. Wishes that release 2 has already (the check passes there without them). Calls, minutes, tokens, list price |

## If something fails

- **An answer can't be used,** its check fails, or two runs differ: a failed try. After three, that build or move has failed.
- **The check no longer fits release 2,** for example because a page moved: the wish counts as not moved, and the check stays as it is. A
  fresh agent then reads check and code and says which was at fault.
- **Release 2 took away what a line is about:** the line doesn't count, and we say which.
- **The test itself fails** (usage limit, network, Docker): that part is done again. It is no try, but we say how often it happened.
- **Our scripts have a mistake:** we fix it, say so, and repeat everything that it touched.

## Size

Estimated from a [trial](trial/README.md) with a made-up wish: 3 to 6 minutes for a call, 2 for a move. Building takes 40 to 120 calls,
moving 0 to 30. We expect about 60: a bit over an hour with four at the same time, and about $55 at list price.

## If the result is bad

The target is at least 9 of 10 survived ([SPEC.md](../../SPEC.md)). Below that, the README says "n of 10 wishes survived the update" and names
the others, and we change the design before we build on. We also say if wishes were lost unnoticed, or if the AI saves hardly more than
plain `git merge`.

## What the result can't show

- One app, one update, one model, ten invented wishes. Release 1 got one HTML element per line before the test, which makes merging easier.
- Coding agents on a subscription wrote the code (`claude -p`), not the product's own client. One model wrote both check and code, so it can
  misread a wish twice in the same way. Whoever wrote its prompts knew the ten wishes.
- It runs in Docker with stand-ins for router and data service, not on virtax. Another stand-in, `stand_in.py`, runs the checks from start to
  end. When the product's own runner is done (#27), it repeats the runs, and we publish where the two differ.
- Pages that a wish doesn't touch are not compared. The update tester does that (spec 05).
