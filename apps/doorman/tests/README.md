# Doorman acceptance contract (W1-4)

**These tests were written before the code, and this text is from that day.** The code is there now. Where the text says "not built", it means that day.

This is the tests-first handoff. `src/lib.rs` exposes only the server boundary,
configuration, limits and worker Identity adapter. Serving and lookups deliberately
return "not built yet". The acceptance cases must turn green in the builder's
change; do not ignore them or weaken their assertions. The `harness::` cases must
already pass. No production proxy, pass verifier or control endpoint is supplied.

## Traceability

Every "Done when" line of work package W1-4:

| Requirement | Test / level |
| --- | --- |
| Remove a fork, reuse its address, refuse its first pass | `identity::two_connections_same_address_make_four_fresh_lookups` verifies the new ID is forwarded (local sockets); **L2** below must replay an actual pass through real control/access (live integration). This crate does not claim to verify a pass. |
| Tell two forks apart on real virtax, including address reuse | **L1**, **L2** (live); `worker::worker_never_caches_an_address_across_calls` and the four-lookups case cover only the adapter/proxy contract offline. |
| Drop caller identity headers | `wire::identity_and_hop_headers_are_replaced_without_losing_app_headers`, `identity::socket_peer_not_forwarded_headers_is_looked_up` (raw TCP). |
| No WhoIs answer means never passed on: 403 if the worker says no or fails, 504 without a body if it is too late | `identity::first_lookup_failure_refuses_without_contacting_control`, `second_lookup_failure_refuses_without_contacting_control`, `acceptance_lookup_has_a_deadline`, `dispatch_lookup_has_a_deadline` (raw TCP + controlled Identity); all `worker::` failure cases (Unix socket gRPC). |
| Ask at acceptance and immediately before dispatch; reject changes and half-header reuse | `identity::acceptance_lookup_precedes_even_the_first_header`, `different_second_identity_refuses_without_contacting_control`, `removed_machine_with_half_headers_cannot_become_its_replacement`, `dispatch_lookup_waits_for_the_complete_body` (barriers + TCP); **L3** proves the platform part live. |
| CI green; say what ran, did not run, and new limits | Required verification commands below and worker report. **Not satisfied by this intentionally red handoff.** Builder must run the same commands green; integrator records live limits. |

Every line of spec 02, "The two parts":

| Spec statement | Test / level |
| --- | --- |
| Runs as a virtax host service at one fixed address reachable by every VM | **L1** (live host-service deployment and routing). Local tests bind ephemeral loopback ports. |
| 1. Accept request; take address from connection, never header | `identity::acceptance_lookup_precedes_even_the_first_header`, `socket_peer_not_forwarded_headers_is_looked_up` (raw TCP, distinct 127.0.0.2 peer). |
| 2. Ask worker WhoIs | `worker::worker_uses_pinned_rpc_path_and_the_supplied_address` (real Unix socket, HTTP/2, official 0.1.19 messages). |
| 2. No answer means refuse | Both lookup failure/deadline pairs above; `worker::worker_stalled_reply_has_a_deadline`, missing socket, disconnect, gRPC status, bad HTTP/protobuf/ID cases. |
| 2. Never retain answer for next connection because addresses are reused | `identity::two_connections_same_address_make_four_fresh_lookups`, `worker::worker_never_caches_an_address_across_calls` (offline); **L2** (live). |
| 2. Ask twice: at acceptance and before forwarding; reject different answers | Acceptance-order, different-ID and full-body barrier tests above; no control connection is allowed while either identity result is pending. |
| 2. Half request from removed fork must not be attributed to replacement | `identity::removed_machine_with_half_headers_cannot_become_its_replacement` (exact order chosen by test); **L3** (live). |
| 2. Pass also names its machine: second lock | **L2** with real control/access (live); W1-5/W1-12 own the offline pass-binding integration. The doorman passes `x-app-pass` unchanged. |
| 3. Remove claimed identity, add VM ID, forward locally with shared key | Main mixed-header case + `wire::mixed_case_app_headers_are_preserved_exactly_once` (raw TCP). Backend validates exactly one `x-doorman-key` and records exactly one `x-vm-id`. |
| No other logic; rarely changes | Minimal public boundary plus existing `yours-layers::tests::this_workspace_follows_the_table` (architecture). No database, person, pass or permission logic belongs here. |
| Confirm host service can connect locally to control | **L1** (live). Local socket test shows the proxy contract, not virtax network reachability. |
| Access lives in control and decides | `failures::control_refusal_is_preserved_and_not_retried` passes real HTTP refusal statuses through unchanged (offline stand-in); actual access and missing-key behavior are W1-5/W1-12 integration obligations, **L4**. |

## Additional fixed and hostile-byte cases

- **Header contract:** remove every case and duplicate of `x-vm-id` and
  `x-doorman-key`; `forwarded`, every `x-forwarded-*`, `via`; hop-by-hop fields
  and connection-nominated fields. Trusted identity/key are inserted after that.
  The proxy may generate its own `Connection: close`.
- `x-app-pass`, `x-app-form-id`, `x-app-step` are preserved exactly once, with
  mixed-case names tested. Duplicate pass, form or step is refused even when the
  values match. A `Connection` token naming an app header is refused: stripping
  would lose a required app field, while forwarding would retain a hop field.
- `wire::*content_lengths*`, `chunked_and_content_length_are_refused`: ambiguous
  framing is refused before control is contacted, including equal duplicate
  lengths. `pipelined_second_save_never_reaches_control`: the first valid request
  gets one answer; the connection closes and the second request never dispatches.
- Header bytes, declared/streamed body bytes and complete response bytes are
  bounded. At-limit body and valid chunked-body controls prohibit a blanket reject
  implementation. Valid chunked bodies are decoded and forwarded with unambiguous
  framing; the guest's transfer-encoding is not forwarded.
- `failures::incomplete_*`, `chunked_body_without_terminator_expires_while_others_work`:
  slow input expires without contacting control; another address completes while
  the clock is still frozen. `silent_connections_are_bounded_and_do_not_starve_another_address`
  checks per-address admission, deadlines, and release of capacity after timeout.
- `failures::control_*`: down, slow headers, slow body, disconnect after save,
  truncated/oversized response, and HTTP refusals. Whole response must be known
  before exposing a success status. There is one upstream attempt; no save retry.
- `failures::logs_never_contain_keys_passes_headers_paths_bodies_or_worker_errors`:
  capture tracing at TRACE, prove a safe diagnostic exists, and reject fixture
  secrets and private payloads. Covers the library's tracing output, **not binary
  stdout/stderr**; the future CLI must also avoid printing request/error contents.
- `worker::*` uses the real production adapter against a small HTTP/2 server on a
  Unix socket. It checks all nonzero gRPC statuses, socket loss, stream loss,
  timeout, malformed/oversized/truncated/compressed/duplicate protobuf envelopes,
  empty/invalid IDs, missing gRPC status, bad content type and bad HTTP status.
  The transport handshake has its own stalled-peer case; a nonsocket path and
  recovery after an unavailable response are also covered.
  Each negative case first performs a successful lookup, so an always-error
  client or stale-answer cache cannot pass. NotFound maps to Nobody; other
  failures map to NoAnswer. The live test must confirm real NoSuchCaller status.

The limits in tests are **test settings**, not published production limits:
4 KiB headers, 1 KiB request body, 4 KiB response, 2 connections/address,
16 overall, 3 seconds per configured deadline. Production configuration must
respect the class-app contract (1 MiB raw input and 5 MiB response maximum).
No live performance, global-load fairness or production sizing is claimed.

## How the tests stay honest

The server takes a bound `TcpListener`; it derives the peer itself. The test only
replaces the external Identity port and the upstream control server. Requests are
literal bytes sent over real loopback TCP; WhoIs uses a real Unix socket.

One-shot reply barriers choose the order of the two lookups. A half-header/body
case supplies the old identity, withholds bytes, changes the scripted owner,
then completes the input and supplies the replacement identity. No sleep picks
an interleaving. Each async test starts Tokio paused. `drive` polls with scheduler
yields while real I/O progresses, preventing Tokio's automatic time jumps;
only explicit `advance` calls move deadlines. Its finite poll budget catches a
hung implementation and is not a wall-clock assertion. Futures and listeners
are test-owned; dropping a fixture aborts its server and child tasks. Socket
filenames use process/counter identity, never wall-clock time, and are removed.

`harness::` checks the tools independently:

- The barrier actually blocks and records the exact address.
- The backend sees deliberately unfiltered spoof headers, duplicate save headers,
  request bodies and two saves on one connection. It counts connections separately
  from complete requests; a rejected request must leave both at zero.
- The stand-in control refuses absent, wrong and duplicate keys. **This is a test
  tool check, not proof that the real control endpoint refuses them.**
- Official pinned `HostedClient` decodes the stand-in's good gRPC reply and its
  status errors, and rejects its deliberately broken frame.
- The handshake-stall peer accepts bytes without answering, and the truncated
  control peer closes after a success header with an incomplete body.
- The refusal oracle rejects success (even empty/truncated success) and garbage.
- The logging sink detects an intentional secret leak.
- Local socket work leaves the paused clock unchanged.

Removing the production header filter should fail the mixed-header test; removing
one lookup or caching should fail the barriers/counts; bypassing the identity
comparison should reach control and fail the zero-count assertion. Disabling
framing/body/admission/deadline checks should fail their byte or progress cases;
retrying or streaming an early upstream success should fail the save cases.
The builder must run these switch-off checks against the implementation. This
handoff has no working production rules to mutate; harness bypass checks are
not presented as production mutation proof.

## Live tests for the booked virtax operator (not run)

Use the cluster's pinned version (currently 0.1.19), label all resources with one
operation owner, clean them on success/error/cancel, and record exact commands,
version and raw outcomes. No live time is booked by this worker.

- **L1 — two forks and local control:** deploy the built host service at the fixed
  service address. From two forks of one point, send uniquely labelled requests
  with spoof identity/forwarding headers. Record which fork initiated each request
  outside its claims, both WhoIs answers, and what local control receives. Both
  forks must be correctly identified and reach loopback control with the key;
  spoof fields must be absent. Count started, completed, refused and still-open
  calls separately, including calls inherited from a captured point. Also run
  the existing testkit Identity suite against a real platform setup.
- **L2 — reused address and pass replay:** get a real pass for fork A. Remove A,
  create B on A's confirmed address, with no lookup in between (also repeat with
  a lookup in between). Replay A's still-live pass from B: real control returns
  403 and no data/save occurs. A fresh authorized B pass works. Both doorman
  lookups must name B; no stale A identity is ever forwarded. Repeat with two
  concurrent forks, after sleep/wake, and natural address reuse.
- **L3 — half headers and replacement:** accept a connection from A and confirm
  the first lookup has completed. Hold it after half its headers using a barrier,
  remove A, create B on the same address, then release the remaining bytes if
  virtax preserves the socket. Either the socket is terminated by the platform,
  or the second lookup fails/changes and the doorman refuses; control sees no
  connection/request. A fresh B connection is a positive control. Report if the
  platform prevents continuation: it is not proof of the proxy's comparison.
  If B was too late in all three tries because the computer is slow, the script says
  `NOT TESTED` and fails. `tests/test_live.py` tries that on stand-ins, together with
  a doorman that hangs and one that does not compare its two answers.
- **L4 — control boundary and worker outage:** directly call real control's local
  data endpoint with absent, incorrect and duplicate doorman keys: require 403
  and no data/save. Through the doorman, valid authorized traffic succeeds.
  Make the worker's WhoIs unavailable during first and second lookups: refuse
  (504 if it only never answers),
  with no control traffic; restore it and demonstrate recovery. Confirm actual
  NoSuchCaller encoding, peer-address ownership and resistance to guest source
  address spoofing. Do not equate scripted sockets with these platform proofs.

G1 in `spikes/live/README.md` is useful prior evidence for a throwaway service;
it is not a live run of this new implementation. The actual control checks are
outside this worker's permitted paths and remain explicit integration work.

## Verification

Use `ulimit -v 8388608`, `nice -n 15`, two Cargo jobs and two test threads.
Heavy builds run one at a time. An optional temporary target directory keeps build
outputs outside the worktree. There are no paid calls, sleeps or real-time test
deadlines. Warm test runs should be well below one minute.

```sh
ulimit -v 8388608
export CARGO_TARGET_DIR=/tmp/vx-doorman-tests-target
export CARGO_BUILD_JOBS=2
export RUST_TEST_THREADS=2
nice -n 15 cargo fmt --check
nice -n 15 cargo clippy --all-targets --locked -j 2 -- -D warnings
nice -n 15 cargo test --locked -j 2
# Cargo stops at a failing target: show every old target independently as well.
nice -n 15 cargo test --locked -j 2 --workspace --exclude doorman
nice -n 15 cargo test --locked -j 2 -p doorman --test contract harness::
```

Expected at this stage: formatting/lints/old tests/harness green; every acceptance
case red with either `ServeError::NotBuiltYet` or the explicit WhoIs success
assertion reporting `WhoIs client is not built yet`. Compile errors, exhausted
poll budgets and observer panics are **not** acceptable red results.
