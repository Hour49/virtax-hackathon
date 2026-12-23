> Research result for [spec 02](../specs/02-data-service.md), December 2026. Ideas only, no copied code. What we decided is in the spec. It can differ from this text.

# R-2: data service (spec 02)

Marks: **[ran]** = tested today in a throwaway Postgres 16.16 container (a desktop, 2 CPUs, 512 MB). **[source]** = read in the linked page or code. **[ours]** = our design, not proven elsewhere. Nothing ran on virtax.

## 1. Answer

Keep the design: the machine proves itself through `WhoIs`, the person through a short signed pass, and both are checked on every call, as in Google's [BeyondProd](https://docs.cloud.google.com/docs/security/beyondprod). Put the person's current version **and** an optional trial version in one database row with one rising counter, and check that row, the pause and the repeat record in the same transaction as the save. Identify a save by (person, action, step), not by page request, so one page can save several times and a double click still counts once.

## 2. Best options

| Option | What it does | Licence, activity | Fits? |
|---|---|---|---|
| [Transaction Tokens](https://datatracker.ietf.org/doc/draft-ietf-oauth-transaction-tokens/) (IETF draft 11, July 2026) | A signed token for one transaction: who, what, which request; lasts minutes or less | Open draft, not yet an RFC | **Yes, the idea.** It says the token must not prove which workload calls and does not stop replay. `WhoIs` and the machine field fill that gap |
| [Biscuit](https://github.com/eclipse-biscuit/biscuit-rust) | A signed token that any holder can narrow further; rules in a logic language | Apache-2.0, 7.1.0 on 22 Dec 2026, 23 open issues and PRs | No. It is a [bearer token](https://doc.biscuitsec.org/getting-started/introduction), and nobody in our chain needs to narrow it |
| Rules in the database: [row-level security](https://www.postgresql.org/docs/current/ddl-rowsecurity.html), as used with [PostgREST](https://github.com/PostgREST/postgrest) | Postgres filters rows by the current user | PostgREST: MIT, v16.8 on 10 Dec 2026 | Not now. Owners and superusers bypass it, and the docs show a race with stale rights. Possible second wall later |

[Cedar](https://github.com/cedar-policy/cedar) (Apache-2.0, 4.16.0, 16 Dec 2026) is the best rule library in Rust, but the app must [load all the data for it](https://docs.cedarpolicy.com/overview/terminology.html), and partial evaluation, which lists would need, is [marked experimental](https://github.com/cedar-policy/cedar/blob/main/cedar-policy/Cargo.toml). For about six operations, use plain Rust functions and rules in the query's `WHERE`.

## 3. State of the art, and how far we go

- **Identity:** workload identity plus a user ticket (BeyondProd). We do all of it, without mTLS, because virtax supplies the machine's identity.
- **Old writers:** a rising number that the *storage* checks ([fencing token](https://martin.kleppmann.com/2016/02/08/how-to-do-distributed-locking.html)). We do all of it.
- **Repeats:** Olive and [Beldi](https://arxiv.org/abs/2010.06706) (sections 3.1 to 5) give each run an ID and each outside operation a step number, and store the result atomically with the write. We take that, but not their log of reads. Our price: if a repeat takes another path, we refuse it instead of replaying it.

## 4. How ours should work

**The access row [ours].** `person, version, epoch, trial_version, trial_epoch, trial_until, last_epoch`. Everyone has one, also people on the main app.

| Event | One transaction on that row |
|---|---|
| Start a trial | Raise `last_epoch`; fill the trial fields with it. The current version keeps working |
| Yes | Raise `last_epoch`; the trial version becomes current with it; clear the trial fields |
| No, or time is up | Clear the trial fields. `last_epoch` never goes down, so an old trial pass can never fit a later trial |

Decision line 5 becomes: *version and epoch match the current pair, or the unexpired trial pair.* Add a check that is missing today: *the VM's version in the ledger is the version in the pass.* Lines 1, 3 and 4 still tie a trial to its own fork.

**What a trial may do (owner decides).** Proposal: read the person's real data, save extras of the *new* wish only, and refuse other saves with a clear notice. "No" then deletes that wish's extras, and nothing else has changed. The alternative is real saves that stay after a "no".

**The pass.** The router signs it when it forwards the page, not when the request arrives, because a held request would otherwise expire. Signer and checker are the same process, so a MAC is enough: a random key made at start and kept in memory. `control` also keeps the list of page requests still open, and **a pass dies when its page is finished** [ours]. The 60 seconds are only the backstop.

**Naming a save.**
1. The page's form carries a random form ID in its address. The router computes `action` = hash(form ID, method, path, body) and puts it in the pass. Without a form ID the action is random, and a double click is not caught.
2. The app's small data client numbers its saves 1, 2, 3 within the page request and repeats the same number when it retries.
3. The key is (person, action, step). With it we store a fingerprint (operation, contract version, body) and the result.

The body is in the hash because someone may go back, edit and send the same form again: that is a new action. A false ID only affects that person's own saves.

**The save transaction** (Read Committed, each step its own statement):
1. Take the shared advisory lock, then read the `gate` row: open, and the right release? The pause takes the exclusive lock and closes the gate, so it waits for running saves by itself and **survives a crash**.
2. Read the person's access row `FOR SHARE`; the version and epoch must fit.
3. Check the rule. Lock any row it depends on `FOR SHARE`, or put it in the write's `WHERE`.
4. Insert the key, doing nothing if it exists. If it exists: same fingerprint, return the stored result; different, refuse.
5. Write, store the result, commit.

**[ran]** A stale save that waited behind a switch was refused; a switch waited for a save already running. With a plain read instead of `FOR SHARE`, the stale save got in. 25,648 transactions from 16 clients with repeated keys gave 5,996 saves, none doubled. A changed operation under the same key was refused.

**Libraries:** [`hmac`](https://docs.rs/hmac/latest/hmac/) 0.13 with `sha2` (MIT or Apache-2.0; compare with `verify_slice`) and `tokio-postgres` 0.7.19 (MIT or Apache-2.0).

## 5. Changes to spec, contracts and packages

1. **02, pass:** replace `request` with `action`; add `release`. State that the pass ends with its page request.
2. **02, decision:** the trial pair in line 5; the VM's version must match the pass; gate and release checked in the save transaction. A repeat is answered only after all access checks.
3. **ARCHITECTURE, tables:** `current_version` becomes `access` as above; `applied_requests` key is (person, action, step) plus fingerprint; new one-row `gate` (open, release).
4. **03:** hold requests during the switch and sign afterwards; compute `action`.
5. **04:** "yes" is one transaction on the access row; "no" removes the trial fields and the new wish's extras. Clear those extras before each new try.
6. **05, switch:** the committed `gate` row is the pause, closed *before* the point is taken, so a database started from that point is closed too. No trial may start or be accepted while it is closed. Test worlds open their own gate and set their test users' access rows.
7. **Extras path:** `/v1/extras/{wish}/{key}`, refused if the wish is not in the pass's version. IDs that survive merging belong to R-6.
8. **W0-3:** the `Save` format needs `step`; app forms need the form ID. **W0-4:** the `LiveStore` port needs one `save` call that does steps 1 to 5. **W1-6** tests it on real Postgres; a fake cannot prove locking.

## 6. Traps

- **Row locks starve the pause [ran].** With `FOR SHARE` on the gate row and 16 busy clients, closing it failed within 10 s in 5 of 6 tries and took 4.1 s in the sixth. With the advisory lock, getting the lock took 2.2 to 6.4 ms in 6 tries. ([Postgres's notes](https://github.com/postgres/postgres/blob/master/src/backend/access/heap/README.tuplock) describe the danger.) An earlier run also took 10.2 s despite `lock_timeout` 5 s, so use `statement_timeout`.
- **One statement, one snapshot.** Reading the gate in the same statement that takes the lock, or under Repeatable Read, can use an [old view](https://www.postgresql.org/docs/current/transaction-iso.html).
- **Same key, other content** must fail and never return the old result ([IETF draft](https://datatracker.ietf.org/doc/draft-ietf-httpapi-idempotency-key-header/), [Brandur](https://brandur.org/idempotency-keys)).
- **Deleting old keys** too early allows a repeat. Keep them 24 hours (starting value).
- **`WhoIs` answers for an address, not for a connection.** Ask on every request, as virtax's own example does (`plugins/try/src/bin/try-host-service.rs`), and close after each answer. It returns the first machine with that address and does not look at whether it runs (virtax source, `worker/bin/src/real.rs`) (`placed_at`), so our ledger must check that.
- **Trial expiry** uses `control`'s clock, passed in as a value. The clock of a database VM started from a point may be behind (not checked).

**Not checked:** `WhoIs` and doorman-to-`control` live; Postgres locks after a virtax point is restored; the form ID in a real browser; speed through the whole chain. The Postgres numbers are not for publishing.
