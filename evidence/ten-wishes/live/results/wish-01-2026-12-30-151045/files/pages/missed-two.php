<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    // Only deadlines that have passed can be missed. Work handed in late missed its deadline too.
    $passed = array_values(array_filter($api->assignments(), fn(array $a): bool => $a['deadline'] < $me['now']));
    usort($passed, fn(array $a, array $b): int => [$a['deadline'], $a['id']] <=> [$b['deadline'], $b['id']]);
    $deadlines = array_column($passed, 'deadline', 'id');
    $onTime = [];
    foreach ($api->submissions() as $submission) {
        $id = $submission['assignment'];
        if (isset($deadlines[$id]) && $submission['submitted_at'] <= $deadlines[$id]) {
            $onTime[$id][$submission['pupil']] = true;
        }
    }
    $found = [];
    foreach ($me['classes'] as $class) {
        $tasks = array_filter($passed, fn(array $a): bool => $a['class'] === $class['id']);
        foreach ($class['pupils'] as $pupil) {
            $row = 0;
            foreach ($tasks as $task) {
                $row = isset($onTime[$task['id']][$pupil['id']]) ? 0 : $row + 1;
                if ($row === 2) {
                    $found[] = ['id' => $pupil['id'], 'name' => $pupil['name'], 'class' => $class['name']];
                    break;
                }
            }
        }
    }
    echo '<h1>Missed two deadlines in a row</h1>'
        . '<p class="lead">Pupils who did not hand in on time for two tasks of their class, one right after the other.</p>';
    if (!$found) {
        echo '<p class="empty">Nobody at the moment.</p>';
        return 'Missed two deadlines in a row';
    }
    echo '<ul class="class-list">';
    foreach ($found as $pupil) {
        echo '<li id="person-' . h($pupil['id']) . '">'
            . '<strong>' . h($pupil['name']) . '</strong> '
            . '<span>Class ' . h($pupil['class']) . '</span>'
            . '</li>';
    }
    echo '</ul>';
    return 'Missed two deadlines in a row';
};
return ['menu' => 'Missed two in a row', 'roles' => ['teacher'], 'order' => 25, 'handler' => $handler];
