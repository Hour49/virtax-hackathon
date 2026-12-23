<?php
declare(strict_types=1);
require_once __DIR__ . '/../lib/upcoming.php';

function upcoming_page(DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        http_response_code(405);
        throw new PageFailure('Open this page using a link.');
    }
    $assignments = upcoming_assignments($api->assignments(), $me['now']);
    $submissions = $api->submissions();
    ?>
    <p class="eyebrow">PLAN AHEAD</p>
    <h1>Upcoming work</h1>
    <p class="lead">See what is due next and make time for it.</p>
    <p class="muted">From school time: <?= h(when($me['now'])) ?>. All times are UTC.</p>
    <p>
        <a href="/assignments">View all assignments</a>
    </p>
    <?php if (!$assignments): ?>
        <section class="empty">
            <h2>No upcoming work</h2>
            <p>There are no assignments due from now on. Earlier work is still in Assignments.</p>
        </section>
    <?php else: ?>
        <ol class="cards assignment-list">
            <?php foreach ($assignments as $assignment): ?>
                <?php $work = array_values(array_filter($submissions, fn(array $s): bool => $s['assignment'] === $assignment['id'])); ?>
                <li class="panel" id="assignment-<?= h($assignment['id']) ?>">
                    <p class="eyebrow">CLASS <?= h(class_name($me, $assignment['class'])) ?></p>
                    <p class="muted">Due date and time: <?= h(when($assignment['due_at'])) ?></p>
                    <h2>
                        <a href="/assignment?id=<?= h($assignment['id']) ?>"><?= h($assignment['title']) ?></a>
                    </h2>
                    <?php if ($me['person']['role'] === 'pupil'): ?>
                        <?php badge(work_status($assignment, $work[0] ?? null, $me['now'])); ?>
                    <?php else: ?>
                        <p class="muted"><?= count($work) ?> handed in<?= $me['person']['role'] === 'parent' ? ' by your children' : '' ?></p>
                    <?php endif; ?>
                </li>
            <?php endforeach; ?>
        </ol>
    <?php endif; ?>
    <?php
    return 'Upcoming work';
}
return ['menu' => 'Upcoming work', 'roles' => ['pupil', 'teacher', 'parent'], 'order' => 12, 'handler' => 'upcoming_page'];
