# 10. App packages: Wishtree carries another app

**Job:** run an app that isn't the class app, without a change in our program for it.
**Code:** `crates/core/src/app`, `crates/adapters/postgres/src/app`, `crates/testkit/src/app.rs`. **Needs:** 02, 03, 04. **The format:** [10-contract-format.md](10-contract-format.md).

**State, 28 December 2026: a second app runs from its package, in containers and on virtax.** `control` starts with the folder of `guests/team-app`, people work in their teams, and a wish has gone from the sentence to the yes, with stored answers of the real AI (`apps/control/tests/whole-wish.sh package`). virtax was a fake there. On virtax it had two runs. The first one failed by a mistake of ours, before the AI was asked, and in the second one a wish went from the sentence to the yes, with the real AI ([both runs](../../evidence/team-app-wishes/README.md#on-virtax)). **Not built:** sharing a wish in it, and the cards about what the AI decided. **An update of it, to a release with contract 2, has passed in containers** (`whole-wish.sh package-update`, [the runs](../../evidence/team-app-update/README.md)). It has not run on virtax.

## What a package is

One folder, written by the owner of the app:

| File | What it says |
|---|---|
| `contract.json` | Tables, operations, and who may do what |
| `data.json` | Invented people and rows, and the fixed time of the test worlds. Only in the folder of the first contract |
| `names.json` | The links, headings and labels that the app keeps |
| `about.md` | What the app is and what each role sees, for the questions to the AI |
| `releases/` | As today: the source or image of each release, the owner's checks, the facts |

The profile of `control` names the folder, or a list with one folder for each contract ([the next contract](10-contract-format.md#the-next-contract)). Without that setting it runs the class app, as now. **One `control` runs one app.** Several apps are several installations.

Whoever can write into this folder decides who sees what. It is as trusted as our program, so it lies on our server, and no machine and no answer of the AI ever gets there. A release names the contract by its SHA-256.

## Decisions

1. **The class app stays as it is.** Its operations, its SQL and its contracts are not touched, and the generic way stands beside them. So every stored run remains valid. Two ways to do the same thing is the price, and we pay it because moving the class app would need a proof that we have no time for.
2. **The contract describes, our code acts.** It has a short list of kinds: a read, an insert and an update, and two kinds of rights. What it can't say, an app can't do. No expression language, no SQL, no code in it.
3. **An operation without a right is refused at the start,** together with the whole contract. The same goes for a field that nobody declared, a `ref` to nothing, an update that changes the group of a row, and anything else that doesn't fit.
4. **SQL is made once, at the start.** Today every statement in the adapter is a fixed text of our program, so data can reach it only as a parameter. That stays: the statements come from the contract's names, which have only `a-z` and `_` and stand in quotes, and everything else, also a fixed value of the contract, is a parameter.
5. **The same steps in the same order as today** ([02](02-data-service.md), "One save, one transaction"): gate, person's row, the version may use it, right, record of repeated saves, content, change with its answer. The gate, the epochs, the small records, the sessions and the repeats are the same tables and the same code.
6. **Saves of one app run one after the other** (starting value). A right depends on rows that another save can change: somebody loses their role while their save runs. Instead of finding each such row and locking it, a save takes one lock for its world, after the gate. It is easy to see that this is right. How many saves a second that allows is not measured.
7. **A trial saves only its small records,** as today.
8. **The role is a set of words.** The class app has one role for each person. In an app with groups, a person can be an admin here and a guest there, so their role is the sorted set of both. A wish is tested as people with the same set as its author.
9. **The answer 409.** Two people move the same card. The second one must not overwrite what they never saw, and "refused" would be the wrong word for them. So an update can say which value the person saw. This one answer differs from the 403, and it comes only after the right was checked.

## Where the program says "class app" today

| Place | What becomes of it |
|---|---|
| `LiveStore::{read, save, read_v2, save_v2}` | Stay. Beside it is a second port, `AppStore`, with `read_app` and `save_app`, on the same store |
| `Operation` in `crates/access`, and its recording for the comparison of an update (`watch.rs`) | Two more kinds, `ReadApp` and `SaveApp`. Every line of the decision is the same code |
| `Role` (pupil, teacher, parent) in `crates/core`, the wish builder, the frame | Gets one more kind, `Role::Of`, with the words of a package (decision 8) |
| `apps/control/src/shell/data_request.rs`, the addresses | With a package, `/v<number of the contract>/<operation>`, such as `/v1/tasks.list`, and the two of ours |
| `ContractName` (`class-app-v…`) and the contract in `release.json` | Any app's name |
| `wiring/releases.rs`, our two contracts built in | With a package, the ones in its folders |
| `v1/school.rs`, `contracts/seed.json`, `demo-school.json` | With a package, tables and rows come from `contract.json` and `data.json`, in the live database and in test worlds alike |
| `wiring/school.rs` and `frame/who.rs`, whom a visitor can choose | The people of `data.json`, sorted by role |
| The first page of a wish: "As a teacher", and an example | "As admin, guest", and no example |
| The three prompts (`wish-check`, `wish-code`, `wish-cards`) | New ones for packages, with `about.md` and the contract as parts. The old ones stay to the letter, or stored answers wouldn't fit any more. No cards for packages at first |
| `checks/document.rs` and `build/answer.rs`: known names and people | From `names.json` and `data.json` |
| `Names` for the comparison of an update | `people.name` of the package |
| `migrate`, the change of the data for release 2 | It follows from the two contracts |
| The doorman | Must let the 409 through. Nothing else |

## Cut

- **Not before the gate:** sharing a wish in it, the cards about what the AI decided.
- **Not planned:** deleting rows, counting and searching in the service, rights that follow more than one `ref`, lists inside a row, several apps in one `control`, a package that somebody uploads.
- **What a package can't express, it can't have:** for example "only if both teams agree". Two kinds of rights are enough for a team app, a club or a household, and not for everything.

## Tests, before the code

One suite, `crates/testkit/src/suite/app.rs`, runs on the fake and on a real Postgres. Its app is a small club made for the tests, so no change of `team-app` can make them weaker.

| Safety rule | Red without it |
|---|---|
| Another team's row is not in a list, also with a filter that names it, and leaves no gap in a number | The group is not looked at |
| Another person's row is not in a list, and can't be changed | The person is not looked at |
| A role that may not do it is refused | The roles are not looked at |
| A new row gets its group from the row it hangs on, and a body that names a group is refused | The app may choose the group |
| A field that nobody declared is refused in body, filter and contract | It is ignored |
| An operation without a right: the contract is refused | It counts as "everybody" |
| Nothing is saved while the gate is closed | The gate is not read |
| The same save twice counts once and gets the same answer. With other content it is refused | There is no record |
| A value that somebody else changed meanwhile: 409 and nothing changed. Without the right: 403 | The seen value is not compared |
| Text that looks like SQL is only text, in every field and filter | It stands in the statement |
| An update never takes away its own right, or the same save again would be refused: such a contract is refused | The contract is accepted |
| Nobody changes their own role: a contract that allows it is refused | The contract is accepted |
| A row has one group at most, in the contract and in the data | The second one is not looked at |
| One person makes 50 rows a day in a table, and 500 that come with a save | They are not counted |
| `control` doesn't start if the tables of the live database have a contract that none of its folders has | They are not compared |
| A trial changes no row of the app | It counts as the current version |
| Another world is not changed | |
| The next contract takes nothing away that an old version asks for: such a contract is refused | The contract is accepted |
| An old version has the rights of the contract that the tables have now | It has its old ones |
| A request in a contract that is newer than the tables is refused | It is tried |
| A read sees the tables of one contract from beginning to end | The change doesn't wait for it |

Only on Postgres, with two connections: a role that is taken away while a save runs, the same save twice at once, and the gate that waits for running saves.

**And a comparison:** a few thousand random operations by random people, the same on the fake and on Postgres, and every answer has to be equal. The seed is fixed and printed. The stand-in of `team-app` can be the third.

## Done when

- [x] Every rule in the table has its test, and each was seen red with the rule off (28 December).
- [x] `team-app` starts from its package in containers. No page that it has today says "class app" or "school". The pages of an update don't either, except in a reason: an update that stops or waits can still say "school" there, such as "the invented school".
- [x] A wish on it goes from the sentence to the yes in containers (28 December).
- [x] The same on virtax (28 December, the second of two runs. The first one failed by a mistake of ours). One wish, one yes and one no.
- [x] Many people save at once through different versions, nobody sees or loses another's data, and the raw output is stored (28 December, in containers, [the runs](../../evidence/team-app-many/README.md)).
- [x] Its app gets an update with a new contract, and each wish comes along, is built again, or leaves its person where it is safe (28 December, in containers).
- [x] The class app passes as before: `whole-wish.sh`, `whole-update.sh` and `run-postgres.sh` (28 December).
