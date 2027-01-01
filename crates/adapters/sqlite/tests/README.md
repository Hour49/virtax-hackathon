# SQLite ledger acceptance tests

**These tests were written before the code, and this text is from that day.** The code is there now. Where the text says "not built", it means that day.

Tests first for work package W1-3 ([WORK_PACKAGES.md](../../../../docs/WORK_PACKAGES.md)).
The adapter is intentionally unbuilt. No test is ignored or expected to fail.

## Work and verification

1. Define only the adapter signatures needed below, returning typed unbuilt errors.
2. Wire the existing ledger suite to a fresh temporary file for every case.
3. Add subprocess durability, interrupted transaction, runner ordering, concurrent
   writer, invalid format, and read-only file cases. Check the process/file tools
   separately against small raw SQLite fixtures.
4. Run formatting, warning-free clippy, the complete command, and workspace tests.
   Record actual failures and limitations in the requested report. No commits.

## Run

From the worktree root:

```sh
bash crates/adapters/sqlite/tests/run.sh
```

Needs Rust 1.100, a C compiler for bundled SQLite, Bash, GNU `timeout`, and an
unprivileged Unix user. There are no services, credentials, Docker, paid calls,
or runtime network requests. Cargo needs its usual dependency cache/downloads.
The worker is an example target so it can use dev-dependencies without becoming
an application binary. Running `cargo test` directly requires building that
example first; a missing worker fails explicitly. `LEDGER_TEST_WORKER` can point
to the built worker when an external runner relocates executables.

The script applies the approved `ulimit -v 8388608`, `nice -n 15`, and `-j 2`.
Build jobs run sequentially; eight independent tests run concurrently. Each test
owns a temporary directory, including SQLite sidecars and worker result files.
Children are killed and reaped on panic; read-only permissions are restored by
a guard before temporary-directory cleanup. Pipes establish event order. There
are no sleeps, clock reads, timing assertions, or probabilistic retry loops.
The 55-second command timeout (plus 2 seconds to kill a stuck process group) is
only a deadlock watchdog, never evidence that a write has started or finished.
Compilation is outside that watchdog; a cold dependency build may take longer.

The seven `tools_*` tests are harness preflight, intentionally green without an
adapter. Run them separately after building the example:

```sh
cargo test -p yours-adapter-sqlite --test ledger tools_ -- --test-threads=8
```

## W1-3: coverage

| Done when (verbatim) | Test / evidence | Level |
|---|---|---|
| The ledger port tests pass on SQLite | `shared_ledger_suite_on_sqlite`, calling the unchanged `yours_testkit::suite::ledger::run` with a fresh file per case | Integration, real adapter |
| A planned step is stored before the call it belongs to | `runner_plan_and_started_step_are_durable_before_the_call`: real `Runner`, signal from inside `Step::run`, SIGKILL, reopen; exact full plan, `Started` first step and `Waiting` second step | Integration, real subprocess and disk |
| A half-written file or an old format gives a typed error | `half_written_file_is_damaged_and_untouched`, `damaged_sqlite_page_is_rejected_and_untouched`, `existing_empty_file_is_not_silently_initialized`, `old_format_has_its_own_error_and_is_untouched`, `newer_format_has_its_own_error_and_is_untouched` | Integration, actual file bytes |
| CI is green, and the PR says what ran, what did not run, and new limits | No behavioral test can establish this. Formatting, clippy, command output, workspace results, and limits are recorded in the handoff report. Tests are deliberately red until implementation; no PR or CI change in this task | Repository/review gate |

The shared suite contains `what_is_not_there_is_none`,
`a_row_is_added_then_replaced`, `all_rows_survive_a_restart`,
`two_releases_have_a_base_each`,
`a_yes_can_be_taken_back_and_given_again`, `a_plan_is_added_once`,
`a_step_changes_alone`, and `open_work_is_listed_oldest_first`. No cases are
copied. With the stubs it stops at the first open in its first case; later
cases are wired but not yet executed.

## File-only requirements

| Requirement | Tests and observable failure caught |
|---|---|
| Each write answer means stored | `stored_machine_survives_sigkill`, `stored_machine_insert_survives_sigkill`, `stored_version_survives_sigkill`, `stored_approval_survives_sigkill`, `stored_withdrawal_survives_sigkill`, `stored_update_survives_sigkill`, `stored_plan_survives_sigkill`, `stored_step_survives_sigkill`, `stored_operation_state_survives_sigkill`: an ACK immediately after the selected port future returns `Ok`, with its connection still alive; kill signal must be 9; the adapter reopens the crashed file before any raw SQLite inspection. Compare every baseline row plus the requested change, including a second, untouched machine with a distinct ID. Lists also detect lost or invented machines, versions, updates, and open operations |
| Base writes are durable and scoped by release | `stored_base_insert_survives_sigkill`, `stored_base_replacement_survives_sigkill`, `stored_base_removal_survives_sigkill`: insert a third release, replace one point, or remove one release; after ACK and SIGKILL, check each base by key and the exact list, preserving the other release and all unrelated records |
| An interrupted base write does not lose either release | `killed_base_replacement_preserves_old_point_and_other_release`, `killed_base_removal_preserves_both_releases`: use the same verified uncommitted-write/SIGKILL protocol and require both original bases after recovery |
| A failed save may already be stored | `failed_base_save_can_be_removed_and_replaced_after_restart`: a real `save_base` returns the one-shot post-commit error; an independent reopened adapter sees its new point. The child removes that release, verifies its absence, saves another point, and checks its own keyed read and exact base list before being killed. Reopen and require exactly the replacement and the untouched release, with every unrelated record preserved |
| Crash during a write preserves old rows | `killed_machine_replacement_preserves_old_row`, `killed_step_write_preserves_old_plan`, `killed_plan_insert_does_not_invent_a_row`: snapshot after the child opens, pause after SQL and uncommitted dirty-page flushing; independently prove a writer lock and changed journal/WAL page records (not just headers), kill, recover, compare baseline and absence of the uncommitted inserted plan |
| Bad input is refused without repair/destruction | The five invalid-file cases above compare the full directory's filenames and bytes before and after the rejected open, including sidecars. Truncation retains only 37 bytes of an actual SQLite file; page damage changes the page-1 b-tree tag |
| New files have the supported format | `new_file_is_sqlite_in_the_current_format`: create through the adapter and independently read its SQLite `user_version`, requiring 2 and a passing integrity check |
| Read-only storage fails honestly | `read_only_storage_is_a_typed_failure_and_preserves_rows`: chmod both database/sidecars and directory, independently verify OS permission denial, require an open `ReadOnly` or a write `LedgerError::Failed`, compare bytes, restore permissions, reopen unchanged records |
| Two processes share one ledger safely | `two_processes_preserve_changes_to_different_steps`: both open before writing, first holds a transaction, second starts a write, release first, require both answers and both steps after SIGKILL. `two_processes_cannot_replace_the_same_operation_id`: two ready children compete for one ID, exactly one succeeds and one returns `AlreadyThere`; the winner's whole plan survives |
| Test machinery is trustworthy | `tools_sigkill_and_uncommitted_file_probe_work` (both rollback journal and WAL), `tools_committed_acknowledgement_precedes_sigkill`, `tools_permissions_are_real_and_restored`, `tools_bad_file_fixtures_are_actually_damaged`, `tools_child_exit_protocol_finishes_without_killing`, `tools_header_only_wal_is_not_an_uncommitted_page`: small raw SQLite fixtures test the harness, not a substitute ledger. The last case was observed red with the weaker header-only check, then green with page-record checking |
| The post-commit fault only loses one reply | `tools_lost_reply_is_one_shot_and_does_not_undo_a_commit`: two actual raw SQLite commits, the first reply errors and the second succeeds; independent readers see both committed values. This validates the fault helper, not the unbuilt adapter's invocation of it |

## Interface decisions for the implementer

`src/lib.rs` contains signatures and typed unbuilt errors only. `open` and
`open_with_probe` return `OpenError::NotBuilt`; every port method returns
`LedgerError::Failed` with an unbuilt reason. They perform no storage work.

- A new ledger has SQLite `PRAGMA user_version = 2`. Format 2 is format 1 and the
  table `shared_wishes`. A whole ledger in format 1 is brought to format 2 when it is
  opened, in one transaction, and keeps its rows. A missing path is
  created; an existing empty or truncated file is damaged. Valid SQLite files
  marked 0 and 3 have distinct `OldFormat` and `NewerFormat` open errors, with
  found/supported numbers. Check version before attempting migration or creating
  tables. Fixtures intentionally keep a witness table to catch replacement or
  destructive migration, without prescribing the ledger's table layout.
- Opening a recognized damaged file returns `OpenError::Damaged`. The existing
  port's `LedgerError::Damaged` remains the error for unreadable stored rows.
  Core's enum is unchanged; open errors belong to the adapter.
- `WriteProbe::uncommitted` is an explicit integration-test seam on the actual
  adapter connection, not a fake transaction. Invoke it only for mutating port
  calls, with the write transaction held, SQL executed, uncommitted dirty pages
  flushed, and commit not begun. `open_with_probe` uses the ordinary storage path.
  The fixture checks both the SQLite lock and physical sidecar changes, so a
  callback before SQL or after commit cannot satisfy it. Normal `open` has no probe.
- `WriteProbe::committed` runs only after successful SQLite COMMIT and before the
  mutating port call replies. Its result becomes the call's result. The test fault
  returns `LedgerError::Failed` once, then `Ok`; it must never roll back the committed
  write. Both probes stay off open/read paths. The failed-base-save test checks the
  actual returned error and independently observes the stored point before cleanup.
  This rejects a lost or rolled-back write; it does not establish exact internal
  callback timing if an implementation captures the error early and commits anyway.
- The tests allow read-only refusal either when opening or when saving. They do
  not require a separate read-only operating mode. Running as root is a preflight
  error rather than a silent permission-test pass.

The test dependencies are `rusqlite` 0.44 with bundled SQLite (the library named
in fleet research; MIT, SQLite public domain), `tempfile` for cleanup, and the
workspace's Tokio/Serde crates. They stay dev-dependencies; only `thiserror` is
added to the stub's normal dependencies.

SQLite references: [user_version](https://sqlite.org/pragma.html#pragma_user_version),
[file header and crash journals](https://sqlite.org/fileformat2.html), and
[rusqlite connection API](https://docs.rs/rusqlite/0.44.0/rusqlite/struct.Connection.html).

## Not proved here

- Actual adapter behavior remains unproved while it returns `NotBuilt`. Most
  acceptance tests stop at setup; the raw preflight validates their machinery.
  This is the requested red handoff, not a green implementation or CI claim.
- SIGKILL proves process-crash recovery, not sudden power loss or a drive lying
  about fsync. There is no physical-device failure injection.
- Read-only is the brief's chosen alternative to a full disk. ENOSPC is not
  injected, and no global disk is filled or privileged mount created.
- The contender signals immediately before its port call; this proves overlapping
  processes and a held first transaction, not the exact instant the contender
  reaches SQLite. No timing assumption establishes that instant.
- Full fleet cleanup, real virtax calls, and an end-user E2E journey belong to
  fleet/control. Here the external call is only a signal from a real runner step.
  There is no new pure decision logic that needs standalone unit tests.
- Physical files are checked for corruption. Corrupt serialized individual rows
  are not injected because the adapter's table/encoding schema does not yet exist.

## Base rows added after the owner's merge

`ledger-tests-2.md` completes the four deferred points. The adapter now has all
four typed unbuilt base methods. `Rows`, `rows`, `seed`, and `read` include two
release bases, so existing full-record crash/reopen/read-only comparisons also
protect them. Replacement fixtures change both the point and the application hash
so a partial row update cannot pass. Base insertion, replacement and removal have dedicated acknowledged
SIGKILL cases; replacement and removal have interrupted-write cases. All check
the exact list as well as key reads, with no base-list ordering assumption added.

The unchanged shared-suite invocation includes `two_releases_have_a_base_each`,
covering initially missing bases, two releases, restart and idempotent removal.
The new error-after-save case covers cleanup and replacement after an ambiguous
answer. No core, testkit or contract changes are part of this test handoff.
