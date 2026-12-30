<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    $assignments = $api->assignments();
    echo '<p class="eyebrow">FOR YOUR CLASS</p>'
        . '<h1>Start from an old task</h1>'
        . '<p class="lead">Choose a task you want to give again. You can change everything before you set it.</p>';
    if (!$assignments) {
        echo '<p class="empty">No assignments yet. Once work has been set for your classes, you can use it again here.</p>';
        return 'Start from an old task';
    }
    echo '<ul class="cards assignment-list">';
    foreach ($assignments as $assignment) {
        echo '<li class="panel" id="assignment-' . h($assignment['id']) . '">'
            . '<div class="record-meta">'
            . '<span>Class ' . h(class_name($me, $assignment['class'])) . '</span>' . "\n"
            . '<span>Deadline: ' . h(when($assignment['deadline'])) . '</span>'
            . '</div>'
            . '<h2>'
            . '<a href="/assignment?id=' . h($assignment['id']) . '">' . h($assignment['title']) . '</a>'
            . '</h2>'
            . '<a class="button" href="/new-assignment?from=' . h($assignment['id']) . '">Use this task</a>'
            . '</li>';
    }
    echo '</ul>';
    return 'Start from an old task';
};
return ['menu' => 'Start from an old task', 'roles' => ['teacher'], 'order' => 31, 'handler' => $handler];
