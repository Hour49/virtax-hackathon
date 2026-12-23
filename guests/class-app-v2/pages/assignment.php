<?php
declare(strict_types=1);
require_once __DIR__ . '/../lib/assignment-detail.php';

function assignment_detail_page(DataApi $api, array $me): string
{
    $assignment = find_assignment($api, query_id('id'));
    $id = $assignment['id'];
    $submissions = $api->submissions(['assignment' => $id]);
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        if ($me['person']['role'] !== 'pupil') { throw new DataFailure(true, true); }
        check_text($errors, 'work', 'Work', 16384);
        save_or_error(fn() => $api->handIn(['assignment' => $id, 'work' => posted('work')]), '/assignment?id=' . $id, $errors);
    }
    errors($errors);
    ?>
    <a class="back" href="/assignments">← Back to assignments</a>
    <article id="assignment-<?= h($id) ?>" class="assignment-detail">
        <?php render_assignment_heading($assignment, $me); ?>
        <?php render_assignment_overview($assignment, $submissions, $me); ?>
        <?php render_submitted_work($assignment, $submissions, $me); ?>
        <?php if ($me['person']['role'] === 'pupil' && !$submissions): ?>
            <?php render_hand_in($assignment, $errors, $me['now']); ?>
        <?php elseif ($me['person']['role'] === 'parent' && !$submissions): ?>
            <p class="notice section">Your child has not handed in this assignment yet.</p>
        <?php endif; ?>
    </article>
    <?php
    return $assignment['title'];
}
return ['menu' => null, 'roles' => ['pupil', 'teacher', 'parent'], 'order' => 15, 'handler' => 'assignment_detail_page'];
