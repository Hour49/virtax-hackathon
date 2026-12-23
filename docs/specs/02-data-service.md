# 02. Data service: doorman, passes and permissions

**Job:** be the only way to the data, and give each caller only what its person may see.
**Code:** `apps/doorman`, `crates/access`, `crates/adapters/postgres`. **Needs:** 01 for the machine table.

## The two parts

**Doorman** runs as a virtax host service, at one fixed address that every VM can reach.

1. It accepts a request and takes the caller's address from the connection itself, never from a header.
2. It asks the worker `WhoIs`. No answer means refused. The answer is never kept for the next connection, because addresses are used again.
3. It removes any identity headers the caller sent, adds the VM's ID, and forwards the request to `control` on the server's local address with a shared key.

It has no other logic, so it rarely changes. **To confirm live:** that a host service can open a local connection to `control`. virtax documents it as [a normal process on the worker](https://docs.virtax.dev/setup/services).

**Access** lives in `control` and decides.

## The pass

The router signs it for every request. The private key never leaves `control`.

| Field | Meaning |
|---|---|
| person, version, epoch | Who, on what, as of when |
| machine | The only VM that may use it |
| request | An ID, so a repeated save is applied once |
| expires | 60 seconds after signing (starting value) |

## The decision

Every line must hold, in this order. The first that fails ends the request, and its name goes into the log.

1. The VM is in the ledger, and it is running, not retiring.
2. The pass has a valid signature and has not expired.
3. The pass names this VM.
4. In a private fork, the person is the one the fork belongs to.
5. The version and epoch match the person's current ones. **For a save, this is checked in the same database transaction.**
6. The operation is one the app is allowed to use.
7. The app's own rules allow it for this person.

The VM only ever learns "refused", never why.

## Operations, not SQL

Each app brings a **data contract**: a list of typed operations and the rules on them. For the class app, for example:

| Operation | Rule |
|---|---|
| `GET /v1/me` | The person themself |
| `GET /v1/assignments` | Classes the person belongs to |
| `GET /v1/submissions` | A pupil sees their own, a teacher their class's, a parent their child's |
| `POST /v1/submissions` | Pupils, for themselves |
| `GET`, `POST /v1/messages` | The person is a sender or a receiver |
| `GET`, `PUT`, `DELETE /v1/extras/{key}` | See below |

**Contracts have versions.** When an update changes the data format, the contract gets a `v2`, and `v1` is kept for old versions if it can still be answered correctly. Rules belong to the data, not to the contract's version. A new privacy rule therefore also protects against old code.

## Extras: small new data for wishes

"Let me tick off steps" needs to save ticks, and the app has no place for them. A wish may therefore keep small records of its own:

- Each record belongs to **one wish and one person**. Nobody else can read it, not even in a shared VM.
- At most 1,000 records of 4 KB per wish and person (starting values).
- They belong to the wish, not to the machine or the version. They survive rebuilds, updates and the move to a shared VM.
- They cannot change the app's real data or anyone's rights.

Wishes that need more, such as data shared between people or work at a set time, are not supported at first. We tell the user so.

## Done when

- [ ] Two forks call the doorman and are told apart, on real virtax. **This is the first live test of the project.**
- [ ] Every line of the decision has a test that fails when that line is removed.
- [ ] A hostile version runs every attack in [09-evidence.md](09-evidence.md) and gets nothing.
- [ ] A save with an old epoch is refused, also when the switch happens at the same moment.
- [ ] The same save sent twice is applied once.
- [ ] A test world cannot read or write the live database.
