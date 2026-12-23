> Research result for [spec 06](../specs/06-sharing.md), December 2026. Ideas only, no copied code. What we decided is in the spec. It can differ from this text.

# R-6. Sharing: equal wishes, approval, the shared VM, extras

Research done 2026-12-23. Nothing here was run by us. Repo facts are from the GitHub and crates.io APIs on that day.

## 1. The answer

Decide "these wishes are alike" with a cross-run table (every candidate version against every frozen check, plus the data operations each one makes), and treat the result as evidence for the owner, not as proof: a full pass both ways is rare when checks name the markup their own wish added. Bind approval to one SHA-256 over the build's inputs, never carry it to another hash, and make the approve click a compare-and-swap on the hash the owner was shown. In the shared VM, keep PHP in its one-process-per-request mode with nothing writable that outlives a request, prove it with a marker test that runs two people on the same machine, and give extras a family ID that survives rebuilds and is copied, not moved, when a person joins a shared version.

## 2. Best options

| Option | What it does | Licence | Alive | Fit |
|---|---|---|---|---|
| [xTestCluster](https://arxiv.org/abs/2207.11082) (paper, sec. 1 read) | Runs every test on every candidate patch ("cross test-case execution") and groups patches that fail the same tests. Halved the patches to review (median, 902 Java patches) | Paper | 2022, method still cited | **Idea yes.** Our tests are the frozen checks of R-4. No code to take |
| [Gerrit labels](https://gerrit-review.googlesource.com/Documentation/config-labels.html) | A vote belongs to one patch set. A copy rule decides if it moves to the next (same tree and diff, trivial rebase, ...). Votes not copied are "outdated" and the voter is asked again. `user=non_uploader` stops self-approval | Apache-2.0 | 1.2k stars (mirror), pushed today | **Idea yes.** We take the strictest rule: nothing is copied |
| [Cloudflare Workers security model](https://developers.cloudflare.com/workers/reference/security-model/) | Many tenants in one process: no file system, no shared state by API design, tenants grouped by trust level, suspicious code moved to its own process, runtime restarted on a schedule (daily is their example). Says Spectre has no full fix | Docs | Current | **Idea yes:** take away the places where data can stay, group by trust, restart |

Also read: [Lambda tenant isolation](https://docs.aws.amazon.com/lambda/latest/dg/tenant-isolation.html) (an environment is never reused across tenants: our private fork), [Groundhog](https://arxiv.org/abs/2205.11458) (restore the process to a clean snapshot after every request; intro read), [Cambria](https://www.inkandswitch.com/cambria/) (MIT, last push 2024-06, experimental: data moves between formats through small declared steps), [SLSA verification](https://slsa.dev/spec/v1.0/verifying-artifacts) (an attestation counts only for the artifact whose digest it names), [CodeT](https://arxiv.org/abs/2207.10397) (groups programs by which generated tests they pass; abstract only).

## 3. The best known approach, and how far we follow it

**Equal changes.** Nobody proves two patches equal. Practice is to run tests across candidates and group by result (xTestCluster, CodeT), and R-4 already cites that 29.6% of test-passing patches still behave differently from the reference. Follow fully, it reuses the R-4 runner, but word it as "passes the same checks", never "is the same".

**Approval.** Code review tools tie a vote to a revision and differ in what they forgive. Gerrit copies votes over a trivial rebase by default. GitHub's stale-review dismissal is optional, and it counted approvals against the person who opened the request, so a reviewer could push new code and approve it himself ([Legit Security](https://www.legitsecurity.com/blog/bypassing-github-required-reviewers-to-submit-malicious-code)); the fix was "the last push must be approved by someone else". GitHub's merge call takes the expected head hash and answers 409 if it moved ([API](https://docs.github.com/en/rest/pulls/pulls#merge-a-pull-request)). Follow all three ideas. Signing (cosign, in-toto) is not needed: one database is the only place that decides.

**One VM, many people.** The real leaks came from reviewed code, not attacks: ChatGPT showed users other people's chat titles and billing data through a shared connection pool ([OpenAI](https://openai.com/index/march-20-chatgpt-outage/)). Long-lived PHP workers keep statics and singletons between requests ([Laravel Octane](https://laravel.com/docs/12.x/octane) warns and restarts workers after 500 requests), and persistent database connections keep locks, transactions and settings ([PHP manual](https://www.php.net/manual/en/features.persistent-connections.php)). The strong answers are "never reuse" (Lambda) and "reset after each request" (Groundhog). The virtax Rust SDK has no call to rewind a running machine (searched `sdk/rust/src`), so reset stays under "later" in SPEC. We follow Cloudflare's line.

**Records across formats.** Cambria is the state of the art and reports that some conversions cannot be reversed. We take one idea only: a conversion is declared data, never code.

## 4. Our version, step by step

**Matching (`sharing`, pure code over stored results).**
1. The owner picks candidates by hand. Each candidate has a frozen check (R-4).
2. Run every version against every check, twice, each on a fresh fork and a fresh test database. Store the result per expectation.
3. For the same scenes, take the list of data operations from the data service's log (the recorder of 05), with the extras keys and the shape of each value.
4. Verdict per pair: **same** (all expectations pass both ways and the operations match), **covered** (one version passes everyone's checks: it is the candidate), **different**. For "different" the owner may ask the wish builder for one version that must pass all frozen checks unchanged.
5. The owner sees the table. Each person still tries the candidate before moving, and their "yes" replaces their check with the shared one.

**Build hash and approval.**
1. `build_hash` = SHA-256 over length-prefixed fields: format number, the parent's build hash (for the base: release ID and the image digest virtax resolved, `cluster.proto` `Resolved.digest`), the result file hashes sorted by path (R-4 step 5), the stored bytes of the check, and the guest runtime profile below. Use [`sha2`](https://crates.io/crates/sha2) (MIT or Apache-2.0, 0.11.3 on 2026-11-30).
2. The clean point is not hashed. Our table records which build hash a point was made from. A virtax label is not evidence: labels can be changed (`sdk/rust/src/point.rs:228`).
3. `approvals`: build hash, owner, time, hash of the factory report, state. The approve request carries the hash the page showed. If it is not the version's current hash, refuse.
4. Refused as approver: anyone whose wish or "yes" went into the build, and anything that is not a signed-in owner on `manage.<host>`.
5. A shared machine may start only from a point whose build hash has an active approval. Taking approval back raises the epoch of everyone on it (R-2 access row), so each person's next request goes to a private fork of the same build.
6. After a rebuild the hash differs and nothing is copied. The page shows "the code change is identical to the one you approved on <date>" or the difference, so approving again is one click.

**Shared VM profile (part of the image, so part of the hash).** PHP-FPM, no worker mode, no APCu, no persistent connections, no sessions in the VM (the pass names the person), app user is not root, file system read-only for that user, including `/tmp`. Replace the machine daily and after a fixed number of requests.

**Marker test (factory, from outside).** Give test user A random markers in every field. On **one** machine run A's scenes, then B's, then both interleaved. Fail if a marker of A appears in any answer to B or in any data operation made for B. A planted fault "keep the last page in a file" must make it fail. The factory also lists, by plain text search, every `static`, `global`, file write, `apcu_`, `shmop_`, `session_`, socket call and `eval` in the change, as notes for the owner.

**Extras.**
1. `versions.family`: made with the first build of a wish and kept across rebuilds. A shared version has its own family. Path `/v1/extras/{family}/{key}`; the data service allows the families of the pass's version and its parent.
2. Same format = same keys and value shapes in step 3 of matching. It is observed outside the guest, not declared by it.
3. On "yes", in the same transaction: copy the person's records from the old family to the shared family. Keep the old ones until the private version is retired.
4. Different format: only a declared key rename is supported now. Otherwise the person is told "you start empty here, your old records stay with your old version" before "yes".
5. Leaving a shared version by revocation or rebuild keeps the family, so nothing is lost.

## 5. Changes to the spec

- **06 table, rows 2 and 3:** replace with steps 1 to 5 of matching. Cross-passing is evidence shown to the owner; "covered" is enough to propose a candidate.
- **06 "What approval means":** define `build_hash` as above; add the compare-and-swap, "nothing is copied", and the identical-change notice. "Image" means the resolved digest plus the runtime profile.
- **06 "The shared VM":** add the profile and "replace after N requests". Restate the risk: during Alice's request the code may read all Alice may read; the pass cannot stop it being kept, only the profile and the marker test make that hard.
- **06 "Building on top" and 02 "Extras":** records belong to a family and a person; copy on join; the rename rule. This answers review finding 8 (a) and (b). For 8 (c), 05 compares extras operations on the real person's records in the copy.
- **06 "Done when", add:** approving a hash that is no longer current is refused; a matched person cannot approve; the marker test fails with the planted fault; records written before joining are readable after it and after revocation.
- **ARCHITECTURE tables:** `versions` gets `family` and `build_hash`; new `approvals`; `extras` key becomes family, person, key. Allow `sha2` in `core`.
- **04 prompt (R-4):** prefer `expect_text` and `expect_record` over selectors the wish itself invents, so checks can pass on another build.
- **W1-15 pilot:** build each of the ten wishes twice and publish how often the two builds pass each other's check.
- **KNOWN.md:** equal checks are not equal code; shared hardware timing is not covered; no reset between people.

## 6. Traps others ran into

- A check that names its own new element fails on every other build of the same wish. Expect few "same" verdicts until the pilot says otherwise.
- Approval counted against the wrong person (GitHub), or copied over a "trivial" rebase whose parent changed (Gerrit's default).
- Hashing re-serialised JSON: two encoders give two hashes. Hash the stored bytes, and prefix every field with its length.
- Shared pools and caches leak without any attacker (ChatGPT). A cache keyed without the person is the usual cause.
- A hostile build can behave well under test and differently later. The marker test lowers the risk and proves nothing about code paths it did not reach.
- Moving records instead of copying them makes the way back lossy (review finding 8).
- Cambria's authors found no clean rule for lossy conversions. Do not try: refuse and tell the person.
