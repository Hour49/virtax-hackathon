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
| `/this-week` This week | Monday to Sunday: what is planned and what is due on each day in my teams, with the owner of each task |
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
- **Owner** is the one person who does a task, on the pages "Who does it". It can be empty: "Nobody yet".

## How the code is built

PHP on the server, HTML and CSS. A page is a file in `pages/`, without subfolders: `pages/my-notes.php` is `/my-notes`. This is a whole one, where `f7c2` stands in the place of the FAMILY ID of the wish:

```php
<?php
declare(strict_types=1);

$handler = static function (Workspace $space): string
{
    $tasks = $space->api->items('tasks.list', ['owner' => $space->id]);
    $errors = [];
    $sent = posted_id('task');
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        if (!in_array($sent, array_column($tasks, 'id'), true)) { throw new PageError('This task is not yours any more.', 404); }
        check_text($errors, 'note', 'Note', 1000);
        save_or_error(fn(): array => $space->api->saveExtra('f7c2', 'task-' . $sent, ['text' => posted('note')]), '/my-notes', $errors);
    }
    errors($errors);
    page_heading('My notes');
    if (!$tasks) { empty_state('No tasks yet', 'A note belongs to one of your tasks.'); }
    echo '<ul class="rows">';
    foreach ($tasks as $task) {
        $id = $task['id'];
        $saved = $space->api->extra('f7c2', 'task-' . $id);
        $text = $id === $sent ? posted('note') : ($saved['value']['text'] ?? '');
        echo '<li class="row">';
        echo '<div class="row-main">';
        echo '<h3><a class="task-title" href="/task?id=' . h($id) . '">' . h($task['title']) . '</a></h3>';
        form_start('/my-notes', 'inline');
        hidden('task', $id);
        echo '<div class="field">';
        echo '<label for="note-' . h($id) . '">Note</label>';
        echo '<input type="text" id="note-' . h($id) . '" name="note" maxlength="1000" value="' . h($text) . '">';
        echo '</div>';
        echo '<button class="quiet" type="submit">Save note</button>';
        echo '</form>';
        echo '</div>';
        echo '</li>';
    }
    echo '</ul>';
    return 'My notes';
};
return ['menu' => 'My notes', 'roles' => ['admin', 'member', 'guest'], 'order' => 45, 'handler' => $handler];
```

- `menu` is the text of its link in the menu, or `null` for none. `roles`: whoever has one of these in any team can open it. The handler returns the title.
- **The person and the time:** `$space->id`, `$space->now` (a time), `$space->today()` (a day), `day_after($space->now, 7)`. `$space->me['now']` is the same as `$space->now`.
- **Their teams:** `teams()` (id => id, name, purpose, role), `working_teams()` (without those where they are a guest), `is_admin($team)`, `may_work($team)`.
- **People and projects:** `members($team)` (rows with `person` and `role`), `name($personId)`, `projects()` (id => row), `project($id)`, `task($id)`.
- **Reading:** `$space->api->items('tasks.list', ['project' => 4])` gives the rows of an operation in the contract. The person's rights are applied already.
- **Saving:** `save_or_error(fn(): array => $space->api->save('comments.create', ['task' => 3, 'text' => $text]), '/task?id=3', $errors)`. It opens the page behind it, or puts a message into `$errors`. The body has exactly the fields of the operation, optional ones as `null`. An operation with `saw` also takes `from`: the value that the person had in front of them.
- **Limits of the data service:** one person adds at most 50 rows of each table in 24 hours, with 72 KiB of text. The next one is refused, so a form that saves many rows at once takes at most 20 and says so.
- **Small records** of one person: `extra`, `saveExtra` and `deleteExtra`, as above.
- **Forms:** `form_start()` makes the form and its hidden ID. `field()`, `choices()` and `hidden()` make fields. `field()` shows what was just typed, and never what was saved before.
- **Showing:** `h()` around everything. `day($day, $space->now)` is "Thu 31 Dec", `when($time)` is "31 Dec 2026, 09:00 UTC". With `$requireLibrary('task-view');` at the top of the file there are `task_list($title, $tasks, $space)`, `task_row()`, `task_card()`, `task_title()`, `state_label()`, `priority_label()` and `due_label()`. `task_list()` makes a section with its heading, and nothing at all if there are no tasks.
- **Motion:** short CSS transitions on hover are fine. Never `@view-transition`: the app stands in a frame, and some versions of Chrome end the tab there.
- **Classes:** `section`, `rows` and `row`, `tiles` and `tile`, `panel`, `facts`, `muted`, `button`, `quiet`, `inline`, `columns`.
