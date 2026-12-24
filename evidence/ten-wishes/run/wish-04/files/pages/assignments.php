<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    $class = $_GET['class'] ?? '';
    if (!is_string($class) || ($class !== '' && !in_array($class, array_column($me['classes'], 'id'), true))) {
        throw new DataFailure(true, false);
    }
    $assignments = $api->assignments($class === '' ? [] : ['class' => $class]);
    $submissions = $api->submissions();
    if ($me['person']['role'] === 'pupil') {
        // Open work first, the earliest deadline at the top. Handed-in work keeps its order below.
        $handedIn = array_column($submissions, 'assignment');
        $open = array_values(array_filter($assignments, fn(array $a): bool => !in_array($a['id'], $handedIn, true)));
        $done = array_values(array_filter($assignments, fn(array $a): bool => in_array($a['id'], $handedIn, true)));
        usort($open, fn(array $a, array $b): int => [$a['deadline'], $a['id']] <=> [$b['deadline'], $b['id']]);
        $assignments = array_merge($open, $done);
    }
    echo '<p class="eyebrow">SCHOOLWORK</p>'
        . '<h1>Assignments</h1>'
        . '<p class="lead">One task at a time. Open an assignment for the instructions and hand-ins.</p>';
    if (count($me['classes']) > 1) {
        echo '<div class="filters" aria-label="Classes">'
            . '<a href="/assignments"' . ($class === '' ? ' aria-current="true"' : '') . '>All classes</a>';
        foreach ($me['classes'] as $c) {
            echo '<a href="/assignments?class=' . h($c['id']) . '"' . ($class === $c['id'] ? ' aria-current="true"' : '') . '>Class ' . h($c['name']) . '</a>';
        }
        echo '</div>';
    }
    if (!$assignments) {
        echo '<div class="empty">'
            . '<h2>No assignments yet</h2>'
            . '<p>There is no work to show for this class.</p>'
            . '</div>';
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
            . '</h2>';
        if ($me['person']['role'] === 'pupil') {
            $work = current(array_filter($submissions, fn(array $s): bool => $s['assignment'] === $assignment['id'])) ?: null;
            badge(work_status($assignment, $work, $me['now']));
        } else {
            $count = count(array_filter($submissions, fn(array $s): bool => $s['assignment'] === $assignment['id']));
            echo '<p class="muted">' . $count . ' handed in' . ($me['person']['role'] === 'parent' ? ' by your children' : '') . '</p>';
        }
        echo '</li>';
    }
    echo '</ul>';
    return 'Assignments';
};
return ['menu' => 'Assignments', 'roles' => ['pupil', 'teacher', 'parent'], 'order' => 10, 'handler' => $handler];
