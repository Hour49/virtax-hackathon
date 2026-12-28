# The second app gets an update

The app is [Tidewater](../../guests/team-app/README.md), and its [release 2](../../guests/team-app-v2/README.md) calls the `assignee` of a task `owner`. People with a wish of their own are on release 1 when its owner begins the update.

**In containers, and not on virtax.** `control`, the router, Postgres 17 and the PHP of the app are real. The machines, forks and points of virtax are a fake that starts containers. The answers of the AI are the stored ones of [team-app-wishes](../team-app-wishes/README.md): nothing was asked of an AI in these runs. The people are test programs.

    apps/control/tests/whole-wish.sh package-update

| Run | Code | How it ended | Why |
|---|---|---|---|
| [1](run-1.txt), 28 December 2026 | `2373ef31` | **Red.** The update tried again and again, without an end | The new app is compared with itself first, and 400 steps were allowed. The days of this app's 60 people have 1,066. We ended the run by hand after 326 s |
| [2](run-2.txt), 28 December 2026 | `c792c840` | **Red.** The update came to its end, and one person lost their version | `busy-people` was built again and passed. 40 tasks were saved meanwhile, and each was there once. `waiting-for` works on release 2, but to find what Ravi had saved, we wanted to have seen every page. A calendar has no last month, so the answer was "we don't know" three times, and Ravi got the main app |
| [3](run-3.txt), 28 December 2026 | `d188b7fe` | **Red, at the owner's question.** All three wishes were through their tests | `paste-a-list` was new in this run, and it was built again too. The owner was asked about it and about `waiting-for`. This run had no answer written down, so it had to stop there and keep the pages for us. It failed to keep them: our test program copied files, and the pages are in a folder |
| [4](run-4.txt), 28 December 2026 | `31679da5` | **Red, at the owner's question again.** The same as run 3 | No answer was written down yet, on purpose. This time the pages were kept, and we looked at them (below). The log also calls the old versions of Ravi and Joana unsafe, without a reason |
| [5](run-5.txt), 28 December 2026, only the case `kept` | `a715acdd` | **Red.** Gustav got the main app, and the run wanted him on his old version | The program says now why an old version is unsafe, and we changed nothing else, to hear the reason. The reasons are below |
| [6](run-6.txt), 28 December 2026 | `654d3aab` | **Passed,** both cases, 309 s | Release 2 has checks with texts of its own, and the case `kept` has other roles |
| [7](run-7.txt), 28 December 2026 | `85d04043` | **Passed,** both cases, 321 s | Once more after small changes. New: in `kept`, Joana's old version also shows whom a task was given to, and reads that from the field with the new name. Everybody ended as in run 6 |

What stopped the first three was our fault, and not of the app or of the AI's code. What we changed is in [spec 05](../../docs/specs/05-update-tester.md): the limits of the owner's part, and pages that go on without an end.

In run 2 the comparison of the new app with itself played 1,066 steps in 23 seconds, on a desktop that other programs kept busy, and the pages had 29,208,651 bytes in each of the two worlds.

## What happened in the first green run

The sixth run is the first green one. The five before it were red. Run 1 and 2 failed by mistakes of ours. Run 3 and 4 stopped at a question for the owner to which nobody had written down an answer. Run 5 showed why two old versions counted as unsafe, and one of the two reasons was a mistake of ours. In run 6 everybody ended as we had written down before run 6 ([below](#what-we-expect-of-run-6)).

| | Ravi, `waiting-for` | Gustav, `busy-people` | Joana, `paste-a-list` |
|---|---|---|---|
| `next` | Came along, after the owner's yes | Built again, try 2, no question | Built again, try 2, after the owner's yes |
| `kept` | Came along, after the owner's yes | Main app of release 2. The old version counted as unsafe, for the reason of run 5 | Stayed on the old version, which counted as safe |

- **In `kept` nobody built Gustav's and Joana's wishes again because our stand-in for the AI gives no answer there.** We made it so, to see what happens then. The log calls it "the answer got lost". It is no failure of the AI.
- 40 tasks were saved during each of the two updates, and each was there once.
- **Refused requests in the log.** None was from a person, all came from test worlds. `error=Body`, four times: twice from the version of `paste-a-list` with one block of its code taken out, which our program tries for every wish, to see if its check would notice; and twice from its old code on release 2, which still sends `assignee`. That is why it was built again. `StoreUnavailable` and `PageEnded`, two of each, come from test worlds of Gustav's old version. When one world says "unsafe", the others are cut off in the middle of a page. We found this by reading the code and the places in the log. Run 7 has the same kinds of lines, and one more: a machine that was left over could not be removed at once, and the program says that it tries again. When the run was over, no container was left.

## Why the old versions were unsafe

Run 5 says it for two of them:

- **Ravi, `waiting-for`: our mistake.** `the owner's checks in the New app: AmbiguousTarget at check 2, scene 1, step 6`. To see if an old version works beside the new release, the owner's checks of both releases play in the same data, one after the other. In both releases they added a task "Paint the old crane", so the second one found two of them. Now release 2 has texts and tasks of its own there, as the class app has. No check asks for less than before.
- **Gustav, `busy-people`: a limit of ours.** `the wish's checks in the Old app: ExpectationFailed at check 1, scene 1, step 3`. The check of his wish wants exactly "5 open, 1 late" for Emeka. That is right in the invented data, and in the live data Emeka had one more task. **A wish whose check wants exact numbers can count as unsafe although the app works, and then its person gets the main app.** We changed nothing for it.

**After run 5 we gave the case `kept` other roles**, because with Gustav as the one who stays it could never pass. Joana has a wish there too now, and nobody builds hers again. The check of her wish counts tasks as well, but only in projects where nobody adds any while these runs go on. So this case shows that an old version can stay, and not that it usually does. The roles don't change again: if her old version isn't safe in run 6, that is the result.

## What we expect of run 6

Written down before it began:

| | Ravi, `waiting-for` | Gustav, `busy-people` | Joana, `paste-a-list` |
|---|---|---|---|
| `next`: the stored answers of the AI are there | Comes along, after the owner's yes | Built again at the second try, without a question | Built again at the second try, after the owner's yes |
| `kept`: there is no answer | Comes along, after the owner's yes | The main app of release 2 | Stays on her old version, on the new tables |

In both, everybody else has release 2, and every task that was saved during the update is there once.

## The owner's answers

A version whose pages look different goes live only after the app's owner has said yes. In these runs nobody is there to look. An agent looked at the pages that run 4 kept, chose the answers, and wrote them down here before the run that gives them. In the run, a test program gives them. They only count for these pages: it compares the words of each pair with what was seen, and stops if anything else differs.

| Whose version | What differs | Answer | Why |
|---|---|---|---|
| Ravi, `waiting-for` | "This week" is new in the menu | Yes | Everybody gets this entry with release 2. The page "What I wait for" has the same tasks in the same order |
| Joana, `paste-a-list` | The same, and the hint says "Paste a list of at most 20 lines." where it said "Paste a list." | Yes | **This version can do less than before: 20 lines at a time, not 200.** But one person can add only 50 tasks in 24 hours, so a longer list stopped half way. Now the page says its limit before anybody pastes. By its code, it refuses a list that is too long as a whole, says how many lines there are, and keeps the text |

For each of them three places had no room beside the four pairs, and nobody saw them. So the yes is the one that says "also what I did not see". For Ravi they are on the page "This week", which release 1 doesn't have. For Joana they are later steps on the same board.

## Memory

[`memory.sh`](memory.sh) measures what the comparison of the new app with itself takes when the pages come near the limit of 64 MiB in each world: 1,950 steps with 61 MiB. The process took at most 334 MiB, and 655 MiB when one page could be our own silence ([output](memory-2026-12-28.txt)). The pages come from memory and not from an app, and the desktop was busy. There are two runs in the output. We stopped the first one after three of the four cases, because somebody else needed a quiet computer. The second one has all four, and its highest numbers are the same.
