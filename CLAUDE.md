# Wishtree: apps that become yours

One app, as many versions as people need, and every version still gets the updates. Built on virtax for its
holiday hackathon. [SPEC.md](SPEC.md) says what we build and why. This file says how we work.

## Event
- Submission deadline: 2 January 2027, 23:59 CET.
- Pixelfed cutoff: 27 December 2026. If no wish works on it by then, we show the class app only.
- The entry needs a public repo, a README and a video of at most 3 minutes. It must run on virtax.
- Judged on engineering: what it does with virtax, how hard the problem is, how well it is built.
- The three tests in SPEC.md "First tests" come first. Until they are answered, build only parts we need whatever
  they say (docs/ROADMAP.md, waves 0 and 1).

## Golden paths (each gets an end-to-end test)
1. A user makes a wish, tries it on a fork, accepts it, and is routed to their version. Others stay on the main app.
2. The app is updated: each wish is carried over or rebuilt on a fork and checked. The user is switched only if
   every check passes. Otherwise they stay on their old version if it is safe with the new data, or go back to
   the main app, while their version is rebuilt.
3. A hostile version asks for another user's data and is refused.

A feature that serves none of these needs the owner's OK.

## Code
- Our code (router, controller, data service) is Rust, on tokio, with the official `virtax` crate. It needs
  Rust 1.100 or later. Pin the crate to the version the cluster runs. The guest apps keep their own language.
- virtax, the LLM, the clock and storage each sit behind a trait with one real and one fake implementation. The
  decisions (routing, switching, wish checks) are plain code that calls no SDK directly.
- Failures are typed results. Never return an empty list, 0 or `None` for one. No `unwrap` on input, network or
  guest data.
- Every machine, point and disk we create has an owner and gets cleaned up, also after a crash or a cancel.
- A new feature adds its own files. Shared files have one owner at a time: the integrator (docs/WORK_PACKAGES.md).

## Trust
- The guest is hostile: it runs AI-written code. What it reports is a claim, so checks run outside it.
- The data service identifies the VM through virtax and the person through the router's signed, short-lived pass.
  It checks both on every request, and refuses when either is missing.
- No secrets inside a version's VM. Outgoing traffic is blocked by default.

## LLM
- One client, with a timeout, retries only on 429/503, a reply cache (input + prompt version + model + params),
  a cost ledger and a spend cap. A cut-off reply counts as a failure.
- The LLM proposes and the code decides: a wish goes live only after its check passes and the user says yes.
- A prompt change starts with the failing case.
- No secrets or personal data in prompts.

## Tests
- Offline: decisions and golden paths on the fakes. They need no keys and no virtax, and run on every PR.
- Live: anything about isolation, forks, hibernation, timing or memory runs on real virtax. A fake cannot prove
  these. Keep live tests separate and say when they were last run.
- Every bug fix starts with a test that fails without the fix.
- Every safety rule has a test that fails when the rule is switched off.
- No sleeps or wall-clock timing. No tests that only restate the code.
- Report exactly what ran: "ran `<cmd>`: N passed". Without a live run, say "done offline".

## Numbers
- Every published number comes with its command, hardware, virtax version, run count, spread and baseline. Keep
  the raw output.
- Targets and estimates are labelled as such. Results that go against us are published too.

## Commands
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. The PR that adds the first
  Rust code also adds CI that runs all three.
- Run heavy jobs one at a time: `systemd-run --user --scope -p MemoryMax=8G nice -n 15 <cmd>`.

## Working together
- One short-lived branch and one worktree per worker, small PRs, no stacked PRs.
- Merge one PR at a time, after updating its branch and seeing CI green. A red main stops all merges.
- CI is never switched off. If it gets slow, making it fast is the next task.
- In the last day, merge only fixes.

## Before the repo goes public
- Git history is public too: never commit secrets, private project names or personal details.
- Publish our Pixelfed changes under its AGPL licence. Don't use Instagram's name or logo as ours.

## Docs
- docs/ROADMAP.md: dates and gates. docs/WORK_PACKAGES.md: who may change what. Read your package before you start.
- docs/ARCHITECTURE.md, docs/ENGINEERING.md, docs/specs/: how it is built.
- Current state and owners: kept outside the repo since it is public. Ask the integrator, and never commit them.
- docs/KNOWN.md: known limits, stated plainly. The README and the video are written from it.
