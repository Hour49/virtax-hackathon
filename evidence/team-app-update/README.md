# The second app gets an update

The app is [Tidewater](../../guests/team-app/README.md), and its [release 2](../../guests/team-app-v2/README.md) calls the `assignee` of a task `owner`. People with a wish of their own are on release 1 when its owner begins the update.

**In containers, and not on virtax.** `control`, the router, Postgres 17 and the PHP of the app are real. The machines, forks and points of virtax are a fake that starts containers. The answers of the AI are the stored ones of [team-app-wishes](../team-app-wishes/README.md): nothing was asked of an AI in these runs. The people are test programs.

    apps/control/tests/whole-wish.sh package-update

| Run | Code | How it ended | Why |
|---|---|---|---|
| [1](run-1.txt), 28 December 2026 | `2373ef31` | **Red.** The update tried again and again, without an end | The new app is compared with itself first, and 400 steps were allowed. The days of this app's 60 people have 1,066. We ended the run by hand after 326 s |
| [2](run-2.txt), 28 December 2026 | `c792c840` | **Red.** The update came to its end, and one person lost their version | `busy-people` was built again and passed. 40 tasks were saved meanwhile, and each was there once. `waiting-for` works on release 2, but to find what Ravi had saved, we wanted to have seen every page. A calendar has no last month, so the answer was "we don't know" three times, and Ravi got the main app |

Both were faults of ours, and not of the app or of the AI's code. What we changed is in [spec 05](../../docs/specs/05-update-tester.md): the limits of the owner's part, and pages that go on without an end.

In run 2 the comparison of the new app with itself played 1,066 steps in 23 seconds, on a desktop that other programs kept busy, and the pages had 29,208,651 bytes in each of the two worlds.
