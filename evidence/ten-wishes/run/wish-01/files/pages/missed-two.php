<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    // Only deadlines that have passed can be missed.
    $past = array_values(array_filter($api->assignments(), fn(array $a): bool => $a['deadline'] < $me['now']));
    usort($past, fn(array $a, array $b): int => [$a['deadline'], $a['id']] <=> [$b['deadline'], $b['id']]);
    $handedIn = [];
    foreach ($api->submissions() as $submission) {
        $known = $handedIn[$submission['assignment']][$submission['pupil']] ?? null;
        if ($known === null || $submission['submitted_at'] < $known['submitted_at']) {
            $handedIn[$submission['assignment']][$submission['pupil']] = $submission;
        }
    }
    $rows = [];
    foreach ($me['classes'] as $class) {
        $tasks = array_values(array_filter($past, fn(array $a): bool => $a['class'] === $class['id']));
        foreach ($class['pupils'] as $pupil) {
            $missed = [];
            $run = [];
            foreach ($tasks as $task) {
                $work = $handedIn[$task['id']][$pupil['id']] ?? null;
                if ($work !== null && $work['submitted_at'] <= $task['deadline']) {
                    if (count($run) >= 2) { $missed = array_merge($missed, $run); }
                    $run = [];
                } else {
                    $run[] = ['task' => $task, 'work' => $work];
                }
            }
            if (count($run) >= 2) { $missed = array_merge($missed, $run); }
            if ($missed) { $rows[] = ['pupil' => $pupil, 'class' => $class, 'missed' => $missed]; }
        }
    }
    echo '<h1>Missed two deadlines in a row</h1>'
        . '<p class="lead">Pupils who did not hand in on time for two or more assignments of their class, one after the other. Late work counts as a missed deadline.</p>';
    if (!$rows) {
        echo '<p class="empty">No pupils to show.</p>';
        return 'Missed two deadlines in a row';
    }
    echo '<ul class="cards">';
    foreach ($rows as $row) {
        echo '<li class="panel">'
            . '<div class="record-meta">'
            . '<strong>' . h($row['pupil']['name']) . '</strong>' . "\n"
            . '<span>Class ' . h($row['class']['name']) . '</span>'
            . '</div>';
        foreach ($row['missed'] as $item) {
            echo '<div class="section">'
                . '<a href="/assignment?id=' . h($item['task']['id']) . '">' . h($item['task']['title']) . '</a>'
                . '<p class="muted">Deadline: ' . h(when($item['task']['deadline'])) . '</p>';
            badge(work_status($item['task'], $item['work'], $me['now']));
            echo '</div>';
        }
        echo '</li>';
    }
    echo '</ul>';
    return 'Missed two deadlines in a row';
};
return ['menu' => 'Missed two in a row', 'roles' => ['teacher'], 'order' => 25, 'handler' => $handler];
