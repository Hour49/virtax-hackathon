<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    $id = $_GET['pupil'] ?? '';
    $pupil = null;
    $classIds = [];
    $classNames = [];
    foreach ($me['classes'] as $class) {
        foreach ($class['pupils'] as $person) {
            if ($person['id'] === $id) {
                $pupil = $person;
                $classIds[] = $class['id'];
                $classNames[] = $class['name'];
            }
        }
    }
    if ($pupil === null) {
        throw new PageError('This pupil is not in your classes. Open Pupil reports to choose a pupil.', 404);
    }
    $work = [];
    foreach ($api->submissions() as $submission) {
        if ($submission['pupil'] === $pupil['id']) {
            $work[$submission['assignment']] ??= $submission;
        }
    }
    $groups = ['On time' => [], 'Late' => [], 'Never handed in' => []];
    foreach ($api->assignments() as $assignment) {
        $submission = $work[$assignment['id']] ?? null;
        if ($submission !== null) {
            $group = $submission['submitted_at'] > $assignment['deadline'] ? 'Late' : 'On time';
        } elseif (in_array($assignment['class'], $classIds, true) && $assignment['deadline'] < $me['now']) {
            $group = 'Never handed in';
        } else {
            // Not handed in, but there is still time.
            continue;
        }
        $groups[$group][] = [$assignment, $submission];
    }
    $empty = [
        'On time' => 'No work came in before its deadline.',
        'Late' => 'No work came in after its deadline.',
        'Never handed in' => 'No work is missing.',
    ];
    echo '<a class="back" href="/pupil-reports">← Back to all pupils</a>'
        . '<p class="eyebrow">CLASS ' . h(implode(', ', $classNames)) . '</p>'
        . '<h1>' . h($pupil['name']) . '</h1>'
        . '<p class="muted">As of ' . h(when($me['now'])) . '. Work that is not in yet but still has time is not shown.</p>';
    foreach ($groups as $heading => $entries) {
        echo '<section class="section">'
            . '<h2>' . h($heading) . '</h2>';
        if (!$entries) {
            echo '<p class="muted">' . h($empty[$heading]) . '</p>'
                . '</section>';
            continue;
        }
        echo '<ul class="cards">';
        foreach ($entries as [$assignment, $submission]) {
            echo '<li class="panel" id="assignment-' . h($assignment['id']) . '">'
                . '<h3><a href="/assignment?id=' . h($assignment['id']) . '">' . h($assignment['title']) . '</a></h3>'
                . '<div class="record-meta">'
                . '<span>Class ' . h(class_name($me, $assignment['class'])) . '</span>' . "\n"
                . '<span>Deadline: ' . h(when($assignment['deadline'])) . '</span>';
            if ($submission !== null) {
                echo "\n" . '<span>Came in: ' . h(when($submission['submitted_at'])) . '</span>';
            }
            echo '</div>'
                . '</li>';
        }
        echo '</ul>'
            . '</section>';
    }
    return 'Report for ' . $pupil['name'];
};
return ['menu' => null, 'roles' => ['teacher'], 'order' => 26, 'handler' => $handler];
