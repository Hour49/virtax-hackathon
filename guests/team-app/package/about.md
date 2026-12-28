# Tidewater

A workspace for the people who prepare a city festival at a harbour. Teams have projects, projects have tasks on a board, and people write comments. There is a calendar, a list of what happened, and a page with everybody. All people and data in the package are invented.

## Who sees and may do what

A person belongs to one or more teams and has one role in each. Somebody can be an admin in one team and a guest in another. **Everybody sees everything in their own teams, and nothing of any other team.**

| Role in the team | May do there |
|---|---|
| admin | Everything that a member may do, start projects, and change the role of others |
| member | Add tasks, move them, give them to somebody, add dates, write comments |
| guest | Read, and write comments. Guests are partners from outside, and nobody can give them a task |

## Pages

| Address | What it shows |
|---|---|
| `/` Home | My next tasks, what waits in review, the dates of the next two weeks, my projects, the latest news |
| `/my-tasks` My tasks | All tasks that are mine: late, next seven days, later, without a date, done. Not for people who are only guests |
| `/projects` Projects | The projects of my teams and how far they are |
| `/board?project=4` | One project as four columns: To do, Doing, In review, Done. Each card has one button for its next step |
| `/task?id=22` | One task with its details, its comments, its state and who does it |
| `/calendar` Calendar | One month with the dates and the tasks that are due |
| `/activity` Activity | What happened, the newest first |
| `/people` People | Everybody in my teams |
| `/team?id=site` | One team: its projects, its members and their roles |
| `/new-task`, `/new-date`, `/new-project` | The forms |

## Words

- **State:** `todo` is "To do", `doing` is "Doing", `review` is "In review", `done` is "Done".
- **Priority:** `high`, `normal`, `low`. "Normal" isn't written out on cards and lists.
- **Due** is a day without a time. A task is late when its day is over and it isn't done.
- **Assignee** is the one person who does a task, on the pages "Who does it". It can be empty: "Nobody yet".

## How the code is built

- PHP on the server, HTML and CSS. No scripts, no database, no sessions, no clock: the time is `$space->now`.
- A page is a file in `pages/`. It returns `menu` (text, or `null`), `roles`, `order` and a `handler` that gets the `Workspace $space`, prints the content and returns the title. A new page needs no other change. Its first heading is `page_heading('Title')`.
- `$space` knows the person (`id`, `now`, `today()`), their `teams()`, `members()`, `projects()`, `name($id)` and `may_work($team)`.
- `$space->api->items('tasks.list', ['project' => 4])` reads rows, `$space->api->save('comments.create', [...])` saves one. The operations and their fields are in the contract. The small records of one person are `extra`, `saveExtra` and `deleteExtra`.
- `h()` around everything that people wrote. `task_list()`, `task_row()` and `task_card()` show tasks (`$requireLibrary('task-view')`), and `empty_state()` says that there is nothing.
