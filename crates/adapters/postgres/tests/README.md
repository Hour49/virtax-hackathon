# Postgres v1: real database tests

Run from the repository root:

```sh
bash crates/adapters/postgres/tests/run-postgres.sh
```

The command requires Docker; absence or daemon denial exits with an explicit error.
It runs eight independent parts in parallel, each on its own fresh `vx-pg-*`
container: fixture preflight, data cases, quota cases, concurrency cases, connection cases, the cases of
contract 2, the shared port suite, and the author's ignored library tests. Every container has **1 GiB**,
uses a random loopback port, and is removed with its anonymous volume after success,
failure, INT or TERM. It never uses `DATABASE_URL` or an existing database. A hard
kill cannot run a trap; the printed names and `vx-test=data-tests-1` label identify
these disposable containers. Do not remove other workers' containers.

The image is Postgres 17, pinned to the immutable manifest digest
`postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325`.
The recorded run reported PostgreSQL **17.12**. The first run may need to download
this image and compile dependencies. Builds run once, serially, before the test
parts start. Cargo uses `ulimit -v 8388608`, `nice -n 15`, and `-j 2`; a read-only
Cargo registry falls back to `target/postgres-test-cargo` (override with
`VX_PG_CARGO_HOME`). No user Cargo credentials are copied.

## What this run means

`postgres_fixture` validates real schema/seed loading, observed row-lock blocking,
a socket lost during a deferred COMMIT, an early plain read and late lock-taking
read, role-based CONNECT denial, and recovery after an immediate database crash.
Its success marker is required. Each test part must report at least one passing
test and zero failures; a successful Cargo exit with zero matching tests fails the
runner. All parts are awaited even when one fails, and their logs remain in the
printed `/tmp/vx-pg-run.*` directory.

The integration binary contains **41 tests** (14 data, 4 quota, 9 concurrency,
4 connections, 9 contract 2, 1 shared-port-suite entry point). One of the 9 runs the
14 cases of `yours_testkit::suite::contracts`, each with fresh databases. The shared entry point invokes all **28 port
cases**, with fresh databases per case; it is not 26 Rust test harness entries.
The author part runs `cargo test --locked -j 2 -p yours-adapter-postgres --lib --
--ignored --test-threads=1 --nocapture`: **27 real database tests**. The 11 offline
library tests remain part of ordinary workspace `cargo test`.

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
- `fixture.sql` is an independent expected schema, not a production migration.
  It specifies the table/column names used for inspection, permission revocation
  and fault triggers. It contains no gate, rights, repeat, trial or switch logic.
  App time fields use canonical UTC text; access/repeat/session time uses integer
  seconds. IDs use identity sequences advanced past the seed. Repeat fingerprints
  use lowercase hex. SQL NULL in `trial_extras.value` means a tombstone; JSON null
  is a present value. Implementers may add private storage but must preserve these
  fixture interfaces. The author's
  `the_first_migration_makes_the_tables_that_the_tests_use` compares columns,
  nullability, defaults, identities, constraints and initial gate/release rows
  against this independent fixture. Loading `src/v1/schema.sql` on both sides
  would turn it into a self-comparison and miss a missing production constraint.
  Both SQL files are retained for that independent check; no adapter transaction
  logic is duplicated. A scratch mutation removing the production submission
  uniqueness constraint is detected by that test.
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

## W1-6: traceability

`P(name)` below means the existing case in `yours_testkit::suite::live`, invoked by
`live_store_and_release_state_port_suite`. `I(name)` means a new test in
`cases/concurrency.rs` or `cases/data.rs`. Both levels run against real Postgres.
`U(name)` means an existing core unit/integration test; it is not newly added here.

| Done when (each line of the work package) | Test or explicit limit | Level |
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
| CI green; PR lists runs, omissions and limits | The existing Postgres CI job calls this runner. No CI or PR changed; the task report records runs and limits | Process requirement, not a runtime test |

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
| Lists of assignments and messages have the newest items within 1,000 and 400 KiB of text; submissions over 1,000 are refused, never cut | `suite::lists`, run by `cases/lists.rs`; I(`assignments_over_1000_give_the_newest`), I(`messages_over_1000_give_the_newest`), I(`submissions_over_1000_are_refused`). Submissions over 5 MiB are refused by `control`, not here | Port + Postgres |
| A sender has 50 messages and 72 KiB in 24 hours, and the same for assignments; after the repeat record; one count for both contracts | `suite::lists` | Port + Postgres |
| Two saves of one sender at once can't both take the last place; other senders don't wait | `two_messages_at_once_cannot_both_be_number_50`, `two_messages_at_once_cannot_both_be_the_last_of_72_kib`, `two_assignments_at_once_cannot_both_be_number_50` in `cases/quotas.rs` | Concurrent Postgres |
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
| Result of yes and shared-family copying ≤1,000; overflow returns its own typed error, changes nothing and keeps trial active | P(`a_yes_with_too_many_records_changes_nothing`), P(`joining_with_too_many_records_changes_nothing`); I(`refused_yes_rolls_back_deletions_overwrites_and_inserts`), I(`refused_join_rolls_back_copies_and_trial_rows`) inspect complete physical snapshots and assert `ChangeError::TooManyRecords` | Port + Postgres integration |
| A yes racing a current-version save from 999 records never yields >1,000 | I(`current_save_before_yes_rechecks_the_quota_and_preserves_the_trial`), I(`yes_before_current_save_fences_the_old_epoch_at_the_quota`) establish both orders using blocked backend PIDs | Concurrent Postgres integration |
| Extras PUT replaces value; DELETE absent is successful and idempotent | P(`small_records_belong_to_one_person_and_wish`) | Port |
| Extras survive version rebuilds and remain person-local, including shared-family copying | P(`a_switch_moves_everyone_at_once`), P(`joining_copies_the_records`), P(`small_records_belong_to_one_person_and_wish`) | Port |
| Trial reads authorized app data and included inherited families; saves only own new family; no app or inherited-family writes | P(`a_trial_keeps_its_records_apart`); U(`a_trial_saves_only_the_records_of_its_own_wish`) | Unit + port |
| Trial overlays accepted data, records tombstones, current reads/writes accepted only | P(`a_trial_keeps_its_records_apart`); both tick I tests | Port + Postgres |
| Accept promotes overlay/deletions atomically with version/epoch; no/expiry/restart discards trial records | P(`yes_makes_the_records_of_the_trial_count`), P(`no_forgets_the_records_of_the_trial`), P(`a_trial_ends_when_its_time_is_up`); both tick I tests inspect physical removal of records and tombstones. Expiry cleanup's physical deletion is not inspected | Port + Postgres; cleanup gap |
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
| New privacy restrictions also apply to old contract versions | `contracts::both_contracts_pass_the_suite` | Port + Postgres |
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

## Quota and rollback checks

The quota race stops **only the first key** at its INSERT trigger. The second save
must wait on the adapter's own serialization, not the test trigger. Removing the
quota advisory lock therefore fails the test immediately on premature completion.

The two save/accept schedules begin with 999 accepted records plus one trial key.
Save first: the current save fills the accepted set to 1,000, then yes refuses and
keeps the trial and complete access row. Yes first: the accepted trial fills the set
to 1,000, then the old-epoch save is refused without consuming its repeat key.

The refused-yes and refused-join cases compare all rows of `access`, `extras`,
`trial_extras`, and `applied_requests`, including overwritten values and tombstones.
They then repair the overflow and successfully accept. The yes case proves that an
over-limit trial can edit and delete but cannot add; the join case checks overlapping
keys count once and trial deletions apply after copying. These assertions complement
the unchanged port suite's plain quota cases.

## CI needs

Linux with the pinned Rust toolchain, Docker daemon/socket access, GNU `timeout`,
enough disk for fresh databases, a writable Cargo cache, and the pinned image (or
network to pull it). Run the one command above after fmt/clippy with no other heavy
build running. Each part uses serial Rust tests because crash tests restart their
own container. The eight independent parts run side by side; crashes cannot interrupt
another part. The runner must be allowed to launch the memory-limited containers
and execute `pg_ctl` inside them.

There are no new unit tests: decision/type rules already belong to core and the
reused suite. There are no new HTTP/browser/virtax E2E tests: those components are
outside the owned paths. The most damaging data paths here are exercised at the
real database integration level, with the remaining E2E gaps named above.
