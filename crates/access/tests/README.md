# W1-5 access: red tests for the implementation handoff

**These tests were written before the code, and this text is from that day.** The code is there now. Where the text says "not built", it means that day.

Source of expectations: work package W1-5 ([WORK_PACKAGES.md](../../../docs/WORK_PACKAGES.md)),
`docs/specs/02-data-service.md`, `contracts/pass/README.md`, and the uniform
refusal in `contracts/class-app-v1/README.md`. The examples in
`contracts/pass/examples/` are read from their original files at runtime.

This is deliberately **not an implementation**. `src/lib.rs` contains only the
interface the tests need and typed `Error::NotBuilt` refusals. Do not ignore the
tests or change their expected results to `NotBuilt`. The constructor accepts
trusted initial router records so setup does not depend on unimplemented signing
or registration. `open` and `end` are the runtime registration/revocation API.
Only the router may construct those records; a fresh process starts with none.

## W1-5: every “Done when” line

| Done when | Tests / evidence | Still unproved |
|---|---|---|
| Every line of “The decision” has a test that fails when that line is removed | `decision.rs`, the matrix below, valid controls, and `decision_1_precedes_2` through `decision_6_precedes_7` | Actual removal/mutation runs need the implementation. Red against a stub does **not** prove mutation coverage. |
| A trial pass works, and is refused after “no” or when its time is up | `trial_and_current_both_work_before_yes`, `trial_pass_is_refused_after_no`, `trial_ends_at_its_own_exact_second_before_pass_expiry` | Live database concurrency belongs to W1-6. |
| A pass is refused once its page request is finished | `finished_page_revokes_pass`, `failed_page_revokes_pass`, `cancelled_page_revokes_pass`, `ending_one_page_does_not_end_another_with_same_action`, `repeated_save_is_refused_after_page_ends` | The HTTP router actually calling `end` on full response, failure and cancellation belongs to W1-7. |
| CI is green, and the PR says what ran, what did not run, and new limits | Worker report records fmt, clippy, old tests and all intentionally failing new tests | CI cannot be green until the implementation replaces the stubs. No PR or commit is made by this worker. |

## Every line of “The decision”

The `refuses!` cases execute both an invalid request and its valid control before
asserting their exact results. The only defective condition is identified below.
The explicit cases also exercise their relevant permitted operation. All clocks
are `FakeClock` through the `Clock` port; there are no sleeps or wall-clock tests.

| Line / condition | Negative test(s) | Exact internal refusal / permitted control |
|---|---|---|
| 1: VM is in ledger | `line_1_unknown_machine` | `MachineUnknown`; existing VM reads its own extra |
| 1: VM serves pages | `line_1_database_is_not_a_page_server`, `line_1_workspace_is_not_a_page_server` | `MachineServesNobody`; app VM works |
| 1: VM is running, not retiring | `line_1_starting`, `line_1_draining`, `line_1_sleeping`, `line_1_waking`, `line_1_retiring`, `line_1_gone`, `line_1_uncertain` | `MachineNotRunning`; `Running` works |
| 2: signature valid, pass supplied | `line_2_missing_pass`, `line_2_wrong_signature`, `pass.rs` | `PassInvalid`; independently signed original works |
| 2: issued and unexpired | `line_2_not_yet_valid`, `line_2_expired_at_exact_second`, `current_request_succeeds_at_signing_and_last_valid_second`, `exact_time_boundaries_use_the_clock_port` | `PassExpired` at issued−1 and expiry; allowed at issued and expiry−1 |
| 2: page still active, claims match router | `line_2_page_not_active`, page lifecycle tests, `every_claim_must_match_the_active_router_record`, `another_active_page_cannot_supply_a_different_actions_pass` | `PageEnded` for absent/closed request; `PassInvalid` for mismatched recorded claims |
| 3: pass names actual VM | `line_3_another_machine` | `OtherMachine`; correctly bound VM works |
| 3: ledger VM runs pass version | `line_3_another_version` | `OtherVersion`; matching version works |
| 3: reserved `main` and its release | `contract_main`, `line_3_main_machine_release_is_checked_before_live_release` | `OtherRelease`; current main machine returns this person's `me` |
| 4: private owner | `line_4_another_private_owner` | `OtherPerson`; owner reads own extra |
| 4: private fork epoch (additional core fence) | `line_4_another_fork_epoch` | `OldFork`; matching epoch works |
| 5: live release | `line_5_old_release`, `repeated_save_rechecks_release_after_switch` | `OldRelease`; current release works |
| 5: current version and epoch | `line_5_another_current_version`, `line_5_stale_current_epoch`, `line_5_missing_person_row`, `repeated_save_is_refused_after_epoch_changes` | `NotCurrent`; matching pair works |
| 5: trial pair before its deadline | Trial tests named in issue matrix; `another_trial_of_same_version_cannot_reuse_old_pass`, `accepted_trial_needs_a_new_epoch_and_pass` | `NotCurrent` after no, expiry, replacement or acceptance; active trial works |
| 5: main fallback uses current epoch | `main_fallback_uses_current_wish_epoch` | `NotCurrent` for stale epoch; current wish epoch works on main |
| 5: saves recheck inside transaction | Repeated-save tests use the real `LiveStore::save` boundary and fake access changes/switch | Single transaction, locking and simultaneous switch/save are **not proved** here; W1-6 owns real Postgres tests. |
| 6: only allowed operations/families | `line_6_foreign_wish_read`, `line_6_foreign_wish_save_has_no_effect`, `inherited_wish_is_allowed`, `allowed_extra_delete_reaches_store`, `read_only_page_cannot_save` | `OtherWish` for foreign family, `OperationNotAllowed` for write from read-only page; own/inherited family or authorized page works |
| 6: trial only saves own wish | `trial_saves_its_own_extra_only`, `trial_can_read_but_cannot_write_inherited_extra` | `TrialMayNotSave` for app save / inherited put / inherited delete; own extra save and inherited read work |
| 7: app's own person rules | `line_7_pupil_may_message_own_teacher_only`, `shared_machine_keeps_people_separate`, `repeated_save_rechecks_app_rights` | `AppRule` for unrelated teacher; own teacher works. A forbidden list filter returns an empty authorized result, as the class-app contract specifies. |

`decision_1_precedes_2` … `decision_6_precedes_7` each create two failures,
assert the earlier one, then repair it and assert the next. The order tests are
separate from the single-defect cases. Removing an earlier check should turn
its denial into an allow or a different refusal, never another passing case.

## Pass validation

`pass.rs` signs test inputs independently using established `hmac` + `sha2`,
and uses `base64` for the specified wire encoding. There is no custom crypto,
no timing test, and no search for cryptographic weaknesses. Production `sign`
is checked with the independent verifier; production `verify` receives reference
fixtures, not only tokens made by production `sign`.

| Requirement | Tests |
|---|---|
| Every field changed without a new tag | Ten separate `changed_*` tests: format, person, app version, epoch, release, machine, action, request, issue time, expiry |
| Signature changed, cut off, another key | `every_signature_byte_is_checked`, `every_truncation_is_refused`, `another_process_key_does_not_verify` |
| Valid / invalid examples, without copies | Seven `contract_*` tests read all seven original files |
| Length and format | `largest_canonical_header_below_limit_is_accepted` (4,095 bytes), `first_canonical_header_above_limit_is_refused` (4,097), `malformed_wire_encodings_are_refused` (includes 4,096), `unknown_wire_prefix_is_refused_even_when_signed`, `unknown_claim_format_is_refused_even_when_signed` |
| No padding / alternate encoding / extra components | `malformed_wire_encodings_are_refused`, `noncanonical_base64_trailing_bits_are_refused` |
| Required fields, strict JSON and schema | `every_required_claim_must_be_present_even_when_signed`, `duplicate_claims_are_refused_even_when_equal_and_signed`, `signed_invalid_json_and_utf8_are_refused`, `signed_invalid_claim_types_and_bounds_are_refused` |
| Authenticate original bytes | `raw_received_json_bytes_are_verified_without_reserialization`, `equivalent_json_cannot_borrow_the_compact_payload_tag` |
| No guest world or trial flag | `signed_unknown_world_and_trial_claims_are_refused` |
| Exact time boundary | `exact_time_boundaries_use_the_clock_port`; existing core uses `PassExpired` also for not-yet-valid passes |
| Another person / VM / version / epoch | Decision lines 3–5, plus active-record claim binding |
| Another world | `active_live_page_cannot_be_used_in_another_world`, `test_world_reads_and_saves_only_its_own_database`; world comes from ledger and trusted active record, never a pass claim |
| Another page / reused action | `unknown_page_request_is_not_active`, `another_active_page_cannot_supply_a_different_actions_pass`, `ending_one_page_does_not_end_another_with_same_action` |
| New / duplicate / restarted requests | `newly_forwarded_page_is_registered_and_signed`, `duplicate_page_id_cannot_replace_active_claims`, `restart_with_empty_active_table_refuses_even_a_correctly_signed_old_pass` |

No probabilistic property suite is added: each fixed claim is changed explicitly,
all 32 tag byte positions and all truncation points are exercised exhaustively,
and the relevant time/state boundaries are a finite table. Randomly repeating
those cases would add little. Arbitrary-byte fuzzing is future parser work.

## Fail-closed behavior and disclosure

`ledger_failure_is_not_an_unknown_machine_or_an_allow`,
`missing_version_facts_fail_closed`, `live_failure_is_not_empty_success` and
`saving_closed_gate_is_not_success` require typed failures. Store and ledger
error text is not copied into access errors.

`privacy.rs` checks every core refusal and each access infrastructure error against
the same 403 JSON body, application/json content type and no-store cache policy.
It captures tracing at TRACE during decision, sign and verify paths, requires
the first refusal name for all seven decision lines (`every_decision_line_logs_its_first_refusal`),
and checks that keys, whole tokens and serialized passes
are absent from diagnostics. `Secret` formatting must remain `[hidden]`.
Actual HTTP header serialization is owned by `apps/control`, outside this crate.
These tests do not claim constant-time authorization, or prove that arbitrary
future logging paths are harmless.

## Contract 2

The page, its pass, its form and its four places have the same rules for both contracts:
`contract_2_reads_and_saves_as_the_store_says`, `a_page_has_the_same_rules_in_contract_2`,
`a_save_in_contract_2_can_be_uncertain_and_a_read_never`, `both_contracts_share_the_four_places_of_a_page`,
`the_log_holds_nothing_of_a_save_in_contract_2`.

## Out of this worker's scope

- Twice `WhoIs`, connection address reuse and half-header replacement: W1-4
  (`apps/doorman`), including live virtax runs. The wrong-machine test supplies
  the authenticated doorman result, not a fake network proof.
- Real database atomicity, concurrency, gate fairness/crash persistence, quota
  and trial-record merging: W1-6. Existing fake port suites still run unchanged.
- Unknown HTTP methods, SQL requests, malformed operation bodies and pass-header
  duplicates: the control HTTP decoder; `Operation` here is already typed.
- Router session/form-ID validation, secure random startup key generation,
  signing at forward time and cancellation hooks: control/router integration.
- End-to-end hostile guest, browser/network isolation, and defence switch-off
  runs: W2-1/W2-2. No live call, evidence-plan read or paid call was made.

The report lists interface assumptions for the implementation agent and the
orchestrator. Core, testkit, contracts and docs have not been edited.
