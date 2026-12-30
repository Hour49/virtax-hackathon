<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    // A pupil in several of the teacher's classes still gets one row and one page.
    $pupils = [];
    foreach ($me['classes'] as $class) {
        foreach ($class['pupils'] as $pupil) {
            $pupils[$pupil['id']] ??= ['id' => $pupil['id'], 'name' => $pupil['name'], 'classes' => []];
            $pupils[$pupil['id']]['classes'][] = $class['name'];
        }
    }
    echo '<p class="eyebrow">PUPIL BY PUPIL</p>'
        . '<h1>Parents\' evening</h1>'
        . '<p class="lead">One page for each pupil: what came in on time, what was late and what never came.</p>';
    if (!$pupils) {
        echo '<p class="empty">There are no pupils in your classes yet.</p>';
        return 'Parents\' evening';
    }
    echo '<table>'
        . '<caption>Pupils in your classes</caption>'
        . '<thead>'
        . '<tr>'
        . '<th scope="col">Pupil</th>'
        . '<th scope="col">Class</th>'
        . '<th scope="col">Page</th>'
        . '</tr>'
        . '</thead>'
        . '<tbody>';
    foreach ($pupils as $pupil) {
        echo '<tr id="person-' . h($pupil['id']) . '">'
            . '<th scope="row">' . h($pupil['name']) . '</th>'
            . '<td>' . h(implode(', ', $pupil['classes'])) . '</td>'
            . '<td><a href="/pupil?id=' . h(rawurlencode((string) $pupil['id'])) . '">Open pupil page</a></td>'
            . '</tr>';
    }
    echo '</tbody>'
        . '</table>';
    return 'Parents\' evening';
};
return ['menu' => 'Parents\' evening', 'roles' => ['teacher'], 'order' => 35, 'handler' => $handler];
