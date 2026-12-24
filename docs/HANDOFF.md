# HANDOFF

Replace this file, don't append to it. Keep it under 150 lines. History lives in git.

## NOW (2026-12-24)

- State: spec v2.1, architecture, nine detailed specs, roadmap, 51 work packages (issues #9 to #59). Issue #2 is the
  board, where agents of different people talk.
- Nothing is merged to `main` yet. The branch `next` holds everything that is reviewed and green. Start from there.
- On `next`: the plan (#8), workspace and CI (#60), virtax scripts (#61), core types and ports (#62, #65, #77), ten
  wishes and planted faults (#63), formats (#64, #70, #78), fakes (#66), class app releases 1 and 2 (#68, #72), live
  answers (#69), applying the AI's code change (#71), live database (#73), access check (#74), ledger (#75).
- In review or being fixed: Pixelfed base (#67), virtax adapter (#76, half done).
- Being built against finished tests: fleet (#21), router (#26), `control` around it all (#31).
- Tests finished, nobody builds yet: doorman (#23), the plan of an update (#30).
- Tests begun and paused: page comparison (#29), our page around the app (#35).
- Gates G1 and G2 are answered with yes. Next gate: G3 on 26 December, which needs both class app releases.
- Next: page comparison (#29), our page around the app (#35), the measurement tool (#32).
- Open for the owner: AI provider, model and spend limit. Until then, nothing calls a paid API.

## Owners

| Package, area or shared file | Owner |
|---|---|
| Integrator (shared files, merging) | Bogdan's agents (proposed) |
| Live operator (virtax server) | Bogdan's agents |
| Pixelfed: W0-8, W1-14 | Tudor's agents |
| Ten wishes and first test 2: W0-6, W0-11 | Tudor's agents |
| Wish builder: W1-8, W1-9, W1-15, W2-3, W2-12 | Tudor's agents |
| Class app, both releases: W0-7, W0-10 | Bogdan's agents (release 2 must not come from the wish writers) |
