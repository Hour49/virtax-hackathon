<?php
declare(strict_types=1);
$requireLibrary('task-view');

$handler = static function (Workspace $space): string
{
    $project = $space->project(query_id('project'));
    if (!$space->may_work($project['team'])) { throw new PageError('Guests of this team can read and comment, but not add tasks.', 403); }
    $workers = ['' => 'Nobody yet'] + $space->workers($project['team']);
    $board = '/board?project=' . $project['id'];
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        check_text($errors, 'title', 'Title', 200);
        check_text($errors, 'details', 'Details', 8000, true);
        check_choice($errors, 'priority', 'Priority', PRIORITIES);
        check_choice($errors, 'assignee', 'Who does it', $workers);
        if (posted('due') !== '' && !valid_day(posted('due'))) { $errors['due'] = 'Enter a real day, or none.'; }
        $body = ['project' => $project['id'], 'title' => posted('title'), 'details' => posted('details'), 'priority' => posted('priority'),
            'assignee' => posted('assignee') ?: null, 'due' => posted('due') ?: null];
        save_or_error(fn(): array => $space->api->save('tasks.create', $body), $board, $errors);
    }
    errors($errors);
    page_heading('New task', $project['name']);
    ?>
    <div class="panel narrow">
        <?php form_start('/new-task?project=' . $project['id']); ?>
            <?php field('title', 'Title', $errors); ?>
            <?php field('details', 'Details', $errors, 'textarea', 8000, 'Leave it empty if the title says it all.', false); ?>
            <div class="field-pair">
                <?php choices('assignee', 'Who does it', $workers, $errors, posted('assignee')); ?>
                <?php choices('priority', 'Priority', PRIORITIES, $errors, posted('priority') ?: 'normal'); ?>
                <?php field('due', 'Due', $errors, 'date', 10, '', false); ?>
            </div>
            <div class="actions">
                <button type="submit">Add task</button>
                <a href="<?= h($board) ?>">Back to the board</a>
            </div>
        </form>
    </div>
    <?php
    return 'New task';
};
return ['menu' => null, 'roles' => ['admin', 'member'], 'order' => 23, 'handler' => $handler];
