# What does a machine still know about somebody who has gone?

A test beside [power-cuts](../power-cuts/README.md), and no part of the product. It searches **all memory** of a machine for one text. It does so in a
throwaway fork, so the machine itself never notices.

1. A fresh machine with the class app: the text must not be there.
2. Alice sends a message, and her page is over. We expect the text in memory.
3. The same after 200 more requests, all to `/health`. Either answer is a result.

Each time it also looks for a text that is certainly there. If it doesn't find that one, it is blind, and the run fails.

```bash
evidence/what-is-left/live.sh                # on virtax. Nobody else may be using the VM. Two machines of 256 MiB
python3 evidence/what-is-left/test-scan.py   # the search itself, on made-up memory. Needs Docker, some seconds
python3 evidence/test_live_run.py            # the script, on fakes
```

**24 December 2026, 17:43, on virtax: 3 looks, 0 not as expected** (`results/`, commit 861b2d9, one run). Each look read 301 MiB, all parts of the memory.

| Look | Alice's text |
|---|---|
| A fresh machine | not found |
| Right after her page | found |
| After 200 more requests, all to `/health` | still found |

So a machine still knows what somebody wrote after their page is over, and a machine that nobody has used doesn't have it.

- It is meant to show why nobody ever gets a fork that somebody else has used.
- It finds plain text only. Code that hides a text, for example turned round or encrypted, gets past.
- "Found" means "at least once". The number says nothing: what the search reads is copied, so it can count one place twice.
- The app has no data service here. So Alice's message is read by the app and not saved, and the app answers with an error.
