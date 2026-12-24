<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    // Only a deadline that has passed can be missed, and "in a row" means in deadline order.
    $passed = array_filter($api->assignments(), fn(array $a): bool => $a['deadline'] < $me['now']);
    usort($passed, fn(array $a, array $b): int => [$a['deadline'], $a['id']] <=> [$b['deadline'], $b['id']]);
    $submissions = [];
    foreach ($api->submissions() as $submission) {
        $submissions[$submission['assignment']][$submission['pupil']] = $submission;
    }
    $rows = [];
    foreach ($me['classes'] as $class) {
        $assignments = array_filter($passed, fn(array $a): bool => $a['class'] === $class['id']);
        foreach ($class['pupils'] as $pupil) {
            $run = [];
            $missed = [];
            foreach ($assignments as $assignment) {
                $submission = $submissions[$assignment['id']][$pupil['id']] ?? null;
                $onTime = $submission !== null && $submission['submitted_at'] <= $assignment['deadline'];
                $run = $onTime ? [] : [...$run, [$assignment, $submission]];
                // Work on time ends a run, but the latest run of two or more stays on the list.
                if (count($run) >= 2) { $missed = $run; }
            }
            if ($missed) { $rows[] = [$pupil, $class, $missed]; }
        }
    }
    echo '<p class="eyebrow">CLASS OVERVIEW</p>'
        . '<h1>Missed deadlines</h1>'
        . '<p class="lead">See who is missing deadlines, and for which assignments. Work handed in late counts as missed.</p>'
        . '<section class="section">'
        . '<h2>Missed two deadlines in a row</h2>';
    if (!$rows) {
        echo '<p class="empty">No pupil has missed two deadlines in a row.</p>'
            . '</section>';
        return 'Missed deadlines';
    }
    echo '<table>'
        . '<caption>The latest deadlines each pupil missed in a row</caption>'
        . '<thead>'
        . '<tr>'
        . '<th scope="col">Pupil</th>'
        . '<th scope="col">Class</th>'
        . '<th scope="col">Deadlines missed</th>'
        . '</tr>'
        . '</thead>'
        . '<tbody>';
    foreach ($rows as [$pupil, $class, $missed]) {
        echo '<tr id="person-' . h($pupil['id']) . '">'
            . '<th scope="row">' . h($pupil['name']) . '</th>'
            . '<td>Class ' . h($class['name']) . '</td>'
            . '<td>'
            . '<ul class="missed-list">';
        foreach ($missed as [$assignment, $submission]) {
            echo '<li>'
                . '<a href="/assignment?id=' . h($assignment['id']) . '">' . h($assignment['title']) . '</a>'
                . '<p class="muted">Deadline: ' . h(when($assignment['deadline'])) . '</p>';
            badge(work_status($assignment, $submission, $me['now']));
            echo '</li>';
        }
        echo '</ul>'
            . '</td>'
            . '</tr>';
    }
    echo '</tbody>'
        . '</table>'
        . '</section>';
    return 'Missed deadlines';
};
return ['menu' => 'Missed deadlines', 'roles' => ['teacher'], 'order' => 25, 'handler' => $handler];
