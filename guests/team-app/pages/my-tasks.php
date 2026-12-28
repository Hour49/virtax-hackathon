<?php
declare(strict_types=1);
$requireLibrary('task-view');
$requireLibrary('move-task');

$handler = static function (Workspace $space): string
{
    $errors = [];
    move_task($space, '/my-tasks', $errors);
    $tasks = $space->api->items('tasks.list', ['assignee' => $space->id]);
    $today = $space->today();
    $week = day_after($space->now, 7);
    $groups = ['Late' => [], 'Next seven days' => [], 'Later' => [], 'Without a date' => [], 'Done' => []];
    foreach ($tasks as $task) {
        $group = match (true) {
            $task['state'] === 'done' => 'Done',
            $task['due'] === null => 'Without a date',
            $task['due'] < $today => 'Late',
            $task['due'] <= $week => 'Next seven days',
            default => 'Later',
        };
        $groups[$group][] = $task;
    }
    $open = count($tasks) - count($groups['Done']);

    errors($errors);
    page_heading('My tasks', '', $open === 1 ? 'One task is open.' : ($open ? $open . ' tasks are open.' : ''));
    if (!$tasks) { empty_state('No tasks yet', 'Open a project and choose a task that nobody does yet.'); }
    foreach ($groups as $title => $group) { task_list($title, $group, $space, '/my-tasks'); }
    return 'My tasks';
};
return ['menu' => 'My tasks', 'roles' => ['admin', 'member'], 'order' => 10, 'handler' => $handler];
