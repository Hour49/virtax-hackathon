# 07. Class app

**Job:** a small, real app that people understand at once, and that we can change, update and attack.
**Code:** `guests/class-app` (PHP), and its data contract in `crates/access`. **Needs:** the API in 02, or its fake.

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

## How it is built

- **Server:** the official `php:8.5-apache` image, fixed by its digest, with a fixed number of 4 processes. PHP forgets everything after each request. No framework, no Composer, no JavaScript.
- **Layout:** `public/index.php` finds `pages/<name>.php`. A new page is one new file, and the menu is built from the files. Shared parts are `lib/api.php` (data) and `lib/html.php` (escaping, forms, tables, messages). Elements have IDs made from the data, such as `assignment-12`. **Both releases keep these IDs,** because checks may use them.
- **Changed files are noticed at once** (`opcache.revalidate_freq=0`, `file_update_protection=0`). PHP looks only at the file's time, so a patched file must get a **new** time.
- **Warm before the point:** `/health` loads every PHP file into the cache. The clean point is taken after that. It asks `opcache_is_script_cached` first, because compiling a file that is already loaded ends in an error 500. The image's default site is switched off, or it hides ours.
- **Safe to fork:** no `mt_rand`, `uniqid` or `shuffle`, no lasting connections, no sessions, no files written. The tests of both releases search our own code for these (`tests/test_source.py`). In the code that the AI writes for a wish, the builder looks for them (04, "The code change"). **That finds an honest mistake and protects nobody:** `$f = 'ti' . 'me'; $f()` gets through.
- **The app never asks its own clock.** `/v1/me` returns `now`: real time in the live world, one fixed time in all test worlds. Otherwise "this week" and "missed" give another answer every day, and the four copies differ.
- **Accessible:** a heading, a label on every field, table headers, a list of errors at the top that links to the fields, visible focus, one column on a phone.

**To look at the app alone,** without our server, there is `guests/class-app/test --serve`, and the same for release 2. It says in one sentence what its address is for, and only once the address answers.

## Test data

One file, `seed.json`, typed by hand and used by the stub and by the real database. One school, two classes, two teachers, six pupils, two parents, a fixed "now". All names are invented. One teacher teaches both classes, and the child with nothing this week has a parent in the data. It holds the hard cases on purpose: two missed deadlines in a row, two that are not in a row, a late hand-in, two equal deadlines, a child with nothing this week, names with special letters and an apostrophe, a very long title, and a message that contains `<script>`.

### The school of the demo

`contracts/demo-school.json` is what the demo's **live** database begins with. Test worlds never have it: they keep `seed.json`, because the AI writes its checks for that one.

**Why the first school doesn't do for a demo.** The live app has the real time. Assignments 5 and 6 are due on 24 December at 16:00 UTC, and nobody has handed them in. From then on **all four pupils of 7a have missed two deadlines in a row**, and the teacher's list, which has only Ana's name on it in the video, has four. Its longest title also fills the first screen of a phone, and the `<script>` message is the only one that Ana has.

**It is the first school with a few changes, not another one.** An update tests on a copy of the live data, and there the owner's checks of both releases look for rows of the first school to the letter. In a school with other rows, every update would stop at the plain new app.

| Changed | Why |
|---|---|
| Assignment 5 is called "Keep a plant notebook" | Ana's steps stand higher on the page |
| Assignments 5 and 6 are due on 29 January 2027, 16:00 UTC | Until then, only Ana has missed two in a row. **After that, the story is over:** all four are on the list |
| Five more messages about Ana, older than the others | Her list begins with a conversation. The `<script>` message has to stay, because both releases have a check that looks for it. It is the last one now |
| No small records | They come from using a wish |

Names, classes, hand-ins and the fixed "now" are the same. `contracts/test_contracts.py` holds this list, so nobody can change more by accident, and `releases/test` runs the owner's checks of both releases in this school too.

**A limit:** a check that counts all messages of Ana, or names assignment 5 by its long title, passes in the test school and fails in an update of the demo.

**How a profile picks it:** `"school": "demo"`, in both profiles. Without it, or with `"test"`, it is the first school. Any other value ends the start with the name of the setting. It says only what a **new** live database begins with: `first-database` puts it in, and `offline` starts with it. A database that is there already is never changed by it. The school that `Copier::school` makes for the test worlds, also on the first start, stays `seed.json`, whatever the profile says. The people on the sign-in page are the same in both.

## Two releases

The second release must be a **real** test for the update tester, not a friendly one:

| Change in release 2 | What it tests |
|---|---|
| The assignment page gets a new layout and new names in the code | Patches that no longer fit, so the AI has to rebuild |
| "Deadline" becomes "due date and time" in the data | Contract `v2`, and old versions through `v1` |
| Messages can be marked "only for the teacher" | An added field that old code does not know. The data service must enforce it, also for old versions |
| A new page | Nothing should change for wishes that don't touch it |

Release 2 is written before we test wishes against it, by someone who does not write the wishes and does not open `evidence/plans/`. In the other direction, whoever writes the wishes does not read this section. Otherwise we would build an update that suits us.

## Demo wishes

| Who | Wish | Why it is a good test |
|---|---|---|
| Teacher | "Show me who has missed two deadlines in a row." | Needs a calculation on the server. The deadline changes in release 2 |
| Pupil | "Split long tasks into short steps and let me tick them off." | Uses extras, on a page that is redesigned. The app splits by lines and sentences: the fork has no internet, so no AI helps while it runs |
| Parent | "Show me one page with everything for this week." | A new page from existing data |

The spec's "send me one summary a week" needs work at a set time, which wishes cannot do at first. The parent's wish is therefore a page.

For First test 2 we need ten wishes. The other seven are written down **before** the test, and all ten results are published.

## Done when

- [ ] Both releases run on the fake data service and on virtax.
- [ ] A person of each kind can do everything in the table.
- [ ] The ten wishes are in the repo, with the date they were fixed.
