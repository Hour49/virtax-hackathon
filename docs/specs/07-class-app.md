# 07. Class app

**Job:** a small, real app that people understand at once, and that we can change, update and attack.
**Code:** `guests/class-app` (PHP, proposed), and its data contract in `crates/access`. **Needs:** the API in 02, or its fake.

## What it does

| Person | Can |
|---|---|
| Pupil | See assignments, hand in work, read and write messages |
| Teacher | Set assignments, see who handed in, write to pupils and parents |
| Parent | See their child's assignments and messages |

About six pages, built on the server, with good plain design and no frontend framework. It works on a phone and with a keyboard.

## Rules for the app

- It gets all data from the data service, passes the pass along, and stores nothing itself.
- No secrets, no database address, no internet.
- `/health` answers without any data.
- Each page is one file plus shared parts, so patches stay small and easy to read.
- Seeded test data: one school, two classes, ten people. All names are invented.

## Two releases

The second release must be a **real** test for the update tester, not a friendly one:

| Change in release 2 | What it tests |
|---|---|
| The assignment page gets a new layout and new names in the code | Patches that no longer fit, so the AI has to rebuild |
| "Deadline" becomes "due date and time" in the data | Contract `v2`, and old versions through `v1` |
| Messages can be marked "only for the teacher" | An added field that old code does not know. The data service must enforce it, also for old versions |
| A new page | Nothing should change for wishes that don't touch it |

Release 2 is written before we test wishes against it, by someone who does not write the wishes. Otherwise we would build an update that suits us.

## Demo wishes

| Who | Wish | Why it is a good test |
|---|---|---|
| Teacher | "Show me who has missed two deadlines in a row." | Needs a calculation on the server. The deadline changes in release 2 |
| Pupil | "Split long tasks into short steps and let me tick them off." | Uses extras, on a page that is redesigned |
| Parent | "Show me one page with everything for this week." | A new page from existing data |

The spec's "send me one summary a week" needs work at a set time, which wishes cannot do at first. The parent's wish is therefore a page.

For First test 2 we need ten wishes. The other seven are written down **before** the test, and all ten results are published.

## Done when

- [ ] Both releases run on the fake data service and on virtax.
- [ ] A person of each kind can do everything in the table.
- [ ] The ten wishes are in the repo, with the date they were fixed.
