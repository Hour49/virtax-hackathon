<?php
declare(strict_types=1);
$requireLibrary('task-view');
$requireLibrary('move-task');

$handler = static function (Workspace $space): string
{
    $project = $space->project(query_id('project'));
    $address = '/board?project=' . $project['id'];
    $errors = [];
    move_task($space, $address, $errors);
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
    <?php
    return $project['name'];
};
return ['menu' => null, 'roles' => ['admin', 'member', 'guest'], 'order' => 21, 'handler' => $handler];
