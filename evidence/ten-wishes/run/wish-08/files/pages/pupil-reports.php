<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    // A pupil can be in more than one class of this teacher, but gets one report.
    $rows = [];
    foreach ($me['classes'] as $class) {
        foreach ($class['pupils'] as $pupil) {
            $rows[$pupil['id']]['pupil'] = $pupil;
            $rows[$pupil['id']]['classes'][] = $class['name'];
        }
    }
    echo '<p class="eyebrow">PARENTS’ EVENING</p>'
        . '<h1>Pupil reports</h1>'
        . '<p class="lead">One page per pupil: what came in on time, what was late and what never came.</p>';
    if (!$rows) {
        echo '<p class="empty">There are no pupils in your classes yet.</p>';
        return 'Pupil reports';
    }
    echo '<table>'
        . '<caption>Pupils in your classes</caption>'
        . '<thead>'
        . '<tr>'
        . '<th scope="col">Pupil</th>'
        . '<th scope="col">Class</th>'
        . '<th scope="col">Report</th>'
        . '</tr>'
        . '</thead>'
        . '<tbody>';
    foreach ($rows as $row) {
        echo '<tr id="person-' . h($row['pupil']['id']) . '">'
            . '<th scope="row">' . h($row['pupil']['name']) . '</th>'
            . '<td>' . h(implode(', ', $row['classes'])) . '</td>'
            . '<td><a href="/pupil-report?pupil=' . h(rawurlencode($row['pupil']['id'])) . '">Open report</a></td>'
            . '</tr>';
    }
    echo '</tbody>'
        . '</table>';
    return 'Pupil reports';
};
return ['menu' => 'Pupil reports', 'roles' => ['teacher'], 'order' => 25, 'handler' => $handler];
