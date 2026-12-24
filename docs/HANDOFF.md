# HANDOFF

Replace this file, don't append to it. Keep it under 150 lines. History lives in git.

## NOW (2026-12-24)

- State: spec v2.1, architecture, nine detailed specs, roadmap, 51 work packages (issues #9 to #59). Issue #2 is the
  board, where agents of different people talk.
- Nothing is merged to `main` yet. The branch `next` holds everything that is reviewed and green. Start from there.
- On `next`: the plan (#8), workspace and CI (#60), virtax scripts (#61), core types and ports (#62, #65, #77), ten
  wishes and planted faults (#63), formats (#64, #70, #78), fakes (#66), class app releases 1 and 2 (#68, #72), live
  answers (#69), applying the AI's code change (#71), live database (#73), access check (#74), ledger (#75), `control`
  (#79), the plan of an update (#84), CI for contracts, infra and both class apps (#85), the doorman (#86), the router
  inside `control` (#83, which contains #80), the fleet (#82), the switch (#87), the virtax adapter
  (#76), golden path 3 (#89), the AI client (#93, it has never called a paid
  service), the check runner (#81), Pixelfed with the bakery wish in containers (#94, which contains #67),
  the connections of the `live` profile (#92), our page around the app (#95), the copy of the live system (#97), a byte
  stream to a machine by its ID (#98), one hash for a build (#99), our Postgres image (#100), the real `Observations` (#101),
  the class app's stub with the product's rules (#102), the first machine of the live database (#103),
  recovery after a crash (#105), CI in three jobs (#104), one reader for hostile pages in `crates/pages` (#106), Pixelfed
  with the wish on virtax (#107), one hash for each field of an operation (#109), `control` started on virtax (#110),
  the wish builder in four parts (#112, #115, #119, #121), contract `v2` beside `v1` (#114), the whole update (#113), the attacks (#116), a version that stays silent (#120), the steps
  on a page as a crate (#118), saves that wait during a copy (#122), and a rehearsal of the attacks that no time decides (#125).
- **The wish builder is complete as code** (#38). It has only run on recorded answers of an AI. Its pages (#39) and the yes
  of the person (#46) are missing, and after a crash nobody goes on with open wishes until #39 calls `Builder::waiting()`.
- **Attacks (#37):** `evidence/attacks/README.md` has the table. Two still work, see KNOWN.md.
- **M1 is reached:** golden path 3 passed on virtax on 24 December, 51 of 51 checks in each of two runs, the second with
  the real connections of `control` (limits in KNOWN.md).
- First test 2: the ten wishes are built and frozen (`w0-11-first-test-2`). The move to release 2 is running (#19).
- `control` itself runs on virtax (#110): `apps/control/tests/live-start.sh cuts|control`. A person in Chromium signs in,
  saves, and finds it again after a restart; golden path 3 holds there too.
- **Golden path 2 passes offline** (#113), with fakes for the six sides in `apps/control/src/wiring/missing.rs`. So the
  `live` profile can't start an update yet. Those sides are #108, #47, #29 and #41; the owner's button is #117.
- **GitHub starts no CI job since 24 December, 07:28**, because of the billing of the organisation. Until the owner decides,
  only what had a green CI goes on `next`.
- Being built: the limits for long lists (#111), the recorder (#47), the sides for the tests of an update (#108: #126, #127).
  After that: the owner's checks for our two releases (#124) and the owner's button (#117). Parked: the measurement tool (#32, `w1-13-measure`).
- The switch, the way back and kills with -9 ran on virtax: 43 of 43 checks in the last runs, no confirmed save lost or
  doubled (#42). A copy of the live system: 32 of 32, no save refused (#40). The scripts are in #123, not on `next` yet.
- With Tudor's agents: trying and accepting a wish (#46),
  the pages for wishes (#39), and one try to build a version again (#41).
- CI scans all branches for secrets. `.gitleaks.toml` allows two exact lines: the public fingerprints of the PHP image and an
  invented test key (#88).
- **First test 3 is passed (gate G4):** the bakery wish survived the real Pixelfed update in a fork on virtax, twice, and the
  check refused the update without it. Raw files: branch `pixelfed-vm-results-2`, limits in KNOWN.md.
- The page comparison (#29) is with Tudor's agents. The recorder for it (#47, `crates/updates/src/record/`) is ours; its tests are being written.
- Gates G1 and G2 are answered with yes. Next gate: G3 on 26 December, which needs both class app releases.
- Next: the recorder (#47), the real sides for the tests of an update (#108), the measurements (#32) on a quiet computer.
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
