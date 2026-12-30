<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    $id = $_GET['id'] ?? '';
    $name = null;
    $classes = [];
    foreach ($me['classes'] as $class) {
        foreach ($class['pupils'] as $pupil) {
            if ($pupil['id'] === $id) {
                $name = $pupil['name'];
                $classes[$class['id']] = $class['name'];
            }
        }
    }
    if ($name === null) {
        throw new PageError('This pupil is not in your classes. Use the menu to choose a pupil.', 404);
    }
    $handedIn = [];
    foreach ($api->submissions() as $submission) {
        if ($submission['pupil'] === $id) {
            $handedIn[$submission['assignment']] ??= $submission;
        }
    }
    $groups = ['On time' => [], 'Late' => [], 'Never handed in' => []];
    foreach ($api->assignments() as $assignment) {
        $submission = $handedIn[$assignment['id']] ?? null;
        if ($submission !== null) {
            $group = $submission['submitted_at'] > $assignment['deadline'] ? 'Late' : 'On time';
        } elseif (isset($classes[$assignment['class']]) && $assignment['deadline'] < $me['now']) {
            $group = 'Never handed in';
        } else {
            // Work that can still come in on time belongs in none of the lists.
            continue;
        }
        $groups[$group][] = [$assignment, $submission];
    }
    $empty = ['On time' => 'No work in this list.',
        'Late' => 'No work in this list.',
        'Never handed in' => 'Nothing is missing.'];
    echo '<a class="back" href="/parents-evening">← Back to all pupils</a>'
        . '<p class="eyebrow">CLASS ' . h(implode(', ', $classes)) . '</p>'
        . '<h1>' . h($name) . '</h1>';
    foreach ($groups as $heading => $rows) {
        echo '<section class="panel section">'
            . '<h2>' . h($heading) . '</h2>';
        if (!$rows) {
            echo '<p class="muted">' . h($empty[$heading]) . '</p>';
        } else {
            echo '<ul class="class-list">';
            foreach ($rows as [$assignment, $submission]) {
                echo '<li>'
                    . '<a href="/assignment?id=' . h($assignment['id']) . '">' . h($assignment['title']) . '</a>'
                    . '<span>Deadline: ' . h(when($assignment['deadline']))
                    . ($submission !== null ? '<br>Came in: ' . h(when($submission['submitted_at'])) : '')
                    . '</span>'
                    . '</li>';
            }
            echo '</ul>';
        }
        echo '</section>';
    }
    return $name;
};
return ['menu' => null, 'roles' => ['teacher'], 'order' => 36, 'handler' => $handler];
