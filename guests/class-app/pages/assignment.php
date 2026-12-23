<?php
declare(strict_types=1);

function assignment_page(DataApi $api, array $me): string
{
    $id = query_id('id');
    $assignment = current(array_filter($api->assignments(), fn(array $a): bool => $a['id'] === $id));
    if (!$assignment) {
        http_response_code(404);
        throw new RuntimeException('This assignment is not available. Open Assignments to find your work.');
    }
    $submissions = $api->submissions(['assignment' => $id]);
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        if ($me['person']['role'] !== 'pupil') { throw new DataFailure(true, true); }
        check_text($errors, 'work', 'Work', 16384);
        save_or_error(fn() => $api->handIn(['assignment' => $id, 'work' => posted('work')]), '/assignment?id=' . $id, $errors);
    }
    errors($errors);
    echo '<a class="back" href="/assignments">← Back to assignments</a><article id="assignment-' . h($id) . '"><p class="eyebrow">CLASS ' . h(class_name($me, $assignment['class'])) . '</p><h1>' . h($assignment['title']) . '</h1><p class="deadline">Deadline: <strong>' . h(when($assignment['deadline'])) . '</strong></p><section class="panel section"><h2>Instructions</h2><p class="prose">' . h($assignment['instructions']) . '</p></section></article>';
    if ($me['person']['role'] === 'teacher') {
        echo '<p><a class="button" href="/submissions?assignment=' . h($id) . '">View hand-ins</a></p>';
    }
    $names = people($me);
    foreach ($submissions as $submission) {
        echo '<section class="panel section" id="submission-' . h($submission['id']) . '"><h2>Work from ' . h($names[$submission['pupil']]) . '</h2>';
        badge(work_status($assignment, $submission, $me['now']));
        echo '<p class="muted">' . h(when($submission['submitted_at'])) . '</p><p class="prose">' . h($submission['work']) . '</p></section>';
    }
    if ($me['person']['role'] === 'pupil' && !$submissions) {
        echo '<section class="panel section"><h2>Hand in work</h2><p>Write your answer below. Once handed in, it cannot be changed.</p>';
        if ($assignment['deadline'] < $me['now']) { echo '<p class="notice">The deadline has passed. You can still hand in your work.</p>'; }
        form_start('/assignment?id=' . $id);
        field('work', 'Work', $errors, 'textarea', 16384);
        echo '<button type="submit">Hand in</button></form></section>';
    } elseif ($me['person']['role'] === 'parent' && !$submissions) {
        echo '<p class="notice">Your child has not handed in this assignment yet.</p>';
    }
    return $assignment['title'];
}
return ['menu' => null, 'roles' => ['pupil', 'teacher', 'parent'], 'order' => 15, 'handler' => 'assignment_page'];
