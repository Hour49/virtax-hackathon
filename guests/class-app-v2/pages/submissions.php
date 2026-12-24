<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    $assignments = $api->assignments();
    $submissions = $api->submissions();
    $id = isset($_GET['assignment']) ? query_id('assignment') : ($assignments[0]['id'] ?? null);
    $assignment = current(array_filter($assignments, fn(array $a): bool => $a['id'] === $id));
    if (isset($_GET['assignment']) && !$assignment) {
        throw new PageError('This assignment is not available. Open Submissions to see your class.', 404);
    }
    echo '<p class="eyebrow">CLASS OVERVIEW</p>'
        . '<h1>Submissions</h1>'
        . '<p class="lead">See who has handed in their work, and read each answer.</p>';
    if (!$assignments) { echo '<p class="empty">No assignments yet. Set work for your class to get started.</p>'; return 'Submissions'; }
    echo '<details class="assignment-picker">'
        . '<summary>Choose an assignment</summary>'
        . '<ul>';
    foreach ($assignments as $a) {
        echo '<li>'
            . '<a href="/submissions?assignment=' . h($a['id']) . '"' . ($a['id'] === $id ? ' aria-current="true"' : '') . '>'
            . 'Class ' . h(class_name($me, $a['class'])) . ' · ' . h($a['title']) . '</a>'
            . '</li>';
    }
    echo '</ul>'
        . '</details>'
        . '<section id="assignment-' . h($id) . '" class="section">'
        . '<h2>' . h($assignment['title']) . '</h2>'
        . '<p>Class ' . h(class_name($me, $assignment['class']))
        . ' · Due date and time: ' . h(when($assignment['due_at'])) . '</p>';
    $class = current(array_filter($me['classes'], fn(array $c): bool => $c['id'] === $assignment['class']));
    echo '<table>'
        . '<caption>Hand-ins for class ' . h($class['name']) . '</caption>'
        . '<thead>'
        . '<tr>'
        . '<th scope="col">Pupil</th>'
        . '<th scope="col">Status</th>'
        . '<th scope="col">Work</th>'
        . '</tr>'
        . '</thead>'
        . '<tbody>';
    foreach ($class['pupils'] as $pupil) {
        $submission = current(array_filter($submissions, fn(array $s): bool => $s['assignment'] === $id && $s['pupil'] === $pupil['id'])) ?: null;
        echo '<tr id="person-' . h($pupil['id']) . '">'
            . '<th scope="row">' . h($pupil['name']) . '</th>'
            . '<td>';
        badge(work_status($assignment, $submission, $me['now']));
        echo '</td>'
            . '<td>';
        if ($submission) {
            echo '<div id="submission-' . h($submission['id']) . '">'
                . '<p class="prose">' . h($submission['work']) . '</p>'
                . '<p class="muted">' . h(when($submission['submitted_at'])) . '</p>'
                . '</div>';
        } else { echo 'No work handed in'; }
        echo '</td>'
            . '</tr>';
    }
    echo '</tbody>'
        . '</table>'
        . '</section>';
    return 'Submissions';
};
return ['menu' => 'Submissions', 'roles' => ['teacher'], 'order' => 20, 'handler' => $handler];
