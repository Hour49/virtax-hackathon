<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    $tasks = array_filter($api->assignments(), fn(array $a): bool => $a['deadline'] < $me['now']);
    echo '<p class="eyebrow">FOR YOUR CLASS</p>'
        . '<h1>Start from an old task</h1>'
        . '<p class="lead">Choose a task whose deadline has passed. Its text is filled in for you, and you only enter a new deadline.</p>';
    if (!$tasks) {
        echo '<p class="empty">No old tasks yet. A task appears here once its deadline has passed.</p>';
        return 'Start from an old task';
    }
    echo '<ul class="cards assignment-list">';
    foreach ($tasks as $task) {
        echo '<li class="panel" id="assignment-' . h($task['id']) . '">'
            . '<div class="record-meta">'
            . '<span>Class ' . h(class_name($me, $task['class'])) . '</span>' . "\n"
            . '<span>Deadline: ' . h(when($task['deadline'])) . '</span>'
            . '</div>'
            . '<h2>'
            . '<a href="/assignment?id=' . h($task['id']) . '">' . h($task['title']) . '</a>'
            . '</h2>'
            . '<a class="button" href="/new-assignment?from=' . h($task['id']) . '">Use this task</a>'
            . '</li>';
    }
    echo '</ul>';
    return 'Start from an old task';
};
return ['menu' => 'Start from an old task', 'roles' => ['teacher'], 'order' => 31, 'handler' => $handler];
