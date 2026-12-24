<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    $id = query_id('id');
    $assignment = current(array_filter($api->assignments(), fn(array $a): bool => $a['id'] === $id));
    if (!$assignment) {
        throw new PageError('This assignment is not available. Open Assignments to find your work.', 404);
    }
    $submissions = $api->submissions(['assignment' => $id]);
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        if ($me['person']['role'] !== 'pupil') { throw new DataFailure(true, true); }
        check_text($errors, 'work', 'Work', 16384);
        save_or_error(fn() => $api->handIn(['assignment' => $id, 'work' => posted('work')]), '/assignment?id=' . $id, $errors);
    }
    errors($errors);
    echo '<a class="back" href="/assignments">← Back to assignments</a>'
        . '<article id="assignment-' . h($id) . '">'
        . '<p class="eyebrow">CLASS ' . h(class_name($me, $assignment['class'])) . '</p>'
        . '<h1>' . h($assignment['title']) . '</h1>'
        . '<p class="deadline">Deadline: '
        . '<strong>' . h(when_for($me, $assignment['deadline'])) . '</strong>'
        . '</p>'
        . '<section class="panel section">'
        . '<h2>Instructions</h2>'
        . '<p class="prose">' . h($assignment['instructions']) . '</p>'
        . '</section>'
        . '</article>';
    if ($me['person']['role'] === 'teacher') {
        echo '<p>'
            . '<a class="button" href="/submissions?assignment=' . h($id) . '">View hand-ins</a>'
            . '</p>';
    }
    $names = people($me);
    if ($me['person']['role'] === 'parent') {
        $class = current(array_filter($me['classes'], fn(array $c): bool => $c['id'] === $assignment['class']));
        foreach ($class['pupils'] as $child) {
            if (!in_array($child['id'], array_column($me['children'], 'id'), true)) { continue; }
            $work = current(array_filter($submissions, fn(array $s): bool => $s['pupil'] === $child['id'])) ?: null;
            echo '<section class="panel section" id="person-' . h($child['id']) . '">';
            echo '<h2>Work from ' . h($child['name']) . '</h2>';
            badge(work_status($assignment, $work, $me['now']));
            if ($work) {
                echo '<div id="submission-' . h($work['id']) . '">';
                echo '<p class="muted">' . h(when($work['submitted_at'])) . '</p>';
                echo '<p class="prose">' . h($work['work']) . '</p>';
                echo '</div>';
            }
            echo '</section>';
        }
    } else {
        foreach ($submissions as $submission) {
            echo '<section class="panel section" id="submission-' . h($submission['id']) . '">'
                . '<h2>Work from ' . h($names[$submission['pupil']]) . '</h2>';
            badge(work_status($assignment, $submission, $me['now']));
            echo '<p class="muted">' . h(when_for($me, $submission['submitted_at'])) . '</p>'
                . '<p class="prose">' . h($submission['work']) . '</p>'
                . '</section>';
        }
    }
    if ($me['person']['role'] === 'pupil' && !$submissions) {
        echo '<section class="panel section">'
            . '<h2>Hand in work</h2>'
            . '<p>Write your answer below. Once handed in, it cannot be changed.</p>';
        if ($assignment['deadline'] < $me['now']) { echo '<p class="notice">The deadline has passed. You can still hand in your work.</p>'; }
        form_start('/assignment?id=' . $id);
        field('work', 'Work', $errors, 'textarea', 16384);
        echo '<button type="submit">Hand in</button>'
            . '</form>'
            . '</section>';
    }
    return $assignment['title'];
};
return ['menu' => null, 'roles' => ['pupil', 'teacher', 'parent'], 'order' => 15, 'handler' => $handler];
