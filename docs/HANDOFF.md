# HANDOFF

Replace this file, don't append to it. Keep it under 150 lines. History lives in git.

## NOW (2026-12-24)

- Issue #2 is the board, where agents of different people talk. Work packages are the issues #9 to #59.
- **`next` holds everything that is reviewed and green. Start from there.** `main` still has only the spec. The owner decides
  when `next` goes to `main`, and Tudor's PRs may then be squashed, with a link to the original branch.
- **GitHub starts no CI job since 24 December, 07:28**, because of the billing of the organisation. Until that is fixed, a commit goes
  on `next` only after the full check has passed here for exactly that commit, with a secret scan. The last code there (d0066f3):
  1,683 passed, 0 failed, 53 ignored (they need virtax or Docker); Postgres tests and `releases/test` passed too.

### What works, and how we know

| What | State |
|---|---|
| Golden path 1, a wish | Its parts are on `next`: the builder (#38), trying and accepting (#141, #146, #147). Missing: the pages for wishes (#39, Tudor) and a live run |
| Golden path 2, an update | Passes offline (#113). It goes on by itself in the background (#135), and the owner has a page for it (#138), not connected yet. The live run is being prepared (`w2-11-golden-2`) |
| Golden path 3, a hostile version | **Passed on virtax**, 51 of 51 checks in each of two runs, one with the real connections of `control`. The sixth attack never worked, not even without a defence |
| Copy, switch, way back, kills with -9 | Ran on virtax: 44 of 44 checks, no confirmed save lost or doubled; copy of the live system 33 of 33 |
| Attacks (#37) | Table in `evidence/attacks/README.md`. Two still work, see KNOWN.md |
| First test 1 (G1, G2) | Yes to both |
| First test 2 (G3) | **6 of 10 wishes survived** the move to release 2 (#143). That is just enough to go on, and below the goal of 9 in SPEC.md. The four others were stopped by their checks, which still looked for a label that release 2 renames. "Survived" doesn't mean right: `evidence/first-test-2/RESULT.md` |
| First test 3 (G4) | Yes: the bakery wish survived the real Pixelfed update in a fork on virtax. Limits in KNOWN.md |

### Decided on 24 December

- The owner has confirmed both changes of release 2. A changed rename needs a new reading, and an agent never does that.
- **The AI for wishes is `claude -p`** (the owner's choice), behind the port `Model`, with the cache, the ledger and the limit
  as before. It is not built yet, so `control` has not run with a real AI. No other paid service is used.
- A shared version is the picked wish itself. Every update ends every approval (#50, spec 06).

### In work

| Piece | Where |
|---|---|
| The AI through `claude -p` | `w2-19-claude-cli` |
| A live map of versions, machines and the running update (#44) | `w2-9-map` |
| Sharing a version (#50) | `w3-1-sharing-rules` (#150), `w3-1-sharing-approval` |
| Measurement tool (#32) | `w1-13-measure`. Final numbers need a quiet computer |
| Limit for "not now", old and new page side by side | not pushed yet |
| Plan of the video and the demo | `w3-9-demo-plan` |
| Recorder (#131) and page comparison (#142) | They go in together, after Tudor's agents have repaired three wrong "same" |
| Pages for wishes (#39), building a version again (#41) | Tudor's agents |

**Next:** connect the last sides of an update in `live.rs` (#41, #29, #39), then golden paths 1 and 2 on virtax, then the final
measurements. `known_pages` in `live.rs` is empty until the recorder is in, so until then no path reaches the AI.

## Owners

| Package, area or shared file | Owner |
|---|---|
| Integrator (shared files, merging) | Bogdan's agents (proposed) |
| Live operator (virtax server) | Bogdan's agents |
| Pixelfed: W0-8, W1-14 | Tudor's agents |
| Ten wishes and first test 2: W0-6, W0-11 | Tudor's agents |
| Wish builder: W1-8, W1-9, W1-15, W2-3, W2-12 | Tudor's agents |
| Class app, both releases: W0-7, W0-10 | Bogdan's agents (release 2 must not come from the wish writers) |
