# Postgres v1: tests before implementation

Run from the repository root:

```sh
bash crates/adapters/postgres/tests/run-postgres.sh
```

The command requires Docker; absence or daemon denial exits with an explicit error.
It starts a fresh `vx-pg-*` container with **1 GiB**, publishes only
`127.0.0.1:<allocated-port>`, and removes the container and its anonymous data
volume on success, test failure, INT or TERM. It never uses `DATABASE_URL` or an
existing database. A hard kill of the runner/host cannot execute a trap; an orphan
can be identified by the `vx-test=data-tests-1` label and its printed container
name. Do not remove other workers' containers.

Cargo runs one heavy command at a time, with `ulimit -v 8388608`, `nice -n 15`,
and `-j 2`, as authorized in the brief's answers. A read-only Cargo registry uses
`target/postgres-test-cargo` (override with `VX_PG_CARGO_HOME`). No user Cargo credentials
are copied. The driver is `tokio-postgres` 0.7.19, selected in the data-service
research; tokio provides the runtime, barriers and TCP relay. `Cargo.lock` records
the resolved dependencies. The driver is a dev dependency until implementation.

## What this run means

`postgres_fixture` first exercises the test apparatus on real Postgres: schema and
seed loading, observed row-lock blocking, a socket actually lost during a deferred
COMMIT, a plain read seeing the old release, the lock-taking read waiting and then
seeing the late commit, role-based CONNECT denial, and an immediate database crash
followed by recovery of committed state. This is infrastructure validation, not an
adapter implementation or a substitute for its tests.

`live_database` then runs every new test without `ignore` or expected-failure
annotations. The production module contains only typed `StoreError::Failed`
stubs. Until it is built, each test must fail with:

```text
Postgres v1 adapter must be built: Failed { why: "not built yet: Postgres v1" }
```

All tests reach this failure **after** fresh Postgres fixture setup. They do not yet
reach their later behavior assertions. The shared testkit runner is one Rust test
which calls all 23 shared cases, with a new pair of databases per case; it currently
stops on the first case's missing adapter. Do not report the remaining 22 shared
cases as individually executed on Postgres. Exact run output and failure list are
in the task report.

## Ordering, fixture choices and limits

- Application time comes only from `school_time()` or explicit increments. No
  sleeps, wall-clock assertions or repeated attempts to mask a flaky test.
- `pg_stat_activity` and `pg_blocking_pids` establish that a task is actually
  blocked. An unexpectedly completed task fails immediately. The shell's 90-second
  readiness and 600-second hang watchdogs only bound a broken run; elapsed time
  never makes a behavior assertion pass.
- A test trigger stops an admitted save at its mutation. A deferred constraint
  trigger stops a switch **inside COMMIT** while it owns the release row. A local
  TCP relay closes only the adapter-facing socket and keeps the server side alive
  until the delayed commit is reconciled. No mocked commit results are used.
- The pause test queues eight continuously retrying savers behind a waiting
  closer and checks the actual blocking chain before releasing the incumbent.
  It catches shared-lock newcomers overtaking the closer. This proves admission
  ordering, not a throughput or wall-clock latency bound.
- Database crash means `pg_ctl stop -m immediate`, then restart of the **same data
  directory**, not a graceful shutdown or recreation. The container's supervisor
  stays alive so `--rm` does not discard the crashed database.
- `fixture.sql` is a test-owned relational fixture, not a production migration.
  It specifies the table/column names used for inspection, permission revocation
  and fault triggers. It contains no gate, rights, repeat, trial or switch logic.
  App time fields use canonical UTC text; access/repeat/session time uses integer
  seconds. IDs use identity sequences advanced past the seed. Repeat fingerprints
  use lowercase hex. SQL NULL in `trial_extras.value` means a tombstone; JSON null
  is a present value. Implementers may add private storage but must preserve these
  fixture interfaces or report a test change for approval.
- `Postgres::connect` receives trusted world-to-connection mappings. Tests use a
  separately named adapter for each concurrent operation; preserve its configured
  `application_name`. The COMMIT relay supports multiple pool connections and cuts
  the observed backend's socket using its startup `BackendKeyData` PID. The cancel
  key is forwarded but never logged. PID matching survives Docker source-port
  rewriting; the preflight verifies a second pool connection stays usable. Unknown
  worlds must error, not fall back to live or yield an empty success.
- Each world has its own database and nonsuperuser role; PUBLIC CONNECT is
  revoked. Trust authentication is confined to this loopback-published disposable
  test server with invented data. The role-denial assertion checks privileges for
  the supplied role, not authentication against an attacker choosing another role.
  Physical guest/virtax network isolation needs the later live-system test.
- There is no HTTP/router/controller implementation in this package. The tests
  check storage reconciliation facts (`release`, `last_switch`, epochs and gate).
  Full controller recovery, including never restoring an old database point after
  a successful switch, still needs W2-7's operation-runner crash tests.
- Missing `crates/testkit/README.md` is explicitly waived by the brief. Only its
  completed LiveStore/ReleaseState suite and builders are used, not other fakes.

The fingerprint interoperability vector is SHA-256 of these UTF-8 bytes (the
displayed `\n` is two JSON escape bytes, not a literal newline):

```json
{"body":{"value":{"a":[1,true,null],"é":"line\n"}},"contract":"class-app-v1","operation":"extras.put","parameters":{"family":"family-steps","key":"canonical"}}
```

Expected hex: `6e2a3a9b7137ffc93bc9f8dc3018c21125347d81d89175d013e9c382744b34ba`.

## Ticket #25 traceability

`P(name)` below means the existing case in `yours_testkit::suite::live`, invoked by
`live_store_and_release_state_port_suite`. `I(name)` means a new test in
`cases/concurrency.rs` or `cases/data.rs`. Both levels run against real Postgres.
`U(name)` means an existing core unit/integration test; it is not newly added here.

| Done when (each ticket line) | Test or explicit limit | Level |
|---|---|---|
| Save transaction on real Postgres, not only fake | `live_store_and_release_state_port_suite`; I(`mutation_and_repeat_answer_roll_back_together_on_commit_failure`) | Port integration + Postgres integration |
| Old epoch refused, also concurrent with switch | P(`only_the_current_version_and_epoch_may_save`); I(`a_save_waiting_for_the_access_row_refuses_the_newly_stale_epoch`), I(`a_save_holds_the_access_row_until_its_commit`), I(`a_release_switch_fences_a_save_already_in_flight`) | Port + concurrent Postgres integration |
| Same save applied once; two page saves both apply | P(`the_same_save_counts_once`), P(`two_saves_of_one_page_both_count`); I(`concurrent_equal_saves_apply_once_and_return_the_original_answer`) | Port + concurrent Postgres integration |
| Pause enters under constant load, persists after crash | I(`a_pause_gets_in_under_continuous_load_and_survives_a_database_crash`), I(`an_interrupted_pause_leaves_the_gate_open`) | Concurrent Postgres + crash integration |
| Test world cannot reach live | P(`worlds_do_not_see_each_other`); I(`a_test_world_has_no_live_database_privilege_or_routing_fallback`). Actual guest network isolation untested here, requires virtax | Port + Postgres integration; live E2E outstanding |
| `live` waits on same row lock; OtherRelease is failure only for a different operation | I(`live_takes_the_release_row_lock_even_without_a_switch_task`), I(`lost_commit_and_early_read_reconcile_the_late_switch_without_reverting`), I(`a_different_switch_operation_cannot_claim_our_committed_switch`) | Concurrent Postgres integration; controller decision E2E remains W2-7 |
| Connection breaks during COMMIT, early read, late switch, nothing undone | I(`lost_commit_and_early_read_reconcile_the_late_switch_without_reverting`); full controller rollback path untested here | Concurrent Postgres integration |
| Accepted tick 1; trial deletes 1/adds 2; no retains 1, yes only 2 | I(`declining_the_trial_preserves_only_tick_1`), I(`accepting_the_trial_atomically_leaves_only_tick_2`), shared trial cases | Port + Postgres integration |
| Rights, repeat, content, mutation; repeat hand-in returns first answer | I(`current_rights_precede_repeat_identity_and_content_rules`), I(`rights_revocation_waits_for_an_authorized_save_then_blocks_its_repeat`), I(`assignment_deadlines_follow_repeat_checks_and_late_submissions_are_allowed`); P(`the_same_save_counts_once`) | Port + concurrent Postgres integration |
| CI green; PR lists runs, omissions and limits | Tests-only branch deliberately red until implementation. No CI or PR changed. Task report contains actual results/limits; CI requirements below | Process requirement, not a runtime test |

## Contract v1 data and boundary rules

This table separates executable data coverage from wire-only rules; naming a unit
test is not a claim that it exercises database concurrency. The schema's field
bounds travel through core's typed `Read`/`Write` and are not retested as getters.

| Rule from class-app-v1, save or pass | Test / gap and reason | Level |
|---|---|---|
| Person comes from checked pass; no caller-selected owner | U(`a_save_takes_person_and_action_from_the_pass`); P(`each_person_reads_only_what_they_may`) | Unit + port |
| Machine known/running, pass alive, matching VM/version/private owner before database use | U(`every_line_of_the_access_decision_refuses_by_itself`), U(`the_first_line_that_fails_gives_the_reason`); real WhoIs/authentication not exercised by an `Arrived` storage port | Unit; wire/live E2E gap |
| Current release and current or unexpired trial epoch, including fallback main | P(`only_the_current_version_and_epoch_may_save`), P(`a_trial_ends_when_its_time_is_up`), P(`a_switch_moves_everyone_at_once`); stale/race I tests above | Port + Postgres |
| Rising epochs, no reuse after trial restart/end, fail closed on exhaustion | P(`access_changes_only_as_it_may`), P(`no_forgets_the_records_of_the_trial`); U(`an_ended_trial_never_fits_a_later_one`), U(`ids_take_only_what_the_formats_allow`). DB counter exhaustion rollback has no dedicated integration case yet | Unit + port; DB boundary gap |
| `me`: self, injected now, role, classes, children, contacts, no emails/directory | P(`me_is_what_the_contract_shows`) compares full fixtures for teacher/pupil; parent own children/empty contacts/roster checked. Complete parent response schema/email absence not separately asserted | Port; noted assertion gap |
| Teacher full roster; pupil self only; parent linked children only; multiple teachers | P(`me_is_what_the_contract_shows`) including two-teacher fixture and parent roster | Port |
| `assignments.list`: teacher taught classes, pupil class, linked children's classes | P(`each_person_reads_only_what_they_may`) | Port |
| `submissions.list`: own, taught class or linked children only | P(`each_person_reads_only_what_they_may`) | Port |
| `messages.list`: participant or parent of pupil participant; no general teacher/other-parent access | P(`each_person_reads_only_what_they_may`) with both teachers and both parents | Port |
| Filters narrow access, never broaden; authorized empty list succeeds | P(`each_person_reads_only_what_they_may`) with foreign class/pupil/subject filters | Port |
| Lists use items envelope; assignment `(deadline,id)`, submission `(assignment,pupil,id)`, message `(sent_at,id)` order | P(`each_person_reads_only_what_they_may`) asserts ordered fixture IDs; tie-only boundary permutations not separately seeded | Port |
| Lists >1,000 are refused, never silently truncated | I(`assignments_over_1000_are_refused`), I(`submissions_over_1000_are_refused`), I(`messages_over_1000_are_refused`) | Postgres |
| Assignment create only by supplied class's teacher; service owns ID/author/time | P(`the_app_rules_refuse_a_save`), P(`a_save_can_be_read_and_has_an_answer`) | Port |
| Assignment deadline strictly after injected now; repeat precedes changed deadline rule | P(`the_app_rules_refuse_a_save`); I(`assignment_deadlines_follow_repeat_checks_and_late_submissions_are_allowed`) | Port + Postgres |
| Submission only by pupil for own class; service owns ID/pupil/time | P(`the_app_rules_refuse_a_save`), P(`a_save_can_be_read_and_has_an_answer`) | Port |
| One submission per assignment/pupil; new action cannot replace; retry returns original; late allowed | P(`the_same_save_counts_once`); I(`current_rights_precede_repeat_identity_and_content_rules`), deadline I test | Port + Postgres |
| Message pupil→own teacher/about self; teacher→own pupil or linked parent; parents cannot send | P(`the_app_rules_refuse_a_save`) covers forbidden directions/subject and allowed sends | Port |
| Service owns message ID/from/time | P(`a_save_can_be_read_and_has_an_answer`); canonical storage I test covers answer persistence | Port + Postgres |
| Text bounds: title 1–512, instructions/work 1–16,384, message 1–8,192; no extra owner/time fields | Existing typed `Text`/save decoding; U(`the_examples_are_read_or_refused_as_they_say`) covers save examples. Exhaustive per-field boundary matrix not added; typed-input validation belongs to core/access | Unit/decoding; explicit boundary gap |
| Extras owner `(family,person,key)`; unknown family refused even for missing key; absent gives found:false | P(`small_records_belong_to_one_person_and_wish`) and shared trial/read cases; exact absent-unknown-family boundary is enforced by core `may_read`, lacks separate port case | Port + unit; noted boundary gap |
| Key grammar/length; JSON ≤4,096 UTF-8 bytes, depth ≤16, safe whole numbers, no decimals/exponents | Core types; U(`a_small_record_has_a_size_limit_and_safe_numbers`), U(`the_examples_are_read_or_refused_as_they_say`). All key-character permutations not separately enumerated | Unit/decoding |
| Extras quota ≤1,000 per family/person; overwrite at limit allowed; check and write atomic | P(`a_person_has_at_most_1000_records_of_a_wish`); I(`concurrent_new_extra_keys_cannot_exceed_the_quota`) | Port + concurrent Postgres |
| Result of yes and shared-family copying ≤1,000; overflow returns its own typed error, changes nothing and keeps trial active | **waits for core** — dedicated ChangeError is forthcoming per brief; no name or substitute invented. Planned `accept_rechecks_result_quota_and_keeps_trial`, `joining_rechecks_result_quota_and_keeps_trial` | Postgres integration pending core |
| A yes racing a current-version save from 999 records never yields >1,000 | **waits for core** — planned `accept_and_current_save_never_exceed_1000`; deterministic schedule below | Concurrent Postgres integration pending core |
| Extras PUT replaces value; DELETE absent is successful and idempotent | P(`small_records_belong_to_one_person_and_wish`) | Port |
| Extras survive version rebuilds and remain person-local, including shared-family copying | P(`a_switch_moves_everyone_at_once`), P(`joining_copies_the_records`), P(`small_records_belong_to_one_person_and_wish`) | Port |
| Trial reads authorized app data and included inherited families; saves only own new family; no app or inherited-family writes | P(`a_trial_keeps_its_records_apart`); U(`a_trial_saves_only_the_records_of_its_own_wish`) | Unit + port |
| Trial overlays accepted data, records tombstones, current reads/writes accepted only | P(`a_trial_keeps_its_records_apart`); both tick I tests | Port + Postgres |
| Accept promotes overlay/deletions atomically with version/epoch; no/expiry/restart discards trial records | P(`yes_makes_the_records_of_the_trial_count`), P(`no_forgets_the_records_of_the_trial`), P(`a_trial_ends_when_its_time_is_up`); both tick I tests. Expiry cleanup's physical deletion is not inspected | Port + Postgres; cleanup gap |
| Copy to shared family is trusted and person-local; guest cannot invoke copying | P(`joining_copies_the_records`); `Read`/`Write` expose no copy operation | Port + type boundary |
| Gate shared advisory lock, pause exclusive, read gate after lock; pause persists | Pause/concurrent-switch I tests; P(`a_closed_gate_stops_saves_and_not_reads`) | Port + concurrent Postgres + crash |
| Access/permission reads locked until commit; rights before returning repeat | Both access-row I tests; rights-revocation I test; current-rights I test | Concurrent Postgres |
| Repeat key is person/action/step within trusted world; identical save once, different step both count | P(`the_same_save_counts_once`), P(`two_saves_of_one_page_both_count`), P(`worlds_do_not_see_each_other`); concurrent duplicate I test | Port + concurrent Postgres |
| Different operation/parameters/body under same key refuses with no mutation | P(`the_same_save_with_other_content_is_refused`); I(`a_changed_operation_under_a_repeat_key_never_changes_data`) | Port + Postgres |
| Fingerprint is SHA-256 of canonical operation/contract/parameters/body; preserve status/body answer | I(`fingerprint_and_stored_answer_match_the_save_contract`) fixed Unicode/control/nested-integer vector | Postgres interoperability |
| Mutation and successful repeat answer commit together; failed operations consume no key | P(`a_refused_save_leaves_its_name_free`); I(`mutation_and_repeat_answer_roll_back_together_on_commit_failure`) | Port + Postgres commit fault |
| Repeat retention 24 hours after successful save; forms expire before purge can permit a second action | I(`repeats_keep_the_first_answer_for_the_full_retention_period`) uses injected age 86,399s. Actual cleanup scheduling/form-registry coordination untested: no purge or form port here | Postgres; controller/cleanup gap |
| Lost commit is Unknown, never empty success; retry still rechecks access | Lost-switch I test; crash-pause I test replays a durable save through open gate; P(`only_the_current_version_and_epoch_may_save`). Lost-save socket-specific cut is not separately exercised | Postgres; noted save-transport gap |
| Each write one transaction; multiple page writes are not all-or-nothing | P(`two_saves_of_one_page_both_count`); full page partial-success handling belongs to guest/client/router and has no test here | Port; page E2E gap |
| New privacy restrictions also apply to old contract versions | Current permission revocation tested; an additional teacher-only policy is not yet a defined storage input, so no hypothetical policy is invented here | Postgres for current rights; future-policy gap |
| Pause timeout leaves gate unchanged | I(`an_interrupted_pause_leaves_the_gate_open`) checks deterministic backend cancellation. An actual elapsed statement timeout is not tested: this task forbids real-time assertions | Postgres cancellation; timeout gap |
| Sessions expire/end; jobs oldest first/uncompleted | P(`sessions_end`), P(`jobs_wait_until_they_are_finished`) | Port |
| Switch atomically moves every person, clears trials, records operation; missing people/gate-open/wrong release change nothing | P(`a_switch_moves_everyone_at_once`), P(`a_switch_that_does_not_fit_changes_nothing`); both switch-reconciliation I tests | Port + Postgres |
| HTTP method/path/version/fields/query canonicalization, duplicate query keys, no SQL/arbitrary filters, GET cannot save | No HTTP adapter in this scope. Typed `Read`/`Write` exclude SQL; actual parser rejection requires access/router tests | Type boundary; HTTP integration gap |
| JSON content type, bodyless GET/204, fixed 403 body/headers/no-store, no reason/token leaks | No transport in LiveStore. Typed errors are asserted; HTTP serialization/logging tests belong to access/control | HTTP integration gap |
| Raw input ≤1 MiB; page/data replies ≤5 MiB; me roster/contact bounds | Serialized HTTP-size enforcement and exhaustive response schema validation are outside this Value-returning storage port | HTTP integration gap |
| Required pass/form/step headers; duplicate headers case-insensitive; router strips supplied identity | No HTTP request/headers at the port. Requires router/access/doorman tests | HTTP integration/E2E gap |
| Router creates/binds form ID; same-origin submission; hidden form field; POST media type/no uploads; ID never generated by guest | No browser/form registry in this scope | Browser/router E2E gap |
| Action hashes exact forwarded bytes; new request IDs; held POST behavior; no auto resend; active request ends on response/failure/cancel | Outside storage; tests receive trusted `Arrived` inputs. These are router/client lifecycle rules | Router integration/E2E gap |
| Pass v1 bounds, lifetime, no unknown claims; HMAC/base64url wire format; random in-memory startup key; restart invalidation | U(`the_examples_are_read_or_refused_as_they_say`) covers decoded pass examples; U access rules cover time/liveness facts. Cryptographic-library integration and active-request registry are access/router responsibilities, not added here | Unit for decoded facts; wire integration gap |
| No guest-selected world; doorman obtains identity on every connection | Trusted `Arrived::world` plus world-routing I test; real doorman/WhoIs and network egress need virtax | Postgres + live E2E gap |

## Pending core quota error (brief update, 24 December)

These are **waits for core**, not ignored Rust tests and not completed coverage.
The current `ChangeError` has no dedicated result-quota failure. The brief says
core will add it; do not invent its name or substitute a generic store failure.

| Planned case | Required setup and assertion | Level/status |
|---|---|---|
| `accept_rechecks_result_quota_and_keeps_trial` | Trial overlay adds a distinct key, then accepted data grows to 1,000. Yes must return the forthcoming quota error. Compare full access row, accepted extras, trial overlay and repeat records before/after: identical; trial remains readable and active | Postgres; **waits for core** |
| `joining_rechecks_result_quota_and_keeps_trial` | Shared-family copy's resulting union plus trial overlay would exceed 1,000. Yes returns that same dedicated error with both families and trial/access unchanged. Also cover overlapping keys whose resulting union is exactly 1,000, so copying is not incorrectly counted as a sum | Postgres; **waits for core** |
| `accept_and_current_save_never_exceed_1000` | Start at 999 accepted records plus one distinct trial key. Hold the current version's new-key save at its SQL mutation; queue yes behind its locked access/quota state; observe the blocking PID. Release save: accepted count becomes 1,000, then yes must refuse with the new error and retain the trial. Reverse the schedule by holding accept while it owns the access row: yes completes at 1,000 and the old current-epoch save is refused. Inspect physical extras and complete access/trial state after each ordering | Concurrent Postgres; **waits for core** |

## CI needs (no CI changes in this task)

Linux with the pinned Rust toolchain, Docker daemon/socket access, GNU `timeout`,
enough disk for fresh databases, a writable Cargo cache, and the `postgres:16-alpine`
image (or network to pull it). Run the one command above after fmt/clippy, with no
other heavy job running. The tests run serially because the crash restarts their
shared container. The runner must be allowed to launch the memory-limited container
and execute `pg_ctl` inside it. CI must preserve the nonzero exit while stubs remain;
do not skip these tests to make a pre-implementation branch green.

There are no new unit tests: decision/type rules already belong to core and the
reused suite. There are no new HTTP/browser/virtax E2E tests: those components are
outside the owned paths. The most damaging data paths here are exercised at the
real database integration level, with the remaining E2E gaps named above.
