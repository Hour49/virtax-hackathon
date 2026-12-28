<?php
declare(strict_types=1);
$requireLibrary('task-view');
$requireLibrary('move-task');

$handler = static function (Workspace $space): string
{
    $project = $space->project(query_id('project'));
    $address = '/board?project=' . $project['id'];
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST' && posted('save') === 'many') {
        if (!$space->may_work($project['team'])) { throw new PageError('Guests of this team can read and comment, but not add tasks.', 403); }
        check_text($errors, 'titles', 'One task per line', 50000);
        $titles = [];
        foreach ($errors ? [] : explode("\n", str_replace("\r", "\n", posted('titles'))) as $index => $line) {
            $line = trim($line);
            if ($line === '') { continue; }
            if (strlen($line) > 200) { $errors['titles'] ??= 'Line ' . ($index + 1) . ' is too long. Use at most 200 letters.'; }
            $titles[] = $line;
        }
        if (count($titles) > 20) { $errors['titles'] = 'These are ' . count($titles) . ' tasks. Add at most 20 at once.'; }
        save_or_error(function () use ($space, $project, $titles): void {
            foreach ($titles as $index => $title) {
                // If a save fails, the field shows only the lines that are not confirmed yet.
                $_POST['titles'] = implode("\n", array_slice($titles, $index));
                $space->api->save('tasks.create', ['project' => $project['id'], 'title' => $title, 'details' => '',
                    'priority' => 'normal', 'owner' => null, 'due' => null]);
            }
        }, $address, $errors);
    } else {
        move_task($space, $address, $errors);
    }
    $tasks = $space->api->items('tasks.list', ['project' => $project['id']]);

    errors($errors);
    page_heading($project['name'], $space->team($project['team'])['name'], $project['summary']);
    ?>
    <?php if ($space->may_work($project['team'])): ?>
    <p class="top-actions">
        <a class="button" href="/new-task?project=<?= h($project['id']) ?>">New task</a>
    </p>
    <?php endif; ?>
    <div class="board">
        <?php foreach (TASK_STATES as $state => $label): ?>
        <?php $column = array_filter($tasks, fn(array $task): bool => $task['state'] === $state); ?>
        <section class="column <?= h($state) ?>" id="column-<?= h($state) ?>">
            <h2><?= h($label) ?></h2>
            <span class="count"><?= count($column) ?></span>
            <ul class="cards">
                <?php foreach ($column as $task) { task_card($task, $space, $address); } ?>
            </ul>
            <?php if (!$column): ?>
            <p class="column-empty">Nothing here</p>
            <?php endif; ?>
        </section>
        <?php endforeach; ?>
    </div>
    <?php if ($space->may_work($project['team'])): ?>
    <div class="panel narrow" id="many-tasks">
        <?php form_start($address); ?>
            <?php hidden('save', 'many'); ?>
            <?php field('titles', 'One task per line', $errors, 'textarea', 50000, 'Paste a list of at most 20 lines. Every line becomes a task in To do.'); ?>
            <button type="submit">Add all tasks</button>
        </form>
    </div>
    <?php endif; ?>
    <?php
    return $project['name'];
};
return ['menu' => null, 'roles' => ['admin', 'member', 'guest'], 'order' => 21, 'handler' => $handler];
