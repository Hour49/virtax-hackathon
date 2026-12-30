# HANDOFF

Replace this file, don't append to it. At most 60 lines. **State: 28 December 2026, night, and the ten wishes on virtax of 30 December.** What happened before is in git, each run is in `evidence/`, each limit in [KNOWN.md](KNOWN.md). If a count here and one in the README differ, the README is right.

## State

- `next` holds what is read and green, and `main` follows it. Start from `next`. GitHub runs no CI job for this repo at the moment, so a commit goes in only after the full check has passed on our computer for exactly that commit.
- [The website](https://wishtree.bogdantruta.com) is built from `site/`. The app has the wish panel, the check of a wish before it is built, and "Show us the place".
- **Only test programs have made wishes or updates on virtax, no person yet.**

| What | Result | Always say with it |
|---|---|---|
| Golden path 1, a wish, school app | virtax, real AI: 5 of 5 runs passed, the last one with 75 of 75 checks | Two sentences, chosen by us. One run also stopped one harmful wish, chosen by us too: that is no rate |
| The film's runs, a wish and then an update | virtax, 28 December: two runs, both passed, with Mira's own sentence from the panel | Counted apart from the 5 and from the 19 below. We knew the update |
| The second app, Tidewater | virtax: 1 of 2 runs passed. Its update passed in containers only, after five runs that didn't | The first run failed by our own mistake. The app is ours too |
| Golden path 2, an update | virtax, real AI: 19 stored runs. 7 did not pass, then 6 passed and 3 failed, and the newest passed (48 of 48 checks, 4 of 4 wishes). 2 more had planted mistakes, and one of those passed (51 of 51) | The six and the newest are never added up, and never without the failed ones. We knew how each of the four wishes would end. They were built before, outside of our server |
| Golden path 3, a hostile version | virtax: 51 of 51 checks in each of three runs, on 24 and 28 December | One of the six attacks never worked, not even without our defences |
| Our own server, killed in its switch | virtax, no AI: three runs passed, with 34, 35 and 48 checks. The newest has today's switch with twelve steps | We chose the moments and helped the kills to hit. The saves were counted after each restart: 93, 132 and 204 in all, never added up. Never "at any moment", never "during the snapshot" |
| 31 attack scenes | 26 stopped, and we show by what. 3 were stopped or not tried, and we can't show by what. 2 still work | 15 ran on virtax, 15 without it, and one was not tried in these runs. It was on virtax, in `evidence/doorman`, and was stopped |
| First update test, ten wishes | Containers: 6 of 10 survived | The target was 9, and "survived" doesn't mean right |
| Ten wishes on virtax | virtax, real AI, 30 December: 9 of 10 built, tried and kept, wish 6 not built. One run each, none repeated | Only 3 or 4 of the ten were right in every line, by two AI judges, in containers on the same files, and each found 31 of 45 lines right. No person judged. Two draws of the same builder: never "better" than the row below. Our own ten sentences, known before. Counted apart from the 5 above |
| The same ten, our own builder, 24 December | Containers: 9 of 10 came out | Only 2 or 3 of the ten were right in every line |
| Planted faults | Containers: 19 of 20 noticed (17 before a rule that we wrote afterwards) | 7 of 20 harmless changes stopped by mistake, a person is asked about 12 more, and only 18 of 20 faulty versions are stopped |
| Four people's machines sleep and wake | virtax, one run: each came back to their wish and the last save | It saved little memory (365 MiB, asleep 322, 402 when all were back) and took storage |
| A shared branch (spec 13), school app | virtax, 28 December: one run, passed, 82 checks (62 of the script, 20 in Chromium). One person joined, in a machine of their own | Once, one wish, one who joined. Test programs, the owner's yes too: nobody judged the code. Two of the AI's answers were kept ones. "At most five" and an update of a shared branch: tested offline only. A harmful change that is shared: not tried at all. Never "shared machine" |

## Rules that still bind

- No times or speeds in public: virtax runs in a VM on a busy desktop PC. No promise about a power cut of the server: a save that we answered can be lost then, and nobody has measured how many.
- A new stored run changes the counts. Change README, KNOWN.md, the website and `evidence/check-readme` in one batch. The README has at most 3,120 words.
- Live runs: one at a time, only when the orchestrator says so. After a red run there is no second try before its cause is known. No live run starts on the ledger of an older program.
- No second Ctrl-C in a live script: not all of them ignore it while they clean up, and then machines stay behind. After an update run, `evidence/history/check.py` looks for saves that somebody saw missing. `golden-2-live.sh` asks it by itself, for any other update run do it by hand.
- Only a person confirms a renamed label in `releases/*/release.json`, never an agent.
- The AI for wishes is `claude -p`, for the owner's own wishes only. All of today's prompts stay as they are until after the event.
- A shared version is the picked wish itself, each person has a machine of their own, and an update ends every approval. Nobody builds on somebody else's wish.
- Our code is under Apache-2.0, all of `experiments/pixelfed` under AGPL-3.0-only.

## Open until 2 January

| When | What |
|---|---|
| 31 December, noon | The final film. It needs the owner's yes. Then the page for it (#505) and the README's still with the link (#503, in place of "Missing: the video") |
| 31 December, 20:00 | Freeze. After it only fixes |
| 2 January, morning | The repository becomes public (#261, which takes this file out and is not merged before that day). "Public on 2 January" leaves the website, GitHub's description changes, and the first hand-in follows at once |
| 2 January, 23:59 CET | The end. The last hand-in counts |

- **Only the owners can do it:** make the repository public, upload the film, fill in the form, and give the registered team name and an email address. They also confirm that AI agents wrote most of the code and that none was copied in.
- **Not measured, and no date:** the final measurements (#159), a power cut of the whole server (#298), what the memory in the database's point buys (#327). #266 and #272 rest until after the event.

## Owners of shared files

- **Orchestrator:** `next` and `main`, the batches, what goes online, CI, `Cargo.toml` and `Cargo.lock`, this file.
- **vx-core:** `evidence/check-readme` and its tests, `evidence/kill-switch`, the second app and its package. **vx-data:** README, KNOWN.md, the data contract, `evidence/shared-branch`. **vx-widget:** sharing a version (spec 13), `then-shared.sh` and `shared.js`. **vx-share:** the panel, specs 11 and 12.
- **vx-look:** `site/`, `evidence/site`, `end-it` and `break-it`. **vx-story:** the film and `docs/pictures`. **vx-read** reads each PR and owns no file.
