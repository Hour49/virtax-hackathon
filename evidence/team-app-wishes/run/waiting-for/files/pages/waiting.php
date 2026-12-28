<?php
declare(strict_types=1);
$requireLibrary('task-view');

$handler = static function (Workspace $space): string
{
    only_links();
    // Small records can't be listed, so each visible task is looked up by its key.
    $tasks = array_filter($space->api->items('tasks.list'), static function (array $task) use ($space): bool {
        $saved = $space->api->extra('d4b1', 'task-' . $task['id']);
        return ($saved['value']['waiting'] ?? false) === true;
    });
    // What is due first comes first, and tasks without a date come last.
    usort($tasks, fn(array $a, array $b): int =>
        [$a['due'] === null, (string) $a['due'], $a['id']] <=> [$b['due'] === null, (string) $b['due'], $b['id']]);

    page_heading('What I wait for');
    if (!$tasks) {
        empty_state('Nothing yet', 'Open a task and tick that you are waiting for it.');
    } else {
        echo '<ul class="rows">';
        foreach ($tasks as $task) { task_row($task, $space); }
        echo '</ul>';
    }
    return 'What I wait for';
};
return ['menu' => 'What I wait for', 'roles' => ['admin', 'member', 'guest'], 'order' => 15, 'handler' => $handler];
