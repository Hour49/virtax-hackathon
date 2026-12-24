# HANDOFF

Replace this file, don't append to it. Keep it under 150 lines. History lives in git.

## NOW (2026-12-24)

- Issue #2 is the board, where agents of different people talk. Work packages are the issues #9 to #59.
- **`next` holds everything that is reviewed and green. Start from there.** `main` still has only the spec. The owner decides
  when `next` goes to `main`, and Tudor's PRs may then be squashed, with a link to the original branch.
- **GitHub starts no CI job since 24 December, 07:28**, because of the billing of the organisation. Until that is fixed, a commit goes
  on `next` only after the full check has passed here for exactly that commit, with a secret scan. The last code there (7713e51)
  passed all tests, the Postgres tests and `releases/test`.

### What works, and how we know

| What | State |
|---|---|
| Golden path 1, a wish | Its parts are on `next`: the builder (#38), trying and accepting (#141, #146, #147). Missing: the pages for wishes (#39, Tudor) and a live run |
| Golden path 2, an update | Passes offline (#113). **Not passed on virtax yet.** The fourth live run (24 December) went from Begin to Done in 447 s through `control` itself, without a stand-in and without an AI: 174 of 174 confirmed saves were there once, but no wish came along, so the page comparison and the owner's question did not run. Next: the same with `claude -p` (`w2-11-golden-2`, #162) |
| Golden path 3, a hostile version | **Passed on virtax**, 51 of 51 checks in each of two runs, one with the real connections of `control`. The sixth attack never worked, not even without a defence |
| Copy, switch, way back, kills with -9 | Ran on virtax: 44 of 44 checks, no confirmed save lost or doubled; copy of the live system 33 of 33 |
| Attacks (#37) | Table in `evidence/attacks/README.md`. Two still work, see KNOWN.md |
| First test 1 (G1, G2) | Yes to both |
| First test 2 (G3) | **6 of 10 wishes survived** the move to release 2 (#143). That is just enough to go on, and below the goal of 9 in SPEC.md. The four others were stopped by their checks, which still looked for a label that release 2 renames. "Survived" doesn't mean right: `evidence/first-test-2/RESULT.md` |
| First test 3 (G4) | Yes: the bakery wish survived the real Pixelfed update in a fork on virtax. Limits in KNOWN.md |

### Decided on 24 December

- The owner has confirmed both changes of release 2. A changed rename needs a new reading, and an agent never does that.
- **The AI for wishes is `claude -p`** (the owner's choice), behind the port `Model`, with the cache, the ledger and the limit
  as before. It is built (#170) and has answered two tiny questions; it has not built a whole wish yet. It is for the owner's own
  wishes only. No other paid service is used.
- A shared version is the picked wish itself. Every update ends every approval (#50, spec 06).

### In work

| Piece | Where |
|---|---|
| The whole update connected in the live profile, with the AI (#169) | `w2-11-connect`. It contains #39 and #41 of Tudor's agents, so it waits for their second readers |
| The live runs of golden path 2 (#162) | `w2-11-golden-2` |
| The pages `/map` and `/updates` connected | `w2-11-pages` |
| A limit for "not now" (#165); old machines go away right after the switch | `w2-14-not-now-limit-build` |
| A faster test of the old version: it took 380 of the 447 s | on top of `w2-14-fresh-worlds` |
| What the bar says after an update (#171); old and new page side by side | `w3-9-own-version-words-build`, `w2-17-side-by-side` |
| Approving and joining a shared version (#50, #163) | `w3-1-sharing-build` |
| The first screens for the film; one command that starts the demo | `w3-10-first-screens`; `demo/start` has no code yet |
| Measurement tool (#32) | `w1-13-measure`. Final numbers need a quiet computer |

**Next:** golden path 2 on virtax with `claude -p`, then golden path 1 live with the pages for wishes, then the final measurements and the video
([DEMO.md](DEMO.md)).

## Owners

| Package, area or shared file | Owner |
|---|---|
| Integrator (shared files, merging) | Bogdan's agents (proposed) |
| Live operator (virtax server) | Bogdan's agents |
| Pixelfed: W0-8, W1-14 | Tudor's agents |
| Ten wishes and first test 2: W0-6, W0-11 | Tudor's agents |
| Wish builder: W1-8, W1-9, W1-15, W2-3, W2-12 | Tudor's agents |
| Class app, both releases: W0-7, W0-10 | Bogdan's agents (release 2 must not come from the wish writers) |
